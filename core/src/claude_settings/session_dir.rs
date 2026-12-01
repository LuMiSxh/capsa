// SPDX-License-Identifier: MPL-2.0
//! A directory of small JSON files, one per Claude Code session, that a hook writes and a later
//! hook or command reads back by the session id.

use crate::fs::write_cache;
use serde_json::{Value, json};
use std::io;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a session file lives after its last write.
const KEEP: Duration = Duration::from_secs(7 * 24 * 3600);

/// Holds `<session>.json` files; each is the object a caller wrote plus `"at": <unix seconds>`.
pub struct SessionDir {
    dir: PathBuf,
}

impl SessionDir {
    /// Returns the store in `dir`; nothing is created until a file is written.
    pub fn new(dir: PathBuf) -> Self {
        SessionDir { dir }
    }

    /// Returns the store in the `name` directory of a tool's state directory.
    pub fn in_state_dir(tool: &str, name: &str) -> Self {
        Self::new(crate::paths::state_dir(tool).join(name))
    }

    /// Returns the object last written for `session`; a missing or unreadable file gives `None`.
    pub fn read(&self, session: &str) -> Option<Value> {
        let text = std::fs::read_to_string(self.file(session)?).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes `fields` (a JSON object) with the time for `session` and returns whether a file was
    /// written: an empty id writes nothing. Files older than seven days are removed afterwards.
    ///
    /// # Errors
    /// Fails when the directory or the file cannot be written.
    pub fn write(&self, session: &str, mut fields: Value) -> io::Result<bool> {
        let Some(file) = self.file(session) else {
            return Ok(false);
        };
        std::fs::create_dir_all(&self.dir)?;
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        fields["at"] = json!(at);
        write_cache(&file, fields.to_string().as_bytes())?;
        self.prune();
        Ok(true)
    }

    /// Returns the file of `session`, or `None` for an empty id. Characters outside letters,
    /// digits, `-` and `_` become `_`, so an id can never name another directory.
    fn file(&self, session: &str) -> Option<PathBuf> {
        if session.is_empty() {
            return None;
        }
        let name: String = session
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Some(self.dir.join(format!("{name}.json")))
    }

    fn prune(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let old = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > KEEP);
            if old {
                // A file that another session removed first is already gone.
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

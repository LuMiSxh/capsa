// SPDX-License-Identifier: MPL-2.0
//! Decides whether the Claude Code session behind a hook call runs in Code Mode, from the
//! `ACUS_CODE_MODE` override, the `[guard] code_mode` setting and, for `auto`, what the session
//! shows: the `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` variable or the transcript's `repl-mode` record.

use capsa_core::claude_settings::session_dir::SessionDir;
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::Read;
use std::path::Path;

/// The bytes of a transcript that are searched; Claude Code writes the record within the first
/// few lines.
const HEAD_BYTES: u64 = 64 * 1024;

/// How `[guard] code_mode` and `ACUS_CODE_MODE` choose between Code Mode and the plain guard.
#[derive(Deserialize, Default, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum CodeMode {
    /// Follows what the session shows.
    #[default]
    Auto,
    On,
    Off,
}

impl CodeMode {
    /// Returns the mode a setting names, or `None` for any other text.
    fn parse(text: &str) -> Option<CodeMode> {
        match text {
            "auto" => Some(CodeMode::Auto),
            "on" => Some(CodeMode::On),
            "off" => Some(CodeMode::Off),
            _ => None,
        }
    }
}

/// Reports whether a hook call runs in Code Mode. Only `auto` reads anything beyond the
/// environment: the session's cache file and, on the first call, the head of its transcript.
pub fn active(event: &Value, configured: CodeMode) -> bool {
    let env_override = std::env::var("ACUS_CODE_MODE")
        .ok()
        .and_then(|v| CodeMode::parse(v.trim()));
    let env_flag = std::env::var("CLAUDE_CODE_EXPERIMENTAL_CODE_MODE")
        .is_ok_and(|v| matches!(v.trim(), "1" | "true"));
    resolve(env_override, configured, env_flag, || {
        let session = event["session_id"].as_str()?;
        let store = SessionDir::in_state_dir("acus", "code-mode");
        let scan = || event["transcript_path"].as_str().and_then(transcript_state);
        cached_or_scan(&store, session, scan)
    })
}

/// Applies the precedence: `ACUS_CODE_MODE`, then the setting, then `auto` with the environment
/// flag before `lookup`, which runs only when nothing else decided.
fn resolve(
    env_override: Option<CodeMode>,
    configured: CodeMode,
    env_flag: bool,
    lookup: impl FnOnce() -> Option<bool>,
) -> bool {
    match env_override.unwrap_or(configured) {
        CodeMode::On => true,
        CodeMode::Off => false,
        CodeMode::Auto => env_flag || lookup().unwrap_or(false),
    }
}

/// Returns the session's cached answer, or scans and caches it; a scan that finds nothing to
/// decide on (`None`) is not cached, and a cache that cannot be written is ignored.
fn cached_or_scan(
    store: &SessionDir,
    session: &str,
    scan: impl FnOnce() -> Option<bool>,
) -> Option<bool> {
    if let Some(cached) = store.read(session).and_then(|v| v["active"].as_bool()) {
        return Some(cached);
    }
    let active = scan()?;
    let _ = store.write(session, json!({"active": active}));
    Some(active)
}

/// Returns the state of the transcript at `path`: the `replMode` of the last `repl-mode` record
/// in its head, false when a full head has none, and `None` when the file cannot be read or is
/// still shorter than the head without a record, since `SessionStart` runs before Claude Code
/// writes the record and an answer given then would be cached for the whole session.
fn transcript_state(path: &str) -> Option<bool> {
    let mut head = Vec::new();
    std::fs::File::open(Path::new(path))
        .ok()?
        .take(HEAD_BYTES)
        .read_to_end(&mut head)
        .ok()?;
    let full = head.len() as u64 == HEAD_BYTES;
    repl_mode(&head).or(full.then_some(false))
}

/// Returns the `replMode` of the last `repl-mode` record in `head`.
fn repl_mode(head: &[u8]) -> Option<bool> {
    String::from_utf8_lossy(head)
        .lines()
        .filter(|line| line.contains("\"repl-mode\""))
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|record| record["type"] == "repl-mode")
        .filter_map(|record| record["replMode"].as_bool())
        .next_back()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    const RECORD: &str = r#"{"type":"repl-mode","replMode":true,"sessionId":"s"}"#;

    fn transcript(dir: &Path, lines: &[&str]) -> String {
        let path = dir.join("t.jsonl");
        std::fs::write(&path, lines.join("\n")).unwrap();
        path.to_str().unwrap().to_owned()
    }

    #[test]
    fn precedence_is_env_override_then_config_then_auto_signals() {
        use CodeMode::{Auto, Off, On};
        // (override, configured, env flag, lookup, expected)
        let table = [
            (Some(On), Off, false, None, true),
            (Some(Off), On, true, Some(true), false),
            (None, On, false, None, true),
            (None, Off, true, Some(true), false),
            (None, Auto, true, None, true),
            (None, Auto, false, Some(true), true),
            (None, Auto, false, Some(false), false),
            (None, Auto, false, None, false),
            (Some(Auto), On, false, None, false),
            (Some(Auto), Off, true, None, true),
        ];
        for (env_override, configured, flag, found, want) in table {
            let got = resolve(env_override, configured, flag, || found);
            assert_eq!(
                got, want,
                "{env_override:?} {configured:?} {flag} {found:?}"
            );
        }
    }

    #[test]
    fn forced_modes_and_the_env_flag_never_look_up() {
        let looked = Cell::new(false);
        let lookup = || {
            looked.set(true);
            Some(true)
        };
        assert!(resolve(None, CodeMode::On, false, lookup));
        assert!(!resolve(Some(CodeMode::Off), CodeMode::Auto, true, lookup));
        assert!(resolve(None, CodeMode::Auto, true, lookup));
        assert!(!looked.get());
    }

    #[test]
    fn invalid_env_text_is_not_a_mode() {
        assert_eq!(CodeMode::parse("on"), Some(CodeMode::On));
        assert_eq!(CodeMode::parse("yes"), None);
        assert_eq!(CodeMode::parse(""), None);
    }

    #[test]
    fn reads_the_repl_mode_record_from_the_fourth_line() {
        let dir = tempfile::tempdir().unwrap();
        let lines = [
            "{\"type\":\"user\"}",
            "{}",
            "{\"type\":\"x\"}",
            RECORD,
            "{}",
        ];
        let path = transcript(dir.path(), &lines);
        assert_eq!(transcript_state(&path), Some(true));
    }

    #[test]
    fn a_false_record_is_inactive_and_a_short_head_without_one_or_a_missing_file_is_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let off = r#"{"type":"repl-mode","replMode":false}"#;
        assert_eq!(
            transcript_state(&transcript(dir.path(), &["{}", off])),
            Some(false)
        );
        assert_eq!(
            transcript_state(&transcript(dir.path(), &["{}", "{\"type\":\"user\"}"])),
            None
        );
        assert_eq!(transcript_state(&transcript(dir.path(), &[])), None);
        assert_eq!(
            transcript_state(dir.path().join("none.jsonl").to_str().unwrap()),
            None
        );
    }

    #[test]
    fn a_record_past_the_head_is_not_seen() {
        let dir = tempfile::tempdir().unwrap();
        let filler = format!("{{\"pad\":\"{}\"}}", "x".repeat(HEAD_BYTES as usize));
        assert_eq!(
            transcript_state(&transcript(dir.path(), &[&filler, RECORD])),
            Some(false)
        );
    }

    #[test]
    fn a_cached_answer_skips_the_transcript_and_an_unknown_scan_is_not_cached() {
        let dir = tempfile::tempdir().unwrap();
        let store = SessionDir::new(dir.path().join("cache"));
        assert_eq!(cached_or_scan(&store, "s1", || None), None);
        assert!(store.read("s1").is_none());
        assert_eq!(cached_or_scan(&store, "s1", || Some(true)), Some(true));
        let looked = Cell::new(false);
        let again = cached_or_scan(&store, "s1", || {
            looked.set(true);
            Some(false)
        });
        assert_eq!(again, Some(true));
        assert!(!looked.get());
        assert_eq!(cached_or_scan(&store, "s2", || Some(false)), Some(false));
        assert_eq!(cached_or_scan(&store, "s2", || Some(true)), Some(false));
    }
}

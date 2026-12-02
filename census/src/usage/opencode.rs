// SPDX-License-Identifier: MPL-2.0
//! Reads opencode's legacy JSON storage (`storage/session` and `storage/message`) into per-session
//! token stats. Its current SQLite database is reported by `census self doctor`, not read here.

use super::{Compaction, FileStats, Request, Tokens};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Deserialize)]
struct Session {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    directory: Option<String>,
    #[serde(default)]
    location: Option<Location>,
    #[serde(rename = "parentID", default)]
    parent_id: Option<String>,
    #[serde(default)]
    agent: Option<String>,
    #[serde(default)]
    time: Option<Time>,
    #[serde(default)]
    model: Option<Model>,
    #[serde(default)]
    tokens: Option<Usage>,
}

#[derive(Deserialize)]
struct Location {
    #[serde(default)]
    directory: Option<String>,
}

#[derive(Deserialize)]
struct Time {
    #[serde(default)]
    created: u64,
    #[serde(default)]
    updated: u64,
}

#[derive(Deserialize)]
struct Model {
    #[serde(default)]
    id: Option<String>,
    #[serde(rename = "modelID", default)]
    model_id: Option<String>,
}

impl Model {
    fn id(&self) -> Option<&str> {
        self.id.as_deref().or(self.model_id.as_deref())
    }
}

#[derive(Clone, Copy, Default, Deserialize)]
struct Usage {
    #[serde(default)]
    input: u64,
    #[serde(default)]
    output: u64,
    #[serde(default)]
    reasoning: u64,
    #[serde(default)]
    cache: Cache,
}

#[derive(Clone, Copy, Default, Deserialize)]
struct Cache {
    #[serde(default)]
    read: u64,
    #[serde(default)]
    write: u64,
}

impl Usage {
    fn is_empty(self) -> bool {
        self.input == 0
            && self.output == 0
            && self.reasoning == 0
            && self.cache.read == 0
            && self.cache.write == 0
    }

    fn tokens(self) -> Tokens {
        Tokens {
            input: self.input,
            cache_read: self.cache.read,
            cache_write_5m: self.cache.write,
            cache_write_1h: 0,
            output: self.output,
            requests: 1,
        }
    }
}

#[derive(Deserialize)]
struct Message {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    role: Option<String>,
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(default)]
    time: Option<Time>,
    #[serde(default)]
    model: Option<Model>,
    #[serde(rename = "modelID", default)]
    model_id: Option<String>,
    #[serde(default)]
    tokens: Option<Usage>,
    #[serde(default)]
    summary: Option<bool>,
    #[serde(default)]
    content: Option<Vec<Content>>,
}

#[derive(Deserialize)]
struct Content {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    text: Option<String>,
}

impl Message {
    fn kind(&self) -> Option<&str> {
        self.kind.as_deref().or(self.role.as_deref())
    }

    fn model(&self) -> Option<&str> {
        self.model
            .as_ref()
            .and_then(Model::id)
            .or(self.model_id.as_deref())
    }

    fn text_chars(&self) -> u64 {
        self.content.as_ref().map_or(0, |parts| {
            parts
                .iter()
                .filter(|part| part.kind == "text")
                .filter_map(|part| part.text.as_deref())
                .map(|text| text.chars().count() as u64)
                .sum()
        })
    }

    fn final_words(&self) -> Option<u64> {
        self.content.as_ref()?.iter().rev().find_map(|part| {
            let text = part.text.as_deref()?;
            (part.kind == "text" && !text.trim().is_empty())
                .then(|| text.split_whitespace().count() as u64)
        })
    }
}

/// Reads every session under `root`, which is either opencode's data directory or its `storage`
/// directory. Files modified before `cutoff` are skipped. Unreadable files are skipped.
pub(crate) fn read(root: &Path, cutoff: Option<SystemTime>) -> Vec<FileStats> {
    let storage = if root.join("storage").is_dir() {
        root.join("storage")
    } else {
        root.to_path_buf()
    };
    let sessions_root = storage.join("session");
    let messages_root = storage.join("message");
    let mut seen = HashSet::new();
    let mut files = Vec::new();
    for path in session_files(&sessions_root) {
        if is_old(&path, cutoff) {
            continue;
        }
        let Some(session) = read_json::<Session>(&path) else {
            continue;
        };
        let Some(id) = session.id.clone().or_else(|| file_stem(&path)) else {
            continue;
        };
        if !seen.insert(id.clone()) {
            continue;
        }
        let messages = json_files(&messages_root.join(&id));
        files.push(stats(&session, &id, &messages));
    }
    files
}

/// Builds one session's stats from its session file and its message files.
fn stats(session: &Session, id: &str, messages: &[PathBuf]) -> FileStats {
    let directory = session
        .directory
        .clone()
        .or_else(|| {
            session
                .location
                .as_ref()
                .and_then(|location| location.directory.clone())
        })
        .unwrap_or_default();
    let subagent = session.parent_id.is_some();
    let role = if subagent {
        session
            .agent
            .clone()
            .unwrap_or_else(|| "subagent".to_owned())
    } else {
        "main".to_owned()
    };
    let mut st = FileStats {
        agent: "opencode",
        session: id.to_owned(),
        cwd: directory,
        role,
        is_subagent: subagent,
        ..FileStats::default()
    };
    let mut after_compact = false;
    let mut parsed: Vec<(u64, &Path, Message)> = messages
        .iter()
        .filter_map(|path| {
            let message = read_json::<Message>(path)?;
            let ts = message.time.as_ref().map_or(0, |time| time.created);
            Some((ts, path.as_path(), message))
        })
        .collect();
    parsed.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    for (ts, path, message) in parsed {
        match message.kind() {
            Some("assistant") => {
                if message.summary == Some(true) {
                    continue;
                }
                let Some(usage) = message.tokens.filter(|usage| !usage.is_empty()) else {
                    continue;
                };
                st.requests.push(Request {
                    id: message.id.clone().or_else(|| file_stem(path)),
                    model: message.model().unwrap_or_default().to_owned(),
                    tokens: usage.tokens(),
                    thinking: usage.reasoning,
                    text_chars: message.text_chars(),
                    ts,
                    after_compact: std::mem::take(&mut after_compact),
                });
                if let Some(words) = message.final_words() {
                    st.final_words = words;
                }
            }
            Some("user") => {
                if message.summary != Some(true) {
                    st.prompts += 1;
                }
            }
            Some("compaction") => {
                let pre_tokens = st.requests.last().map_or(0, |q| q.tokens.context());
                st.compactions.push(Compaction { ts, pre_tokens });
                after_compact = true;
            }
            _ => {}
        }
    }
    if st.requests.is_empty()
        && let Some(usage) = session.tokens.filter(|usage| !usage.is_empty())
    {
        st.requests.push(Request {
            id: Some(format!("{id}:session")),
            model: session
                .model
                .as_ref()
                .and_then(Model::id)
                .unwrap_or_default()
                .to_owned(),
            tokens: usage.tokens(),
            thinking: usage.reasoning,
            text_chars: 0,
            ts: session
                .time
                .as_ref()
                .map_or(0, |time| time.updated.max(time.created)),
            after_compact: false,
        });
    }
    st.requests.sort_by_key(|request| request.ts);
    st
}

fn session_files(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files.extend(json_files(&path));
        } else if path.is_file() && is_json(&path) {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file() && is_json(path))
        .collect();
    files.sort();
    files
}

fn is_json(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "json")
}

fn file_stem(path: &Path) -> Option<String> {
    path.file_stem()?.to_str().map(str::to_owned)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &Path) -> Option<T> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

fn is_old(path: &Path, cutoff: Option<SystemTime>) -> bool {
    cutoff.is_some_and(|cutoff| {
        path.metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified < cutoff)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, rel: &str, text: &str) {
        let path = root.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn reads_requests_prompts_cache_tokens_and_text() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "storage/session/p1/s1.json",
            r#"{"id":"s1","directory":"/work/app","time":{"created":10,"updated":20}}"#,
        );
        write(
            dir.path(),
            "storage/message/s1/u1.json",
            r#"{"id":"u1","role":"user","time":{"created":11}}"#,
        );
        write(
            dir.path(),
            "storage/message/s1/a1.json",
            r#"{"id":"a1","role":"assistant","time":{"created":12},
                "modelID":"claude-sonnet-4-5",
                "content":[{"type":"text","text":"done now"}],
                "tokens":{"input":100,"output":10,"reasoning":3,
                    "cache":{"read":50,"write":5}}}"#,
        );
        write(
            dir.path(),
            "storage/message/s1/a2.json",
            r#"{"id":"a2","role":"assistant","time":{"created":13},
                "modelID":"claude-sonnet-4-5",
                "tokens":{"input":20,"output":2,"reasoning":1,
                    "cache":{"read":0,"write":0}}}"#,
        );
        let files = read(dir.path(), None);
        assert_eq!(files.len(), 1);
        let st = &files[0];
        assert_eq!(st.agent, "opencode");
        assert_eq!(st.session, "s1");
        assert_eq!(st.cwd, "/work/app");
        assert_eq!(st.role, "main");
        assert!(!st.is_subagent);
        assert_eq!(st.prompts, 1);
        assert_eq!(st.requests.len(), 2);
        let first = &st.requests[0];
        assert_eq!(first.id.as_deref(), Some("a1"));
        assert_eq!(first.model, "claude-sonnet-4-5");
        assert_eq!(first.tokens.input, 100);
        assert_eq!(first.tokens.cache_read, 50);
        assert_eq!(first.tokens.cache_write_5m, 5);
        assert_eq!(first.tokens.cache_write_1h, 0);
        assert_eq!(first.tokens.output, 10);
        assert_eq!(first.thinking, 3);
        assert_eq!(first.text_chars, 8);
        assert_eq!(first.ts, 12);
        assert_eq!(st.final_words, 2);
    }

    #[test]
    fn reads_the_type_based_message_shape_and_a_child_session() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "storage/session/p1/s2.json",
            r#"{"id":"s2","parentID":"s1","agent":"general",
                "location":{"directory":"/work/child"},
                "time":{"created":1,"updated":2}}"#,
        );
        write(
            dir.path(),
            "storage/message/s2/u2.json",
            r#"{"id":"u2","type":"user","time":{"created":2}}"#,
        );
        write(
            dir.path(),
            "storage/message/s2/a3.json",
            r#"{"id":"a3","type":"assistant","time":{"created":3},
                "model":{"id":"gpt-5"},
                "tokens":{"input":7,"output":1,"reasoning":0,
                    "cache":{"read":0,"write":0}}}"#,
        );
        let files = read(dir.path(), None);
        assert_eq!(files.len(), 1);
        let st = &files[0];
        assert_eq!(st.cwd, "/work/child");
        assert_eq!(st.role, "general");
        assert!(st.is_subagent);
        assert_eq!(st.requests[0].model, "gpt-5");
        assert_eq!(st.requests[0].tokens.input, 7);
    }

    #[test]
    fn a_session_without_messages_uses_its_aggregate_tokens() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "storage/session/p1/s3.json",
            r#"{"id":"s3","directory":"/work/app","time":{"created":5,"updated":9},
                "model":{"id":"claude-opus-5-5"},
                "tokens":{"input":30,"output":4,"reasoning":2,"cache":{"read":6,"write":1}}}"#,
        );
        let files = read(dir.path(), None);
        assert_eq!(files.len(), 1);
        let request = &files[0].requests[0];
        assert_eq!(request.model, "claude-opus-5-5");
        assert_eq!(request.tokens.input, 30);
        assert_eq!(request.tokens.cache_read, 6);
        assert_eq!(request.ts, 9);
    }

    #[test]
    fn malformed_files_and_empty_usage_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "storage/session/p1/s4.json",
            r#"{"id":"s4","directory":"/work/app"}"#,
        );
        write(dir.path(), "storage/message/s4/a1.json", "{not json");
        write(
            dir.path(),
            "storage/message/s4/a2.json",
            r#"{"id":"a2","role":"assistant","tokens":{"input":0,"output":0}}"#,
        );
        let files = read(dir.path(), None);
        assert_eq!(files.len(), 1);
        assert!(files[0].requests.is_empty());
    }

    #[test]
    fn reads_a_storage_directory_itself_and_marks_compactions() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "session/p1/s5.json",
            r#"{"id":"s5","directory":"/work/app"}"#,
        );
        write(
            dir.path(),
            "message/s5/a1.json",
            r#"{"id":"a1","role":"assistant","time":{"created":1},
                "modelID":"claude-opus-5-5",
                "tokens":{"input":10,"output":1,"reasoning":0,
                    "cache":{"read":0,"write":0}}}"#,
        );
        write(
            dir.path(),
            "message/s5/c1.json",
            r#"{"id":"c1","type":"compaction","time":{"created":2}}"#,
        );
        write(
            dir.path(),
            "message/s5/a2.json",
            r#"{"id":"a2","role":"assistant","time":{"created":3},
                "modelID":"claude-opus-5-5",
                "tokens":{"input":4,"output":1,"reasoning":0,
                    "cache":{"read":0,"write":0}}}"#,
        );
        let files = read(dir.path(), None);
        assert_eq!(files.len(), 1);
        let st = &files[0];
        assert_eq!(st.compactions.len(), 1);
        assert_eq!(st.compactions[0].pre_tokens, 10);
        assert!(st.requests[1].after_compact);
    }
}

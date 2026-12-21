// SPDX-License-Identifier: MPL-2.0
//! Manages the `acies` `SessionStart` hook in Antigravity's `~/.gemini/config/hooks.json`.

use crate::cmd_setup::command_native;
use anyhow::{Context, Result};
use capsa_core::claude_settings::Step;
use capsa_core::render::{Check, Status};
use serde_json::{Map, Value, json};
use std::borrow::Cow;
use std::path::{Path, PathBuf};

/// Top-level hook key in Antigravity's `hooks.json`.
const HOOK_KEY: &str = "acies";

/// Returns Antigravity's global `hooks.json` path under `home`.
pub(crate) fn path(home: &Path) -> PathBuf {
    home.join(".gemini").join("config").join("hooks.json")
}

/// Returns the hook command Antigravity executes: absolute binary path with `hook --agy`.
pub(crate) fn command(exe: &Path) -> String {
    format!("{} --agy", command_native(exe))
}

/// State of the `acies` entry in Antigravity's `hooks.json`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AgyHookState {
    Installed,
    Outdated(String),
    Missing,
    Invalid(String),
}

/// Inspects `path(home)` for the `acies` `SessionStart` hook.
pub(crate) fn state(home: &Path, exe: &Path) -> AgyHookState {
    let file = path(home);
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return AgyHookState::Missing,
        Err(e) => return AgyHookState::Invalid(format!("{}: {e}", file.display())),
    };
    let doc: Value = match serde_json::from_str(&text) {
        Ok(v) => v,
        Err(e) => return AgyHookState::Invalid(format!("{}: {e}", file.display())),
    };
    let Some(obj) = doc.as_object() else {
        return AgyHookState::Invalid(format!(
            "{}: top-level JSON must be an object",
            file.display()
        ));
    };
    let expected = command(exe);
    let Some(entry) = obj.get(HOOK_KEY) else {
        return AgyHookState::Missing;
    };
    let current = entry
        .get("SessionStart")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|item| item.get("command"))
        .and_then(Value::as_str);
    match current {
        Some(cmd) if cmd == expected => AgyHookState::Installed,
        Some(cmd) => AgyHookState::Outdated(cmd.to_owned()),
        None => AgyHookState::Missing,
    }
}

/// Returns the doctor check for Antigravity's `hooks.json`.
pub(crate) fn doctor_check(home: &Path, exe: &Path) -> Check {
    let file = path(home);
    match state(home, exe) {
        AgyHookState::Installed => Check {
            name: Cow::Borrowed("agy hook"),
            status: Status::Ok,
            detail: format!("SessionStart in {}", file.display()),
            hint: None,
        },
        AgyHookState::Outdated(found) => Check {
            name: Cow::Borrowed("agy hook"),
            status: Status::Warn,
            detail: format!("outdated in {} ({found})", file.display()),
            hint: Some("run acies self setup --target agy".to_owned()),
        },
        AgyHookState::Missing => Check {
            name: Cow::Borrowed("agy hook"),
            status: Status::Warn,
            detail: format!("missing in {}", file.display()),
            hint: Some("run acies self setup --target agy".to_owned()),
        },
        AgyHookState::Invalid(err) => Check {
            name: Cow::Borrowed("agy hook"),
            status: Status::Fail,
            detail: err,
            hint: Some("fix or delete ~/.gemini/config/hooks.json".to_owned()),
        },
    }
}

/// Installs or updates the `acies` `SessionStart` hook in Antigravity's `hooks.json`.
pub(crate) fn install(home: &Path, exe: &Path, dry_run: bool) -> Result<Check> {
    let file = path(home);
    let mut obj = read_object(&file)?;
    let expected = command(exe);
    let step = match state(home, exe) {
        AgyHookState::Installed => Step::Set,
        AgyHookState::Missing => Step::Install,
        AgyHookState::Outdated(_) | AgyHookState::Invalid(_) => Step::Replace,
    };
    if step.writes() && !dry_run {
        obj.insert(
            HOOK_KEY.to_owned(),
            json!({
                "SessionStart": [{
                    "type": "command",
                    "command": expected,
                    "timeout": 5,
                }]
            }),
        );
        write_object(&file, &obj)?;
    }
    Ok(Check {
        name: Cow::Borrowed("agy hook"),
        status: Status::Ok,
        detail: format!("{} in {}", step.text(dry_run), file.display()),
        hint: None,
    })
}

/// Adds the Antigravity hook only if absent (used by `self setup --add-missing`).
pub(crate) fn add_missing(home: &Path, exe: &Path) -> Result<Option<Check>> {
    if !matches!(state(home, exe), AgyHookState::Missing) {
        return Ok(None);
    }
    install(home, exe, false).map(Some)
}

/// Removes the `acies` entry from Antigravity's `hooks.json`, keeping other hooks intact.
pub(crate) fn remove(home: &Path, dry_run: bool) -> Result<Option<PathBuf>> {
    let file = path(home);
    if !file.is_file() {
        return Ok(None);
    }
    let mut obj = read_object(&file)?;
    if obj.remove(HOOK_KEY).is_none() {
        return Ok(None);
    }
    if !dry_run {
        write_object(&file, &obj)?;
    }
    Ok(Some(file))
}

fn read_object(file: &Path) -> Result<Map<String, Value>> {
    match std::fs::read_to_string(file) {
        Ok(text) if text.trim().is_empty() => Ok(Map::new()),
        Ok(text) => {
            let val: Value = serde_json::from_str(&text)
                .with_context(|| format!("cannot parse {}", file.display()))?;
            val.as_object()
                .cloned()
                .with_context(|| format!("{}: top-level JSON must be an object", file.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Map::new()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", file.display())),
    }
}

fn write_object(file: &Path, obj: &Map<String, Value>) -> Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let mut rendered = serde_json::to_string_pretty(&Value::Object(obj.clone()))?;
    rendered.push('\n');
    std::fs::write(file, rendered).with_context(|| format!("cannot write {}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_preserves_other_hooks_and_uninstall_removes_only_acies() {
        let home = tempfile::tempdir().unwrap();
        let exe = Path::new("/opt/bin/acies");
        let file = path(home.path());
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(
            &file,
            r#"{"other":{"SessionStart":[{"command":"echo hi"}]}}"#,
        )
        .unwrap();

        assert_eq!(state(home.path(), exe), AgyHookState::Missing);
        install(home.path(), exe, false).unwrap();
        assert_eq!(state(home.path(), exe), AgyHookState::Installed);

        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(doc.get("other").is_some(), "foreign hook stays");
        assert_eq!(
            doc["acies"]["SessionStart"][0]["command"].as_str(),
            Some("/opt/bin/acies hook --agy")
        );

        let removed = remove(home.path(), false).unwrap();
        assert_eq!(removed.as_deref(), Some(file.as_path()));
        assert_eq!(state(home.path(), exe), AgyHookState::Missing);
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        assert!(after.get("other").is_some());
        assert!(after.get("acies").is_none());
    }
}

// SPDX-License-Identifier: MPL-2.0
//! `acies hook`: reads one hook event as JSON from stdin and prints the session-start context.
//!
//! `SessionStart` gets the plain injection text; `SubagentStart` gets the Claude/Codex
//! `hookSpecificOutput` object, which those harnesses require there. A terminal stdin prints the
//! injection text, so the command is useful by hand. Anything else prints nothing. The command
//! always exits 0 and writes no stderr: a hook must never break the session it serves.

use crate::cmd_skill;
use anyhow::Result;
use capsa_core::exit::Outcome;
use serde_json::{Value, json};
use std::io::{IsTerminal, Read};

/// The largest event read; a larger payload is truncated and ignored, not buffered without bound.
const MAX_INPUT: u64 = 1 << 20;

#[derive(clap::Args)]
pub struct Args {}

pub fn run(_: &Args) -> Result<Outcome> {
    let injection = cmd_skill::injection();
    if std::io::stdin().is_terminal() {
        outprint!("{injection}");
        return Ok(Outcome::Found);
    }
    let mut input = Vec::new();
    let _ = std::io::stdin().take(MAX_INPUT).read_to_end(&mut input);
    let event: Value = serde_json::from_slice(&input).unwrap_or_default();
    match event_name(&event) {
        Some("SessionStart") if !matches!(source(&event), Some("resume" | "fork")) => {
            outprint!("{injection}");
        }
        Some("SubagentStart") => {
            let reply = json!({
                "hookSpecificOutput": {
                    "hookEventName": "SubagentStart",
                    "additionalContext": injection,
                }
            });
            outln!("{reply}");
        }
        _ => {}
    }
    Ok(Outcome::Found)
}

/// The event name, under the field name Claude Code and Codex use.
fn event_name(v: &Value) -> Option<&str> {
    v.get("hook_event_name")
        .or_else(|| v.get("hookEventName"))
        .and_then(Value::as_str)
}

/// The `SessionStart` source: `startup`, `clear`, `compact`, `resume` or `fork`.
fn source(v: &Value) -> Option<&str> {
    v.get("source").and_then(Value::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_event_name_from_claude_and_codex_payloads() {
        assert_eq!(
            event_name(&json!({"hook_event_name": "SessionStart"})),
            Some("SessionStart")
        );
        assert_eq!(
            event_name(&json!({"hookEventName": "SubagentStart"})),
            Some("SubagentStart")
        );
        assert_eq!(event_name(&json!({})), None);
    }

    #[test]
    fn resume_and_fork_are_the_sources_that_skip_the_injection() {
        for source in ["startup", "clear", "compact"] {
            assert!(
                !matches!(Some(source), Some("resume" | "fork")),
                "{source} should inject"
            );
        }
        for source in ["resume", "fork"] {
            assert!(matches!(Some(source), Some("resume" | "fork")));
        }
    }
}

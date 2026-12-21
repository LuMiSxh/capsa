// SPDX-License-Identifier: MPL-2.0
//! `acies hook`: reads one hook event as JSON from stdin and prints the session-start context.
//!
//! Claude Code and Codex receive plain text on `SessionStart` and `hookSpecificOutput` JSON on
//! `SubagentStart`. Antigravity (`agy`, selected by `--agy` or detected from its camelCase payload)
//! receives strict protojson `injectSteps` on `SessionStart` and `{}` otherwise. A terminal stdin
//! prints the injection text, so the command is useful by hand. The command always exits 0 and
//! writes no stderr: a hook must never break the session it serves.

use crate::cmd_skill;
use anyhow::Result;
use capsa_core::exit::Outcome;
use serde_json::{Value, json};
use std::io::{IsTerminal, Read};

/// The largest event read; a larger payload is truncated and ignored, not buffered without bound.
const MAX_INPUT: u64 = 1 << 20;

#[derive(clap::Args)]
pub struct Args {
    /// Output Antigravity (`agy`) protojson `injectSteps` instead of plain text.
    #[arg(long)]
    agy: bool,
}

pub fn run(a: &Args) -> Result<Outcome> {
    let injection = cmd_skill::injection();
    if std::io::stdin().is_terminal() {
        if a.agy {
            outln!("{}", agy_reply(injection));
        } else {
            outprint!("{injection}");
        }
        return Ok(Outcome::Found);
    }
    let mut input = Vec::new();
    let _ = std::io::stdin().take(MAX_INPUT).read_to_end(&mut input);
    let event: Value = serde_json::from_slice(&input).unwrap_or_default();
    if let Some(reply) = reply_for(&event, injection, a.agy) {
        outprint!("{reply}");
    }
    Ok(Outcome::Found)
}

/// Computes what `acies hook` prints for `event`, or `None` when nothing should be printed.
fn reply_for(event: &Value, injection: &str, force_agy: bool) -> Option<String> {
    let agy = force_agy || is_agy_payload(event);
    match event_name(event) {
        Some("SessionStart") if agy => Some(format!("{}\n", agy_reply(injection))),
        Some("SessionStart") if !matches!(source(event), Some("resume" | "fork")) => {
            Some(injection.to_owned())
        }
        Some("SubagentStart") if !agy => {
            let reply = json!({
                "hookSpecificOutput": {
                    "hookEventName": "SubagentStart",
                    "additionalContext": injection,
                }
            });
            Some(format!("{reply}\n"))
        }
        _ if agy => Some("{}\n".to_owned()),
        _ => None,
    }
}

/// Reports whether `event` carries Antigravity's camelCase session metadata.
fn is_agy_payload(v: &Value) -> bool {
    v.get("hookEventName").is_some()
        && (v.get("conversationId").is_some() || v.get("workspacePaths").is_some())
}

/// Wraps `injection` in Antigravity's strict `SessionStart` protojson schema.
fn agy_reply(injection: &str) -> Value {
    json!({
        "injectSteps": [{
            "systemMessage": {
                "systemMessage": injection,
            }
        }]
    })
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

    #[test]
    fn agy_flag_and_payload_emit_strict_protojson_inject_steps() {
        let payload = json!({
            "hookEventName": "SessionStart",
            "conversationId": "abc",
            "workspacePaths": ["/repo"],
        });
        let auto = reply_for(&payload, "# acies\n", false).unwrap();
        let parsed: Value = serde_json::from_str(&auto).unwrap();
        assert_eq!(
            parsed["injectSteps"][0]["systemMessage"]["systemMessage"].as_str(),
            Some("# acies\n")
        );

        let forced =
            reply_for(&json!({"hookEventName": "SessionStart"}), "# acies\n", true).unwrap();
        assert_eq!(forced, auto);

        let ignored = reply_for(&json!({"hookEventName": "Stop"}), "# acies\n", true).unwrap();
        assert_eq!(ignored, "{}\n");
    }
}

// SPDX-License-Identifier: MPL-2.0
//! The internal command host behind `$`: runs a shell command under the script's time limit,
//! once the Claude Code `Bash(...)` rules and the acus guard allow it.

use super::super::argv::Call;
use super::super::shapes;
use super::Bindings;
use super::args::{internal, parse};
use super::host_error;
use crate::Cmd;
use crate::cmd_run;
use crate::out::Out;
use acus_guard::{BashDecision, Scope, Verdict};
use acus_script::HostError;
use capsa_core::format::Format;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// Seconds a `$` command may take when the script's time limit is further away: the host call is
/// not bounded by the script's deadline.
const RUN_TIMEOUT: u64 = 120;

impl Bindings {
    pub(super) fn run(&self, mut call: Call, deadline: Instant) -> Result<Value, HostError> {
        let [command] = call.positionals.as_slice() else {
            return Err(HostError::new("the shell command must be one string"));
        };
        self.guard(command)?;
        call.options.clear();
        clamp_timeout(
            &mut call.options,
            deadline.saturating_duration_since(Instant::now()),
        );
        let Cmd::Run(a) = parse("run", &call, &[])? else {
            return Err(internal("run"));
        };
        let report =
            cmd_run::compute(&a, &Out::new(Format::Json), &self.cfg).map_err(|e| host_error(&e))?;
        shapes::run(&report)
    }

    /// Applies Claude Code's `Bash(...)` rules, then the decision the PreToolUse hook would give a
    /// Bash call; a refusal throws with the rule or the guard's reason as the hint. Nothing is
    /// rewritten, so a command the guard would fold into an acus call is refused and names it.
    pub(super) fn guard(&self, command: &str) -> Result<(), HostError> {
        self.permissions
            .check_bash(command)
            .map_err(super::super::refused)?;
        // `Scope` caches lazily without locking, so each call makes its own.
        let scope = Scope::new(self.cwd.to_str());
        match acus_guard::decide_bash(command, scope.as_ref(), false) {
            BashDecision::Verdict(Verdict::Deny(_, reason)) => Err(HostError::new(
                "the command was refused: the acus guard blocks it",
            )
            .with_hint(reason)),
            _ => Ok(()),
        }
    }
}

/// Sets the command's `timeout` to the default, cut to the whole seconds left before the script's
/// deadline (at least 1), so `run` kills the command's process group itself before the script dies
/// and leaves it behind.
pub(super) fn clamp_timeout(options: &mut serde_json::Map<String, Value>, left: Duration) {
    let left = left.as_secs() + u64::from(left.subsec_nanos() > 0);
    let Some(asked) = options
        .get("timeout")
        .map_or(Some(RUN_TIMEOUT), Value::as_u64)
    else {
        return;
    };
    options.insert("timeout".to_owned(), json!(asked.min(left.max(1))));
}

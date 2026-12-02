// SPDX-License-Identifier: MPL-2.0
//! `acies self`: the commands about acies itself, as opposed to the work it does on code.

use crate::{cmd_doctor, cmd_setup, cmd_skill, cmd_uninstall, cmd_update};
use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;

#[derive(clap::Args)]
pub struct Args {
    #[command(subcommand)]
    action: Action,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Replace this binary with the latest GitHub release and reinstall the skill.
    Update(cmd_update::Args),
    /// Install the skill and register the SessionStart and SubagentStart hooks.
    Setup(cmd_setup::Args),
    /// Check the install, skill, hooks and opencode plugin; exit 1 when a check fails.
    Doctor(cmd_doctor::Args),
    /// Print the injected session text, the full skill, or install it with `--install`.
    Skill(cmd_skill::Args),
    /// Remove this binary, the installed skill and the hooks acies registered.
    Uninstall(cmd_uninstall::Args),
}

pub fn run(a: Args, format: Format) -> Result<Outcome> {
    match a.action {
        Action::Update(a) => cmd_update::run(a, format),
        Action::Setup(a) => cmd_setup::run(&a, format),
        Action::Doctor(a) => cmd_doctor::run(format, a.fix),
        Action::Skill(a) => cmd_skill::run(a),
        Action::Uninstall(a) => cmd_uninstall::run(&a, format),
    }
}

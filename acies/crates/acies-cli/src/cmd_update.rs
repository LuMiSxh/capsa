// SPDX-License-Identifier: MPL-2.0
//! `acies self update`: replaces this binary with the latest release, then reinstalls the skill and
//! adds the hooks that release registers.

use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;

#[cfg(feature = "cmd-update")]
use capsa_core::hint::hinted;
#[cfg(feature = "cmd-update")]
pub use capsa_core::update::UpdateArgs as Args;

#[cfg(not(feature = "cmd-update"))]
#[derive(clap::Args)]
pub struct Args {}

#[cfg(not(feature = "cmd-update"))]
pub fn run(_: Args, _format: Format) -> Result<Outcome> {
    Err(capsa_core::hint::update_unavailable(
        "acies",
        "acies/crates/acies-cli",
    ))
}

#[cfg(feature = "cmd-update")]
pub fn run(a: Args, format: Format) -> Result<Outcome> {
    capsa_core::update::run(&crate::TOOL, a, format, |report| {
        for target in skill_targets()? {
            capsa_core::update::reinstall_skill(&report.exe, "acies", Some(target), format)?;
        }
        add_missing_hooks(report, format)
    })
}

/// Adds the hooks that the new release registers and the old settings lack. The new binary runs
/// this, because only it knows its hooks. It prints nothing when no hook is missing.
#[cfg(feature = "cmd-update")]
fn add_missing_hooks(report: &capsa_core::update::Report, format: Format) -> Result<()> {
    use std::process::{Command, Stdio};

    let mut child = Command::new(&report.exe);
    child.args(["self", "setup", "--add-missing"]);
    if format == Format::Json {
        child.stdout(Stdio::null());
    }
    if child.status().is_ok_and(|s| s.success()) {
        Ok(())
    } else {
        Err(hinted(
            "cannot add the hooks of this release",
            "run acies self setup",
        ))
    }
}

/// Returns each agent target that already holds the skill, so the reinstall updates only those.
#[cfg(feature = "cmd-update")]
fn skill_targets() -> Result<Vec<&'static str>> {
    use anyhow::Context;
    use capsa_core::skill::{Target, installed_targets};

    let home = std::env::home_dir().context("no home directory")?;
    let targets: Vec<&'static str> = installed_targets(&home, crate::cmd_skill::SKILL_DEF.tool)
        .into_iter()
        .map(|target| match target {
            Target::Claude => "claude",
            Target::Codex => "codex",
            Target::Opencode => "opencode",
            Target::Agy => "agy",
            Target::All => "all",
        })
        .collect();
    if targets.is_empty() {
        Ok(vec!["claude"])
    } else {
        Ok(targets)
    }
}

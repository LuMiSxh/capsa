// SPDX-License-Identifier: MPL-2.0
//! `acies self uninstall`: removes the skill acies installed and the hooks it registered, then
//! the binary.

use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;

#[derive(clap::Args)]
pub struct Args {
    /// Print what would be removed and remove nothing.
    #[arg(long)]
    dry_run: bool,
}

#[cfg(not(feature = "cmd-update"))]
pub fn run(_: &Args, _format: Format) -> Result<Outcome> {
    Err(capsa_core::hint::uninstall_unavailable("acies"))
}

/// Removes the hooks and skill files first, so nothing outlives the binary it describes. The
/// binary is checked beforehand: a refusal there leaves them in place.
#[cfg(feature = "cmd-update")]
pub fn run(a: &Args, format: Format) -> Result<Outcome> {
    use anyhow::Context;
    use capsa_core::hint::ResultExt;
    use capsa_core::update::uninstall_run;

    let home = std::env::home_dir().context("no home directory")?;
    let outcome = uninstall_run(&crate::TOOL, a.dry_run, format, |dry_run| {
        let hooks = crate::cmd_setup::remove_hooks(dry_run)?;
        for (event, file) in hooks {
            if format != Format::Json {
                outln!("{} hook {event} in {}", verb(dry_run), file.display());
            }
        }
        if let Some(file) = crate::agy_hooks::remove(&home, dry_run)?
            && format != Format::Json
        {
            outln!("{} hook SessionStart in {}", verb(dry_run), file.display());
        }
        let files =
            capsa_core::skill::uninstall(&home, &crate::cmd_skill::SKILL_DEF, dry_run).hinted()?;
        let plugin = crate::cmd_setup::remove_opencode_plugin(dry_run)?;
        if format != Format::Json {
            for file in files.into_iter().chain(plugin) {
                outln!("{} {}", verb(dry_run), file.display());
            }
        }
        Ok(())
    })?;
    Ok(outcome)
}

#[cfg(feature = "cmd-update")]
fn verb(dry_run: bool) -> &'static str {
    if dry_run { "would remove" } else { "removed" }
}

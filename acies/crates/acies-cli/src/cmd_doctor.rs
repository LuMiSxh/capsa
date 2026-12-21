// SPDX-License-Identifier: MPL-2.0
//! `acies self doctor`: checks the install, skill, hooks and opencode plugin. Exit 1 when a check
//! fails; warnings do not change the exit code.

#[cfg(feature = "cmd-update")]
use crate::TOOL;
use crate::agy_hooks;
use crate::cmd_setup::{self, hooks};
use crate::cmd_skill::{SKILL_DEF, injection};
use anyhow::{Context, Result};
use capsa_core::doctor::{check, emit_report, repair_hooks, repair_skill};
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::hint::ResultExt;
use capsa_core::hooks::{Agent, HookFile, HookState};
use capsa_core::render::{Check, Doctor, Group, Status};
use capsa_core::skill::{self, SkillState, Target};
use std::path::Path;

#[derive(clap::Args)]
pub struct Args {
    /// Repairs what is safe to repair first: updates an outdated skill and adds or updates hooks.
    #[arg(long)]
    pub fix: bool,
}

pub fn run(format: Format, fix: bool) -> Result<Outcome> {
    let home = std::env::home_dir().context("no home directory")?;
    let exe = std::env::current_exe().context("cannot tell which binary runs")?;
    let fixed = fix.then(|| repair(&home, &exe)).transpose()?;
    let mut groups = vec![
        install_group(&exe),
        skill_group(&home),
        hooks_group(&home, &exe),
    ];
    if Target::Opencode.present(&home)
        || cmd_setup::plugin_path().exists()
        || cmd_setup::inject_path().exists()
    {
        groups.push(opencode_group());
    }
    groups.push(legacy_group());
    emit_report(
        &Doctor::new("acies", env!("CARGO_PKG_VERSION"), groups),
        fixed,
        format,
    )
}

fn install_group(exe: &Path) -> Group {
    let mut checks = vec![check(
        "version",
        Status::Ok,
        format!("acies {}", env!("CARGO_PKG_VERSION")),
        None,
    )];
    checks.push(check("binary", Status::Ok, exe.display().to_string(), None));
    #[cfg(feature = "cmd-update")]
    checks.push(capsa_core::doctor::update_check(
        &TOOL,
        &capsa_core::update::check(&TOOL),
    ));
    Group {
        name: "install",
        checks,
    }
}

fn skill_group(home: &Path) -> Group {
    let checks = [Target::Claude, Target::Codex, Target::Opencode, Target::Agy]
        .into_iter()
        .filter(|target| target.present(home))
        .map(|target| skill_check(home, target))
        .collect();
    Group {
        name: "skill",
        checks,
    }
}

fn skill_check(home: &Path, target: Target) -> Check {
    let name = match target {
        Target::Claude => "claude skill",
        Target::Codex => "codex skill",
        Target::Opencode => "opencode skill",
        Target::Agy => "agy skill",
        Target::All => "skill",
    };
    let dirs = target
        .dirs(home, SKILL_DEF.tool)
        .iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    match skill::state(home, &SKILL_DEF, target) {
        SkillState::Current => check(name, Status::Ok, format!("current in {dirs}"), None),
        SkillState::Outdated => check(
            name,
            Status::Warn,
            format!("outdated in {dirs}"),
            Some("run acies self setup"),
        ),
        SkillState::Missing => check(
            name,
            Status::Warn,
            format!("not installed in {dirs}"),
            Some("run acies self setup"),
        ),
    }
}

fn hooks_group(home: &Path, exe: &Path) -> Group {
    let mut checks = Vec::new();
    for agent in [Agent::ClaudeCode, Agent::Codex] {
        if !agent.path().exists() {
            continue;
        }
        let file = match HookFile::open(agent) {
            Ok(file) => file,
            Err(e) => {
                checks.push(check(
                    "hooks",
                    Status::Fail,
                    e.to_string(),
                    Some("fix or delete the hooks file; the message names the problem"),
                ));
                continue;
            }
        };
        let mut any = false;
        for spec in hooks(agent, exe) {
            let state = file.state(&spec);
            any |= !matches!(state, HookState::Missing);
            checks.push(state.check(&spec, "acies self setup"));
        }
        if agent == Agent::Codex && any {
            checks.push(check(
                "codex trust",
                Status::Warn,
                "hooks are registered but may be untrusted",
                Some("run /hooks in Codex and trust the acies entries"),
            ));
        }
    }
    if Target::Agy.present(home) {
        checks.push(agy_hooks::doctor_check(home, exe));
    }
    Group {
        name: "hooks",
        checks,
    }
}

fn opencode_group() -> Group {
    let plugin = cmd_setup::plugin_path();
    let inject = cmd_setup::inject_path();
    let mut checks = Vec::new();
    if plugin.exists() {
        checks.push(check(
            "plugin",
            Status::Ok,
            plugin.display().to_string(),
            None,
        ));
    } else {
        checks.push(check(
            "plugin",
            Status::Warn,
            "not installed",
            Some("run acies self setup --target opencode"),
        ));
    }
    let current = std::fs::read_to_string(&inject).is_ok_and(|text| text == injection());
    checks.push(if current {
        check("injection", Status::Ok, inject.display().to_string(), None)
    } else {
        check(
            "injection",
            Status::Warn,
            format!("missing or outdated: {}", inject.display()),
            Some("run acies self setup --target opencode"),
        )
    });
    Group {
        name: "opencode",
        checks,
    }
}

/// A warning when Claude Code still runs an acus hook; acies does not touch those entries.
fn legacy_group() -> Group {
    let settings = capsa_core::claude_settings::path();
    let found = std::fs::read_to_string(&settings)
        .ok()
        .filter(|text| text.contains("acus hook") || text.contains("acus guard"));
    let checks = match found {
        Some(_) => vec![check(
            "acus hooks",
            Status::Warn,
            format!("entries remain in {}", settings.display()),
            Some("remove them by hand, since acus is retired"),
        )],
        None => vec![check("acus hooks", Status::Ok, "none", None)],
    };
    Group {
        name: "legacy",
        checks,
    }
}

/// Repairs what `--fix` may change: an outdated skill and missing hooks. A missing skill, a
/// deletion and a config value keep their hint.
fn repair(home: &Path, exe: &Path) -> Result<Vec<Check>> {
    let mut fixed = Vec::new();
    for target in [Target::Claude, Target::Codex, Target::Opencode, Target::Agy] {
        if target.present(home) {
            fixed.extend(repair_skill(home, &SKILL_DEF, target, "skill")?);
        }
    }
    for agent in [Agent::ClaudeCode, Agent::Codex] {
        if !agent.path().exists() {
            continue;
        }
        let Ok(mut file) = HookFile::open(agent) else {
            continue;
        };
        let checks = repair_hooks(&mut file, &hooks(agent, exe));
        if !checks.is_empty() {
            file.write().hinted()?;
            fixed.extend(checks);
        }
    }
    if Target::Opencode.present(home) {
        fixed.extend(cmd_setup::repair_opencode()?);
    }
    if Target::Agy.present(home)
        && matches!(
            agy_hooks::state(home, exe),
            agy_hooks::AgyHookState::Missing | agy_hooks::AgyHookState::Outdated(_)
        )
    {
        fixed.push(agy_hooks::install(home, exe, false)?);
    }
    Ok(fixed)
}

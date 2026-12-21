// SPDX-License-Identifier: MPL-2.0
//! `acies self setup`: installs the skill and registers acies's hooks with Claude Code, Codex,
//! opencode and Antigravity (`agy`).

use crate::agy_hooks;
use crate::cmd_skill::{SKILL_DEF, injection};
use anyhow::{Context, Result};
use capsa_core::claude_settings::{Step, runs};
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::hint::{ResultExt, hinted};
use capsa_core::hooks::{Agent, HookFile, HookSpec};
use capsa_core::render::{Check, Doc, Render, Status, emit};
use capsa_core::skill::{self, SkillState, Target, installed_targets};
use serde::Serialize;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct Args {
    /// Which agent gets the skill and hooks; `auto` covers every harness that has a home here.
    #[arg(long, value_enum, default_value_t = SetupTarget::Auto)]
    target: SetupTarget,
    /// Print what would change and change nothing.
    #[arg(long, conflicts_with = "add_missing")]
    dry_run: bool,
    /// Add only the hooks that are missing to harnesses that already have the skill.
    #[arg(long)]
    add_missing: bool,
}

/// The harnesses a setup run covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum SetupTarget {
    Auto,
    Claude,
    Codex,
    Opencode,
    Agy,
    All,
}

impl SetupTarget {
    /// The core skill targets this covers under `home`; `auto` keeps the present harnesses.
    fn targets(self, home: &Path) -> Vec<Target> {
        match self {
            Self::Claude => vec![Target::Claude],
            Self::Codex => vec![Target::Codex],
            Self::Opencode => vec![Target::Opencode],
            Self::Agy => vec![Target::Agy],
            Self::All => vec![Target::Claude, Target::Codex, Target::Opencode, Target::Agy],
            Self::Auto => [Target::Claude, Target::Codex, Target::Opencode, Target::Agy]
                .into_iter()
                .filter(|t| t.present(home))
                .collect(),
        }
    }
}

/// The command Claude Code runs: the binary on PATH, so a chezmoi-managed settings file can hold
/// the entry without knowing the install path.
const CLAUDE_COMMAND: &str = "acies hook";

/// The native form Windows agents run; a path with a space is quoted, which cmd.exe and
/// PowerShell both accept.
pub(crate) fn command_native(exe: &Path) -> String {
    let exe = exe.display().to_string();
    if exe.contains(' ') {
        format!("\"{exe}\" hook")
    } else {
        format!("{exe} hook")
    }
}

/// Claims a hook command that runs `acies hook`, in any quoting.
fn owns_hook(command: &str) -> bool {
    runs(command, "acies", "hook")
}

/// The hooks acies registers with Claude Code and Codex: one at session start, one per subagent.
pub(crate) fn hooks(agent: Agent, exe: &Path) -> Vec<HookSpec> {
    let native = command_native(exe);
    let (command, windows): (Cow<'static, str>, Option<Cow<'static, str>>) = match agent {
        Agent::ClaudeCode => (Cow::Borrowed(CLAUDE_COMMAND), None),
        _ => (Cow::Owned(native.clone()), Some(Cow::Owned(native))),
    };
    vec![
        HookSpec {
            event: "SessionStart",
            matcher: Some("startup|clear|compact"),
            command: command.clone(),
            command_windows: windows.clone(),
            owns: owns_hook,
            legacy: None,
        },
        HookSpec {
            event: "SubagentStart",
            matcher: None,
            command,
            command_windows: windows,
            owns: owns_hook,
            legacy: None,
        },
    ]
}

/// The `opencode.ts` plugin: it seeds every session, root or child, once with the same text the
/// other harnesses inject.
const PLUGIN: &str = r#"import { Plugin } from "@opencode/plugin"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

const here = dirname(fileURLToPath(import.meta.url))

function injected(): string {
  try {
    return readFileSync(join(here, "..", "skills", "acies", "INJECT.md"), "utf8")
  } catch {
    return ""
  }
}

export default Plugin.define({
  id: "acies",
  async setup(ctx) {
    const text = injected()
    if (!text) return
    const seeded = new Set<string>()
    await ctx.session.hook("context", (event) => {
      if (seeded.has(event.sessionID)) return
      seeded.add(event.sessionID)
      event.system.push({ type: "text", text })
    })
  },
})
"#;

/// The opencode plugin file under the effective config directory.
pub fn plugin_path() -> PathBuf {
    capsa_core::opencode::config_dir()
        .join("plugins")
        .join("acies.ts")
}

/// The file the opencode plugin reads, beside the installed skill.
pub(crate) fn inject_path() -> PathBuf {
    capsa_core::opencode::config_dir()
        .join("skills")
        .join("acies")
        .join("INJECT.md")
}

/// What one setup run did, one check per step.
#[derive(Debug, Serialize)]
pub struct Setup {
    pub dry_run: bool,
    pub checks: Vec<Check>,
}

impl Render for Setup {
    fn doc(&self, doc: &mut Doc) {
        doc.title("acies self setup");
        for check in &self.checks {
            doc.check(check);
        }
        if self.dry_run {
            doc.line("dry run: nothing was written");
        }
    }
}

fn check(name: &'static str, detail: String, hint: Option<&str>) -> Check {
    Check {
        name: Cow::Borrowed(name),
        status: Status::Ok,
        detail,
        hint: hint.map(str::to_owned),
    }
}

pub fn run(a: &Args, format: Format) -> Result<Outcome> {
    if a.add_missing {
        return add_missing(format);
    }
    let home = std::env::home_dir().context("no home directory")?;
    let exe = std::env::current_exe().context("cannot tell which binary runs")?;
    let targets = a.target.targets(&home);
    if targets.is_empty() {
        return Err(hinted(
            "no agent home found",
            "install Claude Code, Codex, opencode or Antigravity, or pass --target claude|codex|opencode|agy",
        ));
    }
    let mut checks = Vec::new();
    for target in &targets {
        checks.push(skill_check(&home, *target, a.dry_run)?);
    }
    let codex = targets.contains(&Target::Codex);
    for agent in [Agent::ClaudeCode, Agent::Codex] {
        if (agent == Agent::ClaudeCode && !targets.contains(&Target::Claude))
            || (agent == Agent::Codex && !codex)
        {
            continue;
        }
        checks.extend(hooks_for(agent, &exe, a.dry_run)?);
    }
    if targets.contains(&Target::Opencode) {
        checks.extend(opencode_checks(a.dry_run)?);
    }
    if targets.contains(&Target::Agy) {
        checks.push(agy_hooks::install(&home, &exe, a.dry_run)?);
    }
    if codex {
        checks.push(Check {
            name: Cow::Borrowed("codex hooks"),
            status: Status::Warn,
            detail: "registered; trust them in /hooks before they run".to_owned(),
            hint: Some("run /hooks in Codex and trust the acies entries".to_owned()),
        });
    }
    emit(
        &Setup {
            dry_run: a.dry_run,
            checks,
        },
        format,
    )
}

/// Installs or checks the skill of one target.
fn skill_check(home: &Path, target: Target, dry_run: bool) -> Result<Check> {
    let state = skill::state(home, &SKILL_DEF, target);
    let step = match state {
        SkillState::Current => Step::Set,
        SkillState::Missing => Step::Install,
        SkillState::Outdated => Step::Replace,
    };
    let dirs = target
        .dirs(home, SKILL_DEF.tool)
        .iter()
        .map(|d| d.display().to_string())
        .collect::<Vec<_>>()
        .join(", ");
    if step.writes() && !dry_run {
        skill::install(home, &SKILL_DEF, target).hinted()?;
    }
    Ok(check(
        "skill",
        format!("{} {dirs}", step.text(dry_run)),
        None,
    ))
}

/// Sets or checks the two hooks of one agent.
fn hooks_for(agent: Agent, exe: &Path, dry_run: bool) -> Result<Vec<Check>> {
    let mut file = HookFile::open(agent).hinted()?;
    let mut checks = Vec::new();
    let mut writes = false;
    for spec in hooks(agent, exe) {
        let step = file.set(&spec);
        writes |= step.writes();
        checks.push(check(
            match spec.event {
                "SessionStart" => "session hook",
                _ => "subagent hook",
            },
            format!("{} in {}", step.text(dry_run), file.path().display()),
            None,
        ));
    }
    if writes && !dry_run {
        file.write().hinted()?;
    }
    Ok(checks)
}

/// Writes or checks the opencode plugin and the injection text it reads.
fn opencode_checks(dry_run: bool) -> Result<Vec<Check>> {
    let plugin = plugin_path();
    let inject = inject_path();
    let text = injection();
    let mut checks = Vec::new();
    let plugin_current = std::fs::read_to_string(&plugin).is_ok_and(|t| t == PLUGIN);
    let inject_current = std::fs::read_to_string(&inject).is_ok_and(|t| t == text);
    if !dry_run {
        if !plugin_current {
            if let Some(dir) = plugin.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&plugin, PLUGIN)?;
        }
        if !inject_current {
            if let Some(dir) = inject.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&inject, text)?;
        }
    }
    checks.push(check(
        "opencode plugin",
        format!(
            "{} {}",
            if plugin_current {
                "already set"
            } else if dry_run {
                "would install"
            } else {
                "installed"
            },
            plugin.display()
        ),
        None,
    ));
    checks.push(check(
        "opencode injection",
        format!(
            "{} {}",
            if inject_current {
                "already set"
            } else if dry_run {
                "would write"
            } else {
                "wrote"
            },
            inject.display()
        ),
        None,
    ));
    Ok(checks)
}

/// Adds the missing hooks to harnesses that already have the skill, for `self update`. It writes
/// nothing when no skill is installed and prints nothing when every hook is there.
fn add_missing(format: Format) -> Result<Outcome> {
    let home = std::env::home_dir().context("no home directory")?;
    let exe = std::env::current_exe().context("cannot tell which binary runs")?;
    let installed = installed_targets(&home, SKILL_DEF.tool);
    let mut checks = Vec::new();
    for agent in [Agent::ClaudeCode, Agent::Codex] {
        let wanted = match agent {
            Agent::ClaudeCode => installed.contains(&Target::Claude),
            Agent::Codex => installed.contains(&Target::Codex),
            _ => false,
        };
        if !wanted || !agent.path().exists() {
            continue;
        }
        let Ok(mut file) = HookFile::open(agent) else {
            continue;
        };
        let mut wrote = false;
        for spec in hooks(agent, &exe) {
            let step = file.add(&spec);
            if step.writes() {
                wrote = true;
                checks.push(check(
                    "hook",
                    format!("{} in {}", step.text(false), file.path().display()),
                    None,
                ));
            }
        }
        if wrote {
            file.write().hinted()?;
        }
    }
    if installed.contains(&Target::Agy)
        && let Some(check) = agy_hooks::add_missing(&home, &exe)?
    {
        checks.push(check);
    }
    if checks.is_empty() {
        return Ok(Outcome::Found);
    }
    emit(
        &Setup {
            dry_run: false,
            checks,
        },
        format,
    )
}

/// Writes or repairs the opencode plugin and the injection file, for `self doctor --fix`.
pub(crate) fn repair_opencode() -> Result<Vec<Check>> {
    opencode_checks(false)
}

/// Removes every hook acies registered, for `self uninstall`. Returns the events removed and the
/// file each came from.
pub fn remove_hooks(dry_run: bool) -> Result<Vec<(&'static str, PathBuf)>> {
    let exe = std::env::current_exe().context("cannot tell which binary runs")?;
    let mut removed = Vec::new();
    for agent in [Agent::ClaudeCode, Agent::Codex] {
        if !agent.path().exists() {
            continue;
        }
        let Ok(mut file) = HookFile::open(agent) else {
            continue;
        };
        let mut wrote = false;
        for spec in hooks(agent, &exe) {
            if file.remove(&spec) {
                wrote = true;
                removed.push((spec.event, file.path().to_path_buf()));
            }
        }
        if wrote && !dry_run {
            file.write().hinted()?;
        }
    }
    Ok(removed)
}

/// Removes the opencode plugin and injection file, for `self uninstall`.
pub fn remove_opencode_plugin(dry_run: bool) -> Result<Vec<PathBuf>> {
    let mut removed = Vec::new();
    for file in [plugin_path(), inject_path()] {
        if !file.is_file() {
            continue;
        }
        if !dry_run {
            std::fs::remove_file(&file)?;
        }
        removed.push(file);
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_claude_hook_names_the_binary_on_path_and_the_codex_hook_its_absolute_path() {
        let exe = Path::new("/home/user/.local/bin/acies");
        assert_eq!(CLAUDE_COMMAND, "acies hook");
        assert_eq!(command_native(exe), "/home/user/.local/bin/acies hook");
        let spaced = Path::new("/home/user/my bin/acies");
        assert_eq!(command_native(spaced), "\"/home/user/my bin/acies\" hook");
        assert!(owns_hook(CLAUDE_COMMAND));
        assert!(owns_hook(&command_native(spaced)));
        assert!(!owns_hook("other hook"));
    }

    #[test]
    fn every_generated_hook_owns_what_it_writes() {
        let exe = Path::new("/home/user/.local/bin/acies");
        for agent in [Agent::ClaudeCode, Agent::Codex] {
            for spec in hooks(agent, exe) {
                assert!(owns_hook(spec.command.as_ref()));
                if let Some(windows) = &spec.command_windows {
                    assert!(owns_hook(windows));
                }
            }
        }
    }

    #[test]
    fn the_plugin_seeds_once_per_session_and_reads_the_injection_file() {
        assert!(PLUGIN.contains("event.sessionID"));
        assert!(PLUGIN.contains("seeded"));
        assert!(PLUGIN.contains("INJECT.md"));
        assert!(PLUGIN.contains("Plugin.define"));
    }
}

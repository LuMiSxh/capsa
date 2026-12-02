// SPDX-License-Identifier: MPL-2.0
//! Registers a tool's hooks in a coding agent's settings, finds out whether they are current, and
//! leaves every other hook and setting as it was. A tool states its hooks as `HookSpec`s; where
//! the agent keeps them is the `Agent`'s business.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::claude_settings::{self, Settings, SettingsError, Step, remove_hook, set_hook_value};

mod spec;
mod state;
mod status_line;
#[cfg(test)]
mod tests;

pub use spec::{HookSpec, HookState};
pub use status_line::{StatusLineSpec, StatusLineState};

/// A coding agent that runs hooks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Agent {
    /// Claude Code, which keeps its hooks in `settings.json`.
    ClaudeCode,
    /// Codex, which keeps its hooks in `$CODEX_HOME/hooks.json` or `~/.codex/hooks.json`.
    Codex,
}

impl Agent {
    /// Returns the file where the agent keeps its hooks.
    pub fn path(self) -> PathBuf {
        match self {
            Self::ClaudeCode => claude_settings::path(),
            Self::Codex => codex_home().join("hooks.json"),
        }
    }
}

/// Returns Codex's home: `CODEX_HOME`, else `~/.codex`.
pub fn codex_home() -> PathBuf {
    std::env::var_os("CODEX_HOME")
        .filter(|value| !value.is_empty())
        .map_or_else(
            || std::env::home_dir().unwrap_or_default().join(".codex"),
            PathBuf::from,
        )
}

/// An agent's hooks document, opened for reading and editing.
///
/// Edits stay in memory until `write`. A write is refused when the file changed since it was
/// opened.
#[derive(Debug)]
pub struct HookFile {
    agent: Agent,
    settings: Settings,
}

impl HookFile {
    /// Opens the agent's own file. A missing file is an empty document.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read or parsed, or holds hooks of the wrong shape.
    pub fn open(agent: Agent) -> Result<Self, SettingsError> {
        Self::open_at(agent, &agent.path())
    }

    /// Opens the document at `path`, which holds hooks in the form `agent` uses.
    ///
    /// # Errors
    ///
    /// Fails as `open` does.
    pub fn open_at(agent: Agent, path: &Path) -> Result<Self, SettingsError> {
        let settings = match agent {
            Agent::ClaudeCode | Agent::Codex => claude_settings::read(path)?,
        };
        Ok(Self { agent, settings })
    }

    /// Returns the file that `write` replaces: the target of a symlink, so the link stays.
    pub fn path(&self) -> &Path {
        &self.settings.path
    }

    /// Returns the parsed document.
    pub fn value(&self) -> &Value {
        &self.settings.value
    }

    /// Returns the parsed document for edits beyond hooks. `write` saves them with the hooks.
    pub fn value_mut(&mut self) -> &mut Value {
        &mut self.settings.value
    }

    /// Returns what the document holds for `spec`.
    pub fn state(&self, spec: &HookSpec) -> HookState {
        spec::state(self.value(), spec)
    }

    /// Makes the hook run `spec.command` under `spec.matcher`, replacing every entry that
    /// `spec.owns` claims.
    ///
    /// An identical entry gives `Step::Set`. A spec without a matcher keeps an entry with its
    /// command that the user scoped with one. Other hooks stay in place.
    pub fn set(&mut self, spec: &HookSpec) -> Step {
        if spec.matcher.is_none() && matches!(self.state(spec), HookState::CustomMatcher { .. }) {
            return Step::Set;
        }
        set_hook_value(
            self.value_mut(),
            spec.event,
            spec.matcher,
            &spec::hook_value(spec),
            spec.owns,
        )
    }

    /// Adds the hook when the tool has no entry under its event, and replaces the entries that
    /// `spec.legacy` claims.
    ///
    /// An entry the tool already has stays, whatever its matcher or command, so an update never
    /// undoes a choice of the user.
    pub fn add(&mut self, spec: &HookSpec) -> Step {
        spec::add(self.value_mut(), spec)
    }

    /// Removes the entries that `spec.owns` claims, and the groups and event they leave empty.
    /// Returns whether an entry was removed.
    pub fn remove(&mut self, spec: &HookSpec) -> bool {
        remove_hook(self.value_mut(), spec.event, spec.owns)
    }

    /// Returns the state of the statusLine that `spec` describes.
    pub fn status_line(&self, spec: &StatusLineSpec) -> StatusLineState {
        status_line::state(self.value(), spec)
    }

    /// Makes the statusLine run `spec.command`, replacing whatever statusLine the document holds.
    ///
    /// An identical command gives `Step::Set`. Check `status_line` first to keep a statusLine that
    /// the tool does not own.
    pub fn set_status_line(&mut self, spec: &StatusLineSpec) -> Step {
        status_line::set(self.value_mut(), spec)
    }

    /// Removes the statusLine when it runs the tool's command, current or older. Returns whether a
    /// statusLine was removed.
    pub fn remove_status_line(&mut self, spec: &StatusLineSpec) -> bool {
        status_line::remove(self.value_mut(), spec)
    }

    /// Writes the document over its file, after copying the old file to `<file>.bak`.
    ///
    /// # Errors
    ///
    /// Fails with `Changed` when the file changed since it was opened, and with `Write` when a
    /// file cannot be written. A failed write leaves the file as it was.
    pub fn write(&self) -> Result<(), SettingsError> {
        match self.agent {
            Agent::ClaudeCode | Agent::Codex => claude_settings::write(&self.settings),
        }
    }
}

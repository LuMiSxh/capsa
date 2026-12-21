// SPDX-License-Identifier: MPL-2.0
//! The `acies` binary: parses the command line and dispatches to the `cmd_*` modules.

#[macro_use]
mod out;

mod agy_hooks;
mod cmd_def;
mod cmd_doctor;
mod cmd_files;
mod cmd_find;
mod cmd_follow;
mod cmd_hook;
mod cmd_map;
mod cmd_outline;
mod cmd_self;
mod cmd_setup;
mod cmd_show;
mod cmd_skill;
mod cmd_uninstall;
mod cmd_update;

mod globs;
mod source;
mod usage;

use anyhow::Result;
use capsa_core::cli::{App, FormatArgs};
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::hint::hinted;
use clap::{Parser, Subcommand};
use std::process::ExitCode;

pub use capsa_core::cli::home;

/// The version of every `--json` document this binary prints. Bump it when a field changes meaning
/// or disappears; adding a field does not need a bump.
pub const SCHEMA: u64 = 1;

/// This binary as the self-update and uninstall code sees it.
#[cfg(feature = "cmd-update")]
pub const TOOL: capsa_core::update::Tool = capsa_core::update::Tool {
    name: "acies",
    version: env!("CARGO_PKG_VERSION"),
};

/// Fast code search and navigation for coding agents. Exit: 0 results, 1 nothing found, 2 error.
#[derive(Parser)]
#[command(name = "acies", version)]
pub struct Cli {
    #[command(flatten)]
    format: FormatArgs,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Regex search; hits grouped by file and enclosing symbol.
    Find(cmd_find::Args),
    /// Find symbol definitions by name or qualified suffix (`Type::method`).
    Def(cmd_def::Args),
    /// Symbols with kinds and line ranges; directories are walked.
    Outline(cmd_outline::Args),
    /// Directory tree with file and line counts, opened as far as a line budget allows.
    Map(cmd_map::Args),
    /// Files under PATH… (default `.`), sorted, one per line; `-g`, `-t`, `--hidden` and `-u` as in `find`; `--lines` adds each file's line count and a total.
    Files(cmd_files::Args),
    /// Print files, line ranges or symbols with line numbers; `REV:path` reads a file as of a
    /// git revision.
    Show(cmd_show::Args),
    /// Who calls a symbol, recursively; `--down` lists what it calls.
    ///
    /// Syntactic only: calls are matched by name in the source, so dynamic and trait dispatch,
    /// function references passed as values and implicit calls (Drop, operators, getters) are
    /// missed. A `?` edge matched by name alone; it is shown but never followed.
    Follow(cmd_follow::Args),
    /// Session-start context for Claude Code, Codex, opencode and Antigravity (`agy`): reads one
    /// hook event as JSON from stdin and prints what the session should start with.
    Hook(cmd_hook::Args),
    /// Installation and health of acies itself: `self update`, `self setup`, `self doctor`,
    /// `self skill`, `self uninstall`.
    #[command(name = "self")]
    Itself(cmd_self::Args),
}

impl App for Cli {
    fn format(&self) -> Format {
        self.format.resolve()
    }

    fn parse_error(e: &clap::Error, args: &[String]) -> anyhow::Error {
        parse_error(e, args)
    }
}

/// Runs one parsed command line in `format`.
pub fn execute(cli: Cli, format: Format) -> Result<Outcome> {
    let out = out::Out::new(format);
    match cli.cmd {
        Cmd::Find(a) => cmd_find::run(&a, &out),
        Cmd::Def(a) => cmd_def::run(&a, &out),
        Cmd::Outline(a) => cmd_outline::run(a, &out),
        Cmd::Map(a) => cmd_map::run(&a, &out),
        Cmd::Files(a) => cmd_files::run(a, &out),
        Cmd::Show(a) => cmd_show::run(a, &out),
        Cmd::Follow(a) => cmd_follow::run(&a, &out),
        Cmd::Hook(a) => cmd_hook::run(&a),
        Cmd::Itself(a) => cmd_self::run(a, format),
    }
}

/// A hint for a grep or rg flag that `acies find` lacks, printed after clap's own error; `args`
/// is the whole command line, `acies` first.
pub fn find_flag_hint(e: &clap::Error, args: &[String]) -> Option<String> {
    use clap::error::{ContextKind, ContextValue, ErrorKind};
    let sub = args.iter().skip(1).find(|a| !a.starts_with('-'));
    if e.kind() != ErrorKind::UnknownArgument || sub.map(String::as_str) != Some("find") {
        return None;
    }
    let Some(ContextValue::String(flag)) = e.get(ContextKind::InvalidArg) else {
        return None;
    };
    let flag = flag.split('=').next().unwrap_or(flag);
    let near = match flag {
        "-s" | "-S" | "--smart-case" | "--no-messages" => "`-i` ignores case",
        "--files-without-match" => "`acies find -l PAT` lists the files that match",
        "--files" => return Some("use acies files [-g GLOB] [PATH] to list files".into()),
        "--no-heading" | "--color" | "--no-line-number" | "--heading" | "--line-number" => {
            "output is always grouped by file with line numbers; drop the flag"
        }
        // A short unknown flag is more likely a pattern the shell left unescaped than a typo.
        _ if !flag.starts_with("--") => {
            return Some("a pattern that starts with '-' needs -e: acies find -e '-x' PATH".into());
        }
        _ => "that flag does not exist",
    };
    Some(format!(
        "{near}; every flag is listed by `acies find --help`"
    ))
}

/// The error for a command line clap rejected; the find flag hint becomes its `Hint`.
pub fn parse_error(e: &clap::Error, args: &[String]) -> anyhow::Error {
    let Some(hint) = find_flag_hint(e, args) else {
        return capsa_core::cli::plain_parse_error(e);
    };
    let flag = match e.get(clap::error::ContextKind::InvalidArg) {
        Some(clap::error::ContextValue::String(f)) => f.as_str(),
        _ => "",
    };
    capsa_core::hint::hinted(format!("unexpected argument '{flag}' found"), hint)
}

/// Runs acies: the shared skeleton parses the command line, then `execute` runs it.
fn main() -> ExitCode {
    capsa_core::cli::main::<Cli>(execute)
}

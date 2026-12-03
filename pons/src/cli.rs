// SPDX-License-Identifier: MPL-2.0
//! Command line: the proxy flags and the `pons self` subcommands.

use std::path::PathBuf;

use capsa_core::cli::{App, FormatArgs};
use capsa_core::format::Format;
use capsa_core::update::{UninstallArgs, UpdateArgs};
use clap::{Parser, Subcommand};

use crate::engine::{InterruptMode, McpServer};
use crate::harness::Harness;
use crate::log::LogLevel;
use crate::permission::AutoApprove;

/// Transparent ACP proxy between Zed and an ACP agent (Claude's adapter or OpenCode).
#[derive(Debug, Parser)]
#[command(
    version,
    override_usage = "pons [OPTIONS] [-- <AGENT> [ARGS]...]\n       pons self <doctor|setup|update|uninstall>",
    args_conflicts_with_subcommands = true,
    after_help = "AGENT\n  Without `-- <AGENT> [ARGS]...` pons starts the first of these it finds, on\n  PATH and then in ~/.local/bin, ~/.cargo/bin, ~/Library/pnpm(/bin),\n  ~/.local/share/pnpm(/bin), ~/.bun/bin, /opt/homebrew/bin, /usr/local/bin,\n  ~/.volta/bin, nvm and fnm node dirs (Windows: %APPDATA%\\npm,\n  %LOCALAPPDATA%\\pnpm, %USERPROFILE%\\.bun\\bin):\n    1. claude-agent-acp\n    2. npx -y @agentclientprotocol/claude-agent-acp\n    3. pnpm dlx @agentclientprotocol/claude-agent-acp (or pnpx)\n    4. bunx @agentclientprotocol/claude-agent-acp\n  With --harness opencode and no command, pons starts `opencode acp` instead.\n  An explicit command always wins; its program name picks the harness (opencode\n  starts OpenCode, anything else the Claude adapter). `pons self doctor` shows\n  what would be used."
)]
pub struct Cli {
    #[command(subcommand)]
    pub sub: Option<Sub>,

    /// Output format of the commands that render a result: agent, human or json.
    #[command(flatten)]
    pub output: FormatArgs,

    /// Which agent pons starts and reads subagents from: claude or opencode.
    /// Default: inferred from the agent command (the Claude adapter when unknown).
    #[arg(long, value_enum, value_name = "NAME")]
    pub harness: Option<Harness>,

    /// Append every message with direction and timestamp to FILE.
    #[arg(long, value_name = "FILE", env = "PONS_LOG")]
    pub log: Option<PathBuf>,

    /// Do not write a wire log (overrides --log and PONS_LOG).
    #[arg(long)]
    pub no_log: bool,

    /// Do not record the subscription limits in the census file (also PONS_NO_CENSUS=1).
    #[arg(
        long,
        env = "PONS_NO_CENSUS",
        value_parser = clap::builder::BoolishValueParser::new()
    )]
    pub no_census: bool,

    /// Directory for the default per-start log file (used when no --log is
    /// given). Default: pons's state directory, $XDG_STATE_HOME/pons (else
    /// ~/.local/state/pons) on macOS and Linux, %LOCALAPPDATA%\pons\state on
    /// Windows.
    #[arg(long, value_name = "DIR")]
    pub log_dir: Option<PathBuf>,

    /// Deprecated and ignored: whether the main agent is streaming no longer
    /// decides what a cancel does (see --cancel-defer-ms).
    #[arg(long, value_name = "MS")]
    pub quiet_ms: Option<u64>,

    /// While subagents run, a session/cancel is held this long to tell a
    /// Stop from a message the user is sending (Zed sends cancel, then
    /// prompt, ~100 ms apart). A prompt inside the window drops the cancel;
    /// otherwise it is forwarded when the window ends. 0 decides at the next
    /// 100 ms tick, so a prompt still has to be sent first.
    #[arg(long, value_name = "MS", default_value_t = 400)]
    pub cancel_defer_ms: u64,

    /// What happens to a message sent while subagents run. steer: inject it
    /// into the running turn with the adapter's `_session/steering`; queue:
    /// drop the cancel and let the adapter queue the prompt behind the turn;
    /// cancel: forward the cancel (kills the subagents). Default: steer if
    /// the adapter advertised steering at initialize, else queue. Steering
    /// that fails falls back to queue.
    #[arg(long, value_enum, value_name = "MODE")]
    pub interrupt_mode: Option<InterruptMode>,

    /// A second session/cancel within this long of a held one is a real
    /// Stop and is forwarded at once. 0 never forwards a repeated cancel.
    #[arg(long, value_name = "MS", default_value_t = 3000)]
    pub stop_window_ms: u64,

    /// A background subagent whose last sign of life was agent text (no tool
    /// call open) and that is silent this long is shown as done, provisionally:
    /// later activity reopens it. A subagent that is thinking, has a tool call
    /// open, or whose last event was a tool result is only labelled "quiet Ns"
    /// until a task-notification or its prompt response confirms it. 0 disables.
    #[arg(long, value_name = "MS", default_value_t = 20000)]
    pub subagent_idle_ms: u64,

    /// With --no-subagent-text the text of a subagent cannot be seen, so
    /// the idle rule cannot tell a final message from thinking: only this long
    /// silence (with no tool call open) shows it as done. 0 disables.
    #[arg(long, value_name = "MS", default_value_t = 600_000)]
    pub subagent_max_quiet_ms: u64,

    /// When the client closes the connection, wait this long for the agent to
    /// exit by itself (its stdin is closed) before SIGTERM, and as long again
    /// before SIGKILL, to its whole process group.
    #[arg(long, value_name = "MS", default_value_t = 2000)]
    pub shutdown_grace_ms: u64,

    /// A "finished" entry is appended to the thread only after the main agent
    /// has streamed no text for this long (or at a tool call or the end of
    /// the turn). 0 appends at once.
    #[arg(long, value_name = "MS", default_value_t = 600)]
    pub entry_gap_ms: u64,

    /// After a task-notification, wait this long before deciding which
    /// background subagent ended (the one quiet longest). 0 decides at once.
    #[arg(long, value_name = "MS", default_value_t = 0)]
    pub notify_settle_ms: u64,

    /// Always forward session/cancel.
    #[arg(long)]
    pub no_cancel_filter: bool,

    /// Forward subagent updates flat instead of folding them into the parent.
    #[arg(long)]
    pub no_fold: bool,

    /// Do not add a new "finished" tool call at the end of the thread when a
    /// background subagent finishes.
    #[arg(long)]
    pub no_finish_entry: bool,

    /// Do not list background subagents in the plan (activity bar).
    #[arg(long)]
    pub no_roster: bool,

    /// Never send a session notice when a background subagent finishes. By
    /// default one is sent only if the client advertised notice support.
    #[arg(long, conflicts_with = "notices")]
    pub no_notice: bool,

    /// Send the finish notice even if the client did not advertise notice
    /// support (Zed does so only with its beta features on).
    #[arg(long)]
    pub notices: bool,

    /// Forward the adapter's raw <task-notification> user messages (shown by
    /// Zed when it replays a session) instead of dropping them.
    #[arg(long)]
    pub keep_task_notifications: bool,

    /// Forward the `[Request interrupted by user]` user messages the adapter
    /// replays when a session is loaded or resumed, instead of dropping them.
    #[arg(long)]
    pub keep_interrupt_markers: bool,

    /// Keep pons' subagent features on even if the client advertises native
    /// subagent support (`clientCapabilities.subagents`), where pons steps
    /// aside by default.
    #[arg(long)]
    pub force_features: bool,

    /// Do not ask for subagent text: the Claude adapter is not asked for
    /// `_meta["subagent-transcript"]`, and OpenCode's child text is dropped.
    /// Without that text the cards and finished entries only show the tool
    /// call count. OpenCode child cards still need the child tool calls.
    #[arg(long)]
    pub no_subagent_text: bool,

    /// After this many consecutive message failures in the rules a session
    /// becomes pure passthrough (the failing lines are always forwarded
    /// unchanged). 0 never switches.
    #[arg(long, value_name = "N", default_value_t = 5)]
    pub max_failures: u32,

    /// A prompt that got no response although the agent's last word was text
    /// or a usage update, with no tool call, subagent or question open and
    /// nothing received for this long, is answered `end_turn` by pons (a late
    /// real response is dropped). Works around adapter turns that never end.
    /// 0 disables.
    #[arg(long, value_name = "MS", default_value_t = 120_000)]
    pub turn_stall_ms: u64,

    /// Do not mark the open tool calls of a cancelled turn as failed. By
    /// default a Stop (not a message sent while subagents run) ends them with
    /// `tool_call_update status=failed`, so none stays "running" forever.
    #[arg(long)]
    pub no_close_ghost_calls: bool,

    /// A message steered into a running turn waits up to this long for a tool
    /// call that is still streaming its input to finish it (the adapter fails
    /// the steering otherwise). Steering that fails is queued. 0 steers at once.
    #[arg(long, value_name = "MS", default_value_t = 1500)]
    pub steer_hold_ms: u64,

    /// Answer the agent's permission requests without asking the client:
    /// none (default), allow-once or allow-always (see --auto-approve-tools).
    /// Anything pons answers is never shown to you. Opt in with care.
    #[arg(long, value_enum, value_name = "MODE", default_value_t = AutoApprove::None)]
    pub auto_approve: AutoApprove,

    /// Tools --auto-approve covers: a comma separated list of prefixes of a
    /// tool's title, kind or name (`Read,Grep,Glob`). Empty: only the
    /// read-only kinds read, search, think and fetch; edit, execute, delete
    /// and move only when listed.
    #[arg(long, value_name = "LIST", default_value = "")]
    pub auto_approve_tools: String,

    /// Adds a stdio MCP server to every session/new, session/load and
    /// session/resume request the client sends, as NAME=COMMAND[,ARG...].
    /// Repeatable. A name the client already sends keeps the client's entry.
    #[arg(long, value_name = "NAME=COMMAND[,ARG...]", value_parser = parse_mcp_server)]
    pub mcp_server: Vec<McpServer>,

    /// Claude adapter: start the session on this model and add it to the
    /// picker (sets ANTHROPIC_MODEL and ANTHROPIC_CUSTOM_MODEL_OPTION).
    #[arg(long, value_name = "ID", conflicts_with = "model_option")]
    pub model: Option<String>,

    /// Claude adapter: add this model to the picker without starting on it
    /// (sets only ANTHROPIC_CUSTOM_MODEL_OPTION, so the session starts on
    /// Claude).
    #[arg(long, value_name = "ID")]
    pub model_option: Option<String>,

    /// Claude adapter: label the picker row added by --model or
    /// --model-option (sets ANTHROPIC_CUSTOM_MODEL_OPTION_NAME).
    #[arg(long, value_name = "LABEL")]
    pub model_name: Option<String>,

    /// Test hook: lines containing this text make the rules fail.
    #[arg(long, value_name = "TEXT", env = "PONS_INJECT_FAILURE", hide = true)]
    pub inject_failure: Option<String>,

    /// How much of each message the wire log keeps.
    #[arg(long, value_enum, value_name = "LEVEL", default_value_t = LogLevel::Default)]
    pub log_level: LogLevel,

    /// Rotate an explicit --log file to FILE.old once it would exceed this many
    /// bytes (0: never). Default per-start logs are not rotated.
    #[arg(long, value_name = "BYTES", default_value_t = 5 * 1024 * 1024)]
    pub log_max_bytes: u64,

    /// The real agent command; auto-detected when omitted (see below).
    #[arg(last = true, value_name = "AGENT", id = "agent_argv")]
    pub agent: Vec<String>,
}

impl App for Cli {
    // The proxy never reset SIGPIPE, so it keeps the default here.
    const RESET_SIGPIPE: bool = false;

    fn format(&self) -> Format {
        self.output.resolve()
    }
}

/// The model-selection environment pons passes to the adapter.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ModelEnv {
    /// `ANTHROPIC_MODEL`: the model the session starts on.
    pub model: Option<String>,
    /// `ANTHROPIC_CUSTOM_MODEL_OPTION`: an extra row in the model picker.
    pub option: Option<String>,
    /// `ANTHROPIC_CUSTOM_MODEL_OPTION_NAME`: the label of that row.
    pub option_name: Option<String>,
}

/// The environment names [`ModelEnv`] reads and writes.
const MODEL: &str = "ANTHROPIC_MODEL";
const OPTION: &str = "ANTHROPIC_CUSTOM_MODEL_OPTION";
const OPTION_NAME: &str = "ANTHROPIC_CUSTOM_MODEL_OPTION_NAME";

impl Cli {
    /// Returns the model variables the flags override. `--model` sets both the startup
    /// model and the picker row; `--model-option` sets only the row.
    pub fn model_env(&self) -> ModelEnv {
        ModelEnv {
            model: self.model.clone(),
            option: self.model_option.clone().or_else(|| self.model.clone()),
            option_name: self.model_name.clone(),
        }
    }
}

impl ModelEnv {
    /// Reads the values already in pons's environment.
    pub fn from_process() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
        Self {
            model: var(MODEL),
            option: var(OPTION),
            option_name: var(OPTION_NAME),
        }
    }

    /// Reads the model variables from environment pairs, such as a Zed entry's `env`.
    pub fn from_pairs(pairs: &[(String, String)]) -> Self {
        let get = |name: &str| {
            pairs
                .iter()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.clone())
        };
        Self {
            model: get(MODEL),
            option: get(OPTION),
            option_name: get(OPTION_NAME),
        }
    }

    /// Returns the set variables as an ordered `NAME=value, …` list, or `None` when none is set.
    pub fn summary(&self) -> Option<String> {
        let set: Vec<String> = [
            (MODEL, &self.model),
            (OPTION, &self.option),
            (OPTION_NAME, &self.option_name),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.as_ref().map(|value| format!("{name}={value}")))
        .collect();
        (!set.is_empty()).then(|| set.join(", "))
    }

    /// Returns the entries to set on the agent; empty leaves its model environment alone.
    pub fn entries(&self) -> Vec<(String, String)> {
        [
            (MODEL, &self.model),
            (OPTION, &self.option),
            (OPTION_NAME, &self.option_name),
        ]
        .into_iter()
        .filter_map(|(name, value)| value.clone().map(|value| (name.to_owned(), value)))
        .collect()
    }
}

#[derive(Debug, Subcommand)]
pub enum Sub {
    /// Installation and health of pons itself: `self doctor`, `self setup`, `self update`,
    /// `self uninstall`.
    #[command(name = "self")]
    SelfCmd {
        #[command(subcommand)]
        action: SelfAction,
    },
}

#[derive(Debug, Subcommand)]
pub enum SelfAction {
    /// Print a report: version, launcher that would be used, Zed settings and
    /// adapter, and a summary of the wire log. Exits 1 when a check fails.
    Doctor {
        /// Wire log to summarize (default: PONS_LOG, else the newest log in
        /// the log directory, else pons.log in the temp directory if present).
        #[arg(long, value_name = "FILE", env = "PONS_LOG")]
        log: Option<PathBuf>,

        /// Directory whose newest pons-*.jsonl is summarized when --log is not
        /// given (default: pons's state directory).
        #[arg(long, value_name = "DIR")]
        log_dir: Option<PathBuf>,

        /// Show every log note instead of the newest five.
        #[arg(long)]
        all: bool,

        /// Report on this agent command instead of auto-detecting; takes
        /// everything after it.
        #[arg(long, value_name = "CMD", num_args = 1.., allow_hyphen_values = true)]
        agent_cmd: Vec<String>,
    },

    /// Make sure the Claude ACP adapter is installed: report it and its version
    /// when it is found, otherwise install `@agentclientprotocol/claude-agent-acp`
    /// globally.
    Setup {
        /// Package manager to install with. Default: the first of pnpm, bun and
        /// npm found on PATH.
        #[arg(long, value_enum, value_name = "NAME")]
        package_manager: Option<crate::setup::ManagerArg>,

        /// Print the command that would install the adapter and install nothing.
        #[arg(long)]
        dry_run: bool,
    },

    /// Replace this binary with the latest GitHub release.
    Update(UpdateArgs),

    /// Remove this binary. The wire logs and the Zed `agent_servers` entry stay.
    Uninstall(UninstallArgs),
}

/// Parses `NAME=COMMAND[,ARG...]`; the name ends at the first `=`.
fn parse_mcp_server(value: &str) -> Result<McpServer, String> {
    let (name, spec) = value
        .split_once('=')
        .ok_or_else(|| "expected NAME=COMMAND[,ARG...]".to_owned())?;
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(format!(
            "MCP server name `{name}` must be made of letters, digits, `_` and `-`"
        ));
    }
    let mut parts = spec.split(',').map(str::to_owned);
    let command = parts.next().unwrap_or_default();
    if command.is_empty() {
        return Err("the MCP server command must not be empty".to_owned());
    }
    Ok(McpServer {
        name: name.to_owned(),
        command,
        args: parts.collect(),
    })
}

#[cfg(test)]
mod tests {
    use clap::error::ErrorKind;

    use super::*;

    fn parse(values: &[&str]) -> Result<Vec<McpServer>, clap::Error> {
        let mut argv = vec!["pons"];
        for &value in values {
            argv.push("--mcp-server");
            argv.push(value);
        }
        Cli::try_parse_from(argv).map(|cli| cli.mcp_server)
    }

    fn server(name: &str, command: &str, args: &[&str]) -> McpServer {
        McpServer {
            name: name.to_owned(),
            command: command.to_owned(),
            args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        }
    }

    enum Expected {
        Servers(Vec<McpServer>),
        BadValue,
    }

    #[test]
    fn mcp_server_flags_parse_servers_and_reject_bad_values() {
        let cases = [
            (
                vec!["shield=/Users/me/.cargo/bin/shield,mcp,--verbose"],
                Expected::Servers(vec![server(
                    "shield",
                    "/Users/me/.cargo/bin/shield",
                    &["mcp", "--verbose"],
                )]),
            ),
            (
                vec!["shield=shield"],
                Expected::Servers(vec![server("shield", "shield", &[])]),
            ),
            (
                vec!["shield=/bin/shield,--opt=1"],
                Expected::Servers(vec![server("shield", "/bin/shield", &["--opt=1"])]),
            ),
            (
                vec!["a=one", "b=two,x"],
                Expected::Servers(vec![server("a", "one", &[]), server("b", "two", &["x"])]),
            ),
            (vec![], Expected::Servers(Vec::new())),
            (vec!["shield"], Expected::BadValue),
            (vec!["=/bin/shield"], Expected::BadValue),
            (vec!["shield="], Expected::BadValue),
            (vec!["shield=,mcp"], Expected::BadValue),
            (vec!["ve lum=/bin/shield"], Expected::BadValue),
            (vec!["shield.x=/bin/shield"], Expected::BadValue),
            (vec!["shield/x=cmd"], Expected::BadValue),
        ];
        for (values, want) in cases {
            match want {
                Expected::Servers(want) => assert_eq!(parse(&values).unwrap(), want, "{values:?}"),
                Expected::BadValue => assert_eq!(
                    parse(&values).unwrap_err().kind(),
                    ErrorKind::ValueValidation,
                    "{values:?}"
                ),
            }
        }
    }

    #[test]
    fn format_flags_work_at_the_root_and_on_self() {
        let root = Cli::try_parse_from(["pons", "--json"]).unwrap();
        assert_eq!(root.format(), Format::Json);
        let sub = Cli::try_parse_from(["pons", "self", "doctor", "--human"]).unwrap();
        assert_eq!(sub.format(), Format::Human);
    }

    #[test]
    fn model_flags_map_to_the_adapter_environment() {
        let cli = Cli::try_parse_from(["pons", "--model", "deepseek-flash"]).unwrap();
        assert_eq!(
            cli.model_env().entries(),
            vec![
                ("ANTHROPIC_MODEL".to_owned(), "deepseek-flash".to_owned()),
                (
                    "ANTHROPIC_CUSTOM_MODEL_OPTION".to_owned(),
                    "deepseek-flash".to_owned()
                ),
            ]
        );

        let cli = Cli::try_parse_from(["pons", "--model-option", "deepseek-v4-pro"]).unwrap();
        assert_eq!(
            cli.model_env().entries(),
            vec![(
                "ANTHROPIC_CUSTOM_MODEL_OPTION".to_owned(),
                "deepseek-v4-pro".to_owned()
            )]
        );

        let cli = Cli::try_parse_from([
            "pons",
            "--model",
            "deepseek-flash",
            "--model-name",
            "DeepSeek Flash",
        ])
        .unwrap();
        assert_eq!(
            cli.model_env().entries(),
            vec![
                ("ANTHROPIC_MODEL".to_owned(), "deepseek-flash".to_owned()),
                (
                    "ANTHROPIC_CUSTOM_MODEL_OPTION".to_owned(),
                    "deepseek-flash".to_owned()
                ),
                (
                    "ANTHROPIC_CUSTOM_MODEL_OPTION_NAME".to_owned(),
                    "DeepSeek Flash".to_owned()
                ),
            ]
        );

        let cli = Cli::try_parse_from(["pons"]).unwrap();
        assert_eq!(cli.model_env().entries(), Vec::new());
    }

    #[test]
    fn model_and_model_option_conflict() {
        let err = Cli::try_parse_from(["pons", "--model", "a", "--model-option", "b"]).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::ArgumentConflict);
    }
}

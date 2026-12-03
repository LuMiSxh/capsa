# pons agent instructions

## Purpose

pons is a stdio proxy between Zed (the ACP client) and an ACP agent: the Claude ACP adapter (`@agentclientprotocol/claude-agent-acp`) or OpenCode's ACP server (`opencode acp`). Zed starts it as a custom agent server. It forwards every message unchanged except for the rules in `README.md`: the cancel filter and steering, subagent folding (Claude child updates and OpenCode child sessions), roster and notices, the task-notification filter, the harness's child-update capability and the `--mcp-server` entries.

## Layout

Paths are relative to `pons/`. pons does not use another workspace crate today.

- `src/main.rs`: entry point. `capsa_core::cli::main::<Cli>` parses the command line; the proxy or a `pons self` action runs. The tokio runtime is built only for the proxy. `TOOL` names this binary for `capsa_core::update`.
- `src/cli.rs`: the flags, the `App` impl for `capsa_core::cli` and the `self` group `doctor`, `setup`, `update` and `uninstall` (clap).
- `src/harness.rs`: the `Harness` enum (Claude or OpenCode), its `--harness` value names and inference from an explicit agent command.
- `src/proxy/`: `mod.rs` starts the agent and runs the proxy; `wiring.rs` holds the byte gates, the output queues and the reader and writer tasks; `session.rs` pumps one session's events through the engine and finishes it; `signals.rs` forwards signals to the agent's group and escalates to SIGKILL; `teardown.rs` tears the agent down (`teardown`); process groups and signal waiting come from `capsa_core::process`; `io.rs` writes and reads the stdio lines; `tests.rs` the unit tests.
- `src/engine/`: `route.rs` decides what happens to each message in both directions (`Engine::route_client`, `Engine::agent_request`) and calls the other rules; `mod.rs` holds `Config` and the engine state. Topic files hold the `impl Engine` parts: `initialize.rs`, `mcp.rs` (`--mcp-server` entries), `cancel.rs` (cancel filter), `steer.rs` (message send and steering), `response.rs` (prompt responses, turn ends), `updates.rs` (session updates, folding), `opencode.rs` (OpenCode `opencode/session/child_update`, projected child updates and child status), `hold.rs` (held entries, agent exit), `clock.rs` (ticks, turn watchdog); `view.rs` holds the borrowed response view the rules inspect; `wire.rs` holds the message-shape helpers. `tests/` holds the unit tests grouped by topic and the ignored timing harness `bench.rs`; `tests/mod.rs` has the shared fixtures.
- `src/fold/`: subagent folding: `mod.rs` the `Folds` state and text clipping, `entry.rs` one tool-call entry, `label.rs` the roster name from the Agent input, `background.rs` background cards and finish detection, `child.rs` child updates, `retire.rs` retired cards and the roster, `render.rs` the card text, roster line and result; `tests.rs` the unit tests.
- `src/census.rs`: reads the subscription limits in rate-limit events; the engine emits `Action::Census` for each changed value and the proxy's writer appends it with `capsa_core::census_snapshot::append_to`.
- `src/notification.rs`: filter for task-notification and interrupt-marker messages.
- `src/roster.rs`: the subagent roster and plan messages.
- `src/permission.rs`: the opt-in `--auto-approve` policy for `session/request_permission`.
- `src/state.rs`: per-session state: pending cancels, open tools.
- `src/failsafe.rs`: `catch_unwind` around the rules, failure counting, and the switch to passthrough.
- `src/launcher/mod.rs` (tests in `tests.rs`): picks the agent command and builds the spawn plan (program, args, `PATH`, the harness and the model `env`); `--harness opencode` starts `opencode acp`. The program lookup (`PATH`, then the user tool directories) is `capsa_core::which`.
- `src/log/`: `mod.rs` the wire log for each start: one JSON line per message through `capsa_core::log`, its levels and its unit tests; `files.rs` the log directory, the per-start file and pruning; `render.rs` the text of each line (session updates are summarized).
- `src/doctor/`: `mod.rs` the report and the wire-log summary (`summarize_log`); `view.rs` the report in the shared doctor model (`capsa_core::render::Doctor`), whose JSON is what `--json` prints; `adapter.rs` the Claude adapter check and the OpenCode fallback warning; `zed.rs` the Zed entry, including its model `env`; `process.rs` the running pons processes; `render.rs` human durations and sizes; `tests.rs` the unit tests.
- `src/setup.rs`: `pons self setup`: reports the adapter or installs it through `capsa_core::pkg`.
- `tests/proxy/`: end-to-end tests. `main.rs` is the entry point, `harness.rs` holds `Harness`, which runs pons in front of `examples/mock_agent.rs`, a fake agent; the other files hold the tests by topic.

## Commands

- `cargo test -p pons`: unit tests and the end-to-end tests in `tests/proxy/`.
- `cargo test --profile release-unwind -p pons -- --ignored --nocapture engine_line_cost`: the engine timing harness, ns per line for client and agent lines.
- `cargo build --profile release-unwind -p pons`: the release build. Use this profile, not `release`: `src/failsafe.rs` catches panics in message rules with `catch_unwind`, and `release` sets `panic = "abort"`, which would turn a caught panic into a crash.
- `pons self doctor [--json|--human|--agent] [--log FILE] [--log-dir DIR] [--all] [--agent-cmd CMD...]`: shows the launcher that would run, the Zed entry, running pons processes and a summary of the wire log. It never starts the adapter. Exits 1 when a check fails.
- `pons self update [--check|--force]`: replaces the binary with the newest `pons-v*` release (`capsa_core::update`; uses `GITHUB_TOKEN` or `gh auth token` when available). `--check` exits 0 when a newer release exists, 1 when current.
- `pons self uninstall [--dry-run]`: removes the binary only. Wire logs and the Zed entry stay.
- `pons self setup [--package-manager pnpm|bun|npm] [--dry-run] [--json|--human|--agent]`: reports the adapter and its version when found; otherwise installs `@agentclientprotocol/claude-agent-acp` globally. `--dry-run` installs nothing.

## Rules

Shared rules: see root AGENTS.md.

- Every message is forwarded unchanged except for the documented rules. Lines pons cannot parse are forwarded raw.
- Permission requests are forwarded untouched unless the user opts in with `--auto-approve`; then pons answers requests for the matching tools only. `src/permission.rs` never auto-answers `exitplanmode` or `askuserquestion`. Elicitations are never touched.
- Folded text is plain ASCII. The test `everything_pons_emits_is_ascii` in `src/engine/tests/capability.rs` checks this.
- `clientCapabilities` is security-sensitive (root rule). The `initialize` arm of `Engine::route_client` forwards `clientCapabilities.fs` and `terminal` unchanged. Its only edit is one `_meta` boolean: `subagent-transcript` for the Claude adapter (`inject_transcript`) or `opencode/child-session-updates` for OpenCode (`inject_opencode_children`). Changing that needs tests and a review.
- `--mcp-server` is the one other user-configured edit to client requests: `session/new`, `session/load` and `session/resume` get `{name, command, args, env: []}` appended to `params.mcpServers` (the array is created when missing). A name the client already sends keeps the client's entry. Each addition or skip is a wire-log note. Nothing else in those requests changes, and it applies when pons steps aside.
- Claude model selection is environment only: `--model`, `--model-option` and `--model-name` (`src/cli.rs`, `ModelEnv`) set `ANTHROPIC_MODEL`, `ANTHROPIC_CUSTOM_MODEL_OPTION` and `ANTHROPIC_CUSTOM_MODEL_OPTION_NAME` on the agent; without a flag `Spawn.env` stays empty. OpenCode selects its model and agent through ACP config options, so these flags do not choose one. Never parse ACP messages or rewrite an adapter's model list for this.
- CLI flags, env vars and the Zed `agent_servers` entry are user configuration. `--harness` selects the agent (`opencode` starts `opencode acp`); without it pons prefers Claude and falls back to OpenCode. An explicit command's program name selects it too, and the flag wins. `PONS_LOG` overrides the wire-log path. Renaming one or changing a default breaks users; say so in the README Options and the CHANGELOG.
- `pons self doctor` reads log notes by their text (`summarize_log` in `src/doctor/mod.rs` matches `fail-safe`), so changing that wording means changing the parser too.

## Gotchas

- Shutdown order is in `teardown` in `src/proxy/teardown.rs`: close the agent's stdin and wait `--shutdown-grace-ms`, then SIGTERM the process group, then SIGKILL, then sweep the group. Each step logs an `exiting:` line; keep the order and the lines when changing it.
- With the Claude harness, `clientCapabilities.subagents` makes pons step aside because the adapter speaks the ACP subagents RFD. With OpenCode, `subagents` alone must not step aside: OpenCode speaks its own child-session extension, so pons keeps folding; only `clientCapabilities._meta["opencode/child-session-updates"]` means the client renders OpenCode's children itself. Use `--force-features` to exercise the folding paths.
- OpenCode child sessions are cards pons creates (`pons-subagent-<child session id>`), because OpenCode reports the launch tool call completed at once. A prompt response must not finish them (children outlive prompts), and a real Stop does not stop them either: OpenCode's `session/cancel` is a no-op for internally started children. An `opencode/session/child_update` status finishes the card. Nested children fold into the top-level child's card and get no card of their own; the card stays open until the owner and every nested child report a terminal status.
- Zed may not inherit the shell `PATH`, so the launcher also searches user tool directories. Check the choice with `pons self doctor`, not by guessing.
- The wire log is JSON lines: `ts`, `level`, `event` (`wire` or `note`), `ms`, `dir` and `text`. Info lines wait in an 8 KiB buffer; warn and error lines, drop and exit flush it. Tests read the log only after pons exits. Rotation to `<file>.old` is done by `capsa_core::log`.
- Log directory when no `--log` is given: pons's state directory (`$XDG_STATE_HOME/pons` or `~/.local/state/pons` on macOS and Linux, `%LOCALAPPDATA%\pons\state` on Windows). Each start writes `pons-<time>-<pid>.jsonl` and keeps the newest ten; old `.log` files are pruned too.
- pons never resets SIGPIPE: stdout is the ACP wire (`RESET_SIGPIPE = false` in `src/cli.rs`).

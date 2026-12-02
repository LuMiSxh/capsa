# Agent Instructions

## Project

capsa is a Rust monorepo of command-line tools for coding agents. Each tool
has its own binary, version, CHANGELOG and AGENTS.md; read the tool's
AGENTS.md before working in its directory.

| Directory   | Tool         | Purpose                                                                                                                                                                                                                                                                                                                                  |
| ----------- | ------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `acus/`     | `acus`       | Code search, outline, patch, build output (`run`) and the PreToolUse guard                                                                                                                                                                                                                                                               |
| `pons/`     | `pons`       | ACP proxy between Zed and the Claude ACP adapter                                                                                                                                                                                                                                                                                         |
| `census/`   | `census`     | Usage analytics, limits and context awareness for the main agent                                                                                                                                                                                                                                                                         |
| `vicarius/` | `vicarius`   | Local proxy that routes `-ds` subagents to DeepSeek while credit lasts                                                                                                                                                                                                                                                                   |
| `core/`     | `capsa-core` | Shared library. Modules: `render`, `cli` (feature `clap`), `config` (feature `config`), `process` (feature `process`), `update` (feature `update`), `log`, `skill`, `opencode`, `claude_settings` (with `permissions`), `hooks`, `doctor`, `bulletin`, `census_snapshot`, `exit`, `format`, `hint`, `paths`, `pkg`, `which`, `fs`, `lock`, `version` |

## Rules

- **Dependencies point to `core` only.** A tool never depends on another
  tool's crates. `core` depends on no workspace crate.
- **Shared code moves to `core` when a second tool needs it**, not earlier.
  `core` has no heavy default dependencies; tokio and similar sit behind
  features. In acus, async code stays in `acus-script` and off the
  `acus hook` path, which stays synchronous and fast to start.
- **CLI shape, every tool:** commands are `<tool> <action>`; actions about the
  tool itself are `<tool> self <action>`. `self` holds installation and
  health: `update` and `uninstall` always; `doctor` and `setup` where a tool
  installs something (acus and census: the skill and hooks; pons: the Claude
  ACP adapter); `skill` where a tool ships an agent skill (acus, census);
  `config` for a tool's own configuration (census, vicarius). A rename is hard, with no
  aliases.
- **Output contract, every tool:** a result is a value that implements
  `capsa_core::render::Render`, and `render::emit` prints it: the agent format
  by default, `--human` for structure and colour, `--json` for scripts (stable
  bytes). Colour comes only from core and is off under `NO_COLOR`; `--human`
  colours only on a TTY. `CAPSA_HUMAN=1` makes `--human` the default but is
  ignored under `CLAUDECODE=1` or Codex. Protocol output (the guard hook
  decision, `census hook`, `census statusline`) stays outside `render`.
  Streaming commands (acus `find`, `show`, ...) keep their own agent text,
  pinned by snapshots. Exit codes: 0 result, 1 nothing found, 2 error with an
  `error:` line and, when there is a fix, a `hint:` line. Every truncation
  names the command that shows the rest.
- **Logs:** each tool keeps its own directory and file (acus `guard.jsonl` and
  `script.jsonl`, census `hook.jsonl` and `prices.jsonl`, pons
  `pons-<time>-<pid>.jsonl` per start, vicarius `proxy.jsonl`). `capsa_core::log`
  writes one JSON object per line: the envelope `ts` (unix seconds), `level`
  (`info`, `warn`, `error`) and `event`, then the tool's fields. A file rotates
  to `<file name>.old` past its size limit. The `guard.jsonl` field names are a
  contract: `census usage --guard` reads them, so rename one only together
  with census.
- **Performance first, with numbers.** A change made for speed or size states
  the benchmark and the before/after result in the tool's CHANGELOG entry.
  `acus guard` runs on every agent tool call: keep its startup path free of
  new work.
- **Security-sensitive code:** pons's handling of
  `clientCapabilities`. Do not loosen a default without the user's explicit
  approval; every change there needs tests and a review before it is
  committed.
- **Versions:** each tool versions itself (`version` in its own Cargo.toml)
  and records user-visible changes under `## [Unreleased]` in its own
  CHANGELOG. Never bump or release a tool you did not change. Tags are
  `<tool>-vX.Y.Z`.
- **Commits:** prefix the subject with the area: `acus:`, `census:`, `pons:`,
  `core:`, `ci:`, `docs:`. One area per commit where possible.

## Rust

- **File size (soft):** at most 500 lines of code per file, or 750 with its
  unit tests included. A file over the limit is split when you add to it.
  Longer tests move to a `tests.rs` beside the module
  (`#[cfg(test)] mod tests;`) or to `tests/`.
- **Function size (soft):** at most 100 lines. Split a longer function along
  its steps, not into helpers called once with six parameters. A large
  `match` that reads as one table may stay whole.
- **Modules:** multi-file modules use `foo/mod.rs`, enforced by
  `clippy::self_named_module_files`. No `utils` or `helpers` modules; name
  modules after what they do.
- **Clippy:** `all` plus a chosen set of `pedantic` and `restriction` lints
  in `[workspace.lints.clippy]`. Silence a lint only with
  `#[expect(clippy::…, reason = "…")]`, never with a bare `allow`.
- **Errors:** library crates (`capsa-core`, `acus-*` except `acus-cli`) define `thiserror` enums that callers can match on.
  Binaries collect errors with `anyhow` and `.context(...)`. The binary-facing
  part of `capsa-core` (`cli`, `exit`, `hint::find_hint`, `update::run`) takes
  and returns `anyhow::Error` on purpose, because it runs each tool's `main`.
  A fix for the
  user comes from `capsa_core::Hint`, never as text glued into a message.
  `capsa_core::exit` renders `error:`, the context chain and `hint:` in every
  output format.
- **Panics:** `unwrap` and `expect` are refused by clippy outside tests
  (`clippy.toml` allows them in tests). Where an invariant really holds,
  use `#[expect(clippy::unwrap_used, reason = "<the invariant>")]`.
  Release builds use `panic = "abort"`; a tool gets
  `release-unwind` only if it catches panics on purpose to keep running
  (today only pons).
- **unsafe:** only for FFI such as `libc` signals, each block with a
  `// SAFETY:` comment, kept in one module per crate.
- **Dependencies:** prefer `std`. A new dependency names its reason
  (size, build time, maintenance) in the commit message, uses
  `default-features = false` where possible, and goes into
  `[workspace.dependencies]`.
- **Hot paths:** borrow instead of clone, `&str`/`Cow` over `String`, no
  async in code that does not wait on I/O. Measure before and after.
- **Output:** libraries never print, except `capsa_core`, whose `render`,
  `exit` and `update::run` write the tool's output. Everything else returns
  values or errors.

## Comments

Code should read without comments. A comment carries what the code cannot
say: intent, a reason, an invariant, an outside constraint.

- **Header:** every `.rs` file starts with
  `// SPDX-License-Identifier: MPL-2.0`. Module and crate files follow it with
  a `//!` line or two saying what the module owns, not how
  (`//! Resolves executables on PATH and in user bin directories.`).
  Test-only files carry just the SPDX line.
- **Doc comments (`///`):** on items used outside their module when the name
  does not state the whole behavior. First sentence in the present tense,
  verb first, ending with a period ("Returns…", "Owns…", "Keeps…"). Then,
  only if they exist: errors, edge cases, ordering or platform notes. Never
  restate the name ("Creates a new `Policy`.").
- **Inline (`//`):** only for a non-obvious why, a workaround (name the
  upstream cause), or a security, concurrency or ordering invariant. Whole
  sentences with a capital and a period, code in backticks, on the line(s)
  above the code. A trailing comment only for a short note in a table-like
  `match` or constant list.
- **Markers:** `// SAFETY:` before every `unsafe` block. `// ponytail:` for a
  deliberate shortcut, saying how to upgrade it. No `TODO`, `FIXME` or `XXX`;
  open work goes in the tool's backlog.
- **Lint expectations:** the `reason = "…"` in `#[expect]` is the comment; do
  not add another above it.
- **Tests:** the test name states the behavior
  (`refuses_cwd_inside_ssh_dir`). Comment only a setup whose purpose is not
  obvious.
- **Never:** commented-out code, section banners (`// ---`, `// ==== X ====`,
  `// MARK:`), history ("previously", "now", "fixed"), notes addressed to a
  reviewer or agent, or a comment that repeats the next line.
- Lines wrap at 100 columns. Shell scripts and TOML follow the same rules
  with `#`.

## Skills

A tool that teaches agents to use it ships a skill: `<tool>/skill/SKILL.md`, embedded with
`include_str!` and installed by `<tool> self setup` into a directory named after the tool. acus
also ships `CORE.md`, which a SessionStart hook loads into every session. Sources: Anthropic's
[skill best practices](https://platform.claude.com/docs/en/agents-and-tools/agent-skills/best-practices)
and the [Agent Skills spec](https://agentskills.io/specification).

- **Frontmatter:** `name` (the tool name, `a-z0-9-`) and `description`, nothing else. The
  description is the only text loaded before a skill triggers: third person, what it does, then
  when to use it, trigger words first, at most 1024 characters. All "when to use" text lives
  there, not in the body.
- **Budget:** every line costs tokens in every session that triggers it. SKILL.md stays under 500
  lines and about 5k tokens; `CORE.md` stays under 400 words (a test enforces it). Cut what an agent
  already knows; keep what changes what it does.
- **Shape of a CLI skill:** a task → command table, then one worked example for each command that
  is easy to get wrong, then "Common mistakes" with the reason for each. One default per task,
  with an escape hatch, not a menu. Long flag lists move to `skill/reference/<topic>.md`, one level
  deep and linked from SKILL.md; a reference over 100 lines starts with a contents list.
- **Voice:** imperative, with the reason in the same sentence instead of capitalised MUST or NEVER.
  No history, versions or dates ("now", "new in 0.20"); the CHANGELOG holds those.
- **One source of truth:** `CORE.md` is a subset of SKILL.md, and AGENTS.md files point to the skill
  instead of copying its tables. A skill changes in the same commit as the behaviour it describes.
- **No drift:** every command and flag a skill names exists in the CLI; the tool's skill test checks
  them against its clap definition.
- **Evals:** `skill/evals/` holds trigger queries (about ten that should trigger the skill and ten
  near-misses that should not) and at least three task prompts with their expected commands. Run
  them before and after a rewrite and note the result in the CHANGELOG entry.

### Evals

`scripts/skill-evals.py` runs `skill/evals/{triggers,tasks}.json` for each tool that ships a
skill against Claude
Code headless (`claude -p`, Haiku, low effort) in a fresh Rust fixture with one commit, one branch
and one modified file. `--dry-run` prints the commands, `--repeat N` repeats each case, and
`--parallel` stays at 3 or less to spare rate limits. Results and a summary table go to `--out`;
`--direct` uses the Anthropic OAuth login instead of an `ANTHROPIC_BASE_URL` proxy.
`--mode no-hooks` loads only project settings and links the repository skill into the fixture,
which tests the description alone; `--mode all` runs both. Claude Code's `--bare` cannot run these
evals: it skips user skills and never reads OAuth.

## Commands

- Run builds and tests through `acus run 'COMMAND'`.
- The workspace recipes are in `justfile`: `just test` runs cargo nextest and falls back to
  `cargo test` when it is not installed; `just lint`, `just format`, `just format-check`,
  `just conflicts` and `just check` for the full CI run.
- Full check, as in CI: `just check` (`cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`,
  `python3 scripts/check-conflicts.py`, `cargo nextest run --workspace --all-features --locked`,
  or `cargo test` without nextest).
- One tool: add `-p <crate>` (`-p pons`, `-p acus-cli` and the
  other `acus-*` crates).
- Release builds: `cargo build --release -p acus-cli`;
  pons only with `--profile release-unwind`.

## Conventions

- Rust edition 2024 on the newest stable: `rust-toolchain.toml` tracks the
  `stable` channel. `rust-version` in the root `Cargo.toml` is the oldest
  supported release; raise it when code needs a newer feature. New language
  and library features are welcome.
- Versions of shared dependencies live once in `[workspace.dependencies]`;
  crates add features locally. Lints come from `[workspace.lints]`.
- macOS is the primary platform; Linux and Windows are checked in CI.

## Gotchas

- One `target/` for the whole workspace. Profiles live only in the root
  `Cargo.toml`; a `[profile]` in a member is ignored.
- `release` uses `panic = "abort"`; pons needs `release-unwind` because its
  fail-safe catches panics.
- `serde_json` is built with `preserve_order` for the whole workspace, so
  JSON keeps insertion order everywhere.
- The former repositories LuMiSxh/Acus and LuMiSxh/pons are deleted. Their full history is kept
  locally (untracked) as `acus/.replay/acus-history.bundle` and `pons-history.bundle`; old acus
  tags for replay comparisons come from there (`git clone acus-history.bundle`).

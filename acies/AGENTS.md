# acies agent instructions

## Purpose

acies is the read-only successor to the useful half of acus: fast, token-efficient code search and
navigation for coding agents. It has no editing, running, interception, guard, index or cache. The
commands are `find`, `def`, `show`, `outline`, `files`, `map`, `follow`, `hook` and
`self update|setup|doctor|skill|uninstall`.

## Layout

Paths are relative to `acies/`. acies depends on its own crates and on `capsa-core`.

- `crates/acies-walk/`: gitignore-aware walk, globs, display paths, missing roots.
- `crates/acies-syntax/`: the 19-language tree-sitter table, outlines, symbols, addresses,
  `locate`, call extraction. Grammars sit behind `lang-*` features.
- `crates/acies-search/`: grep-searcher search, context rows, binary and UTF-8 handling.
- `crates/acies-graph/`: callers, callees and the call graph behind `follow`.
- `crates/acies-cli/`: the binary, clap commands, reports, text/JSON, `self`, skill and hook
  embeds, and the usage log. `src/out/` owns the `--head` budget and clipping.
- `skill/SKILL.md`: the installed skill. `skill/CORE.md` is the compact injection text and a line
  subset of `SKILL.md`. `cmd_skill::injection()` picks one for every harness.
- `skill/evals/`: trigger and task evals, run by `scripts/skill-evals.py`.

## Commands

- `cargo test -p acies-cli -p acies-walk -p acies-syntax -p acies-search -p acies-graph`
- `cargo clippy -p acies-cli -p acies-walk -p acies-syntax -p acies-search -p acies-graph --all-targets --all-features`
- `cargo run -q -p acies-cli -- find 'pattern' src`
- `cargo run -q -p acies-cli -- self doctor`

## Rules

Shared rules: see root `AGENTS.md`.

- `find`'s JSON groups hits under `files`; `show`'s is `{schema, entries}`; `def`, `outline`,
  `files`, `map` and `follow` each print one document with `"schema": 1`. Bump the constant in
  `main.rs` only when a field changes meaning or disappears.
- Agent text is the contract: keep it stable, path-ordered and snapshot-tested. Every truncation
  names the command that shows the rest.
- `show` has one line budget (`--max-lines` per address, `--head` in total) and one optional line
  clip (`--cut`). Do not add a second implicit character budget.
- `acies hook` is protocol output, outside `render`. It reads at most 1 MiB, always exits 0, writes
  no stderr, and never touches config, state, the network or the working tree. `SubagentStart` must
  be the `hookSpecificOutput` JSON object on Claude and Codex; plain text is not accepted there.
  With `--agy` (or an Antigravity camelCase `SessionStart` payload), it prints strict protojson
  `injectSteps` (and `{}` otherwise).
- `self setup` never edits census. It installs the skill and hooks only: Claude Code runs
  `acies hook` from PATH, Codex gets the absolute path and `commandWindows`, and Antigravity (`agy`)
  gets `~/.gemini/config/skills/acies` and a `SessionStart` entry running `<exe> hook --agy` in
  `~/.gemini/config/hooks.json`.
- The usage log is one object per search command with the `capsa_core::log` envelope. Never log
  source text or a query that can contain a secret. The hook and `self` commands never log.
- Keep `CORE.md` a line subset of `SKILL.md`; a test enforces it. If `SKILL.md` grows past the
  injection budget, flip `INJECT_SKILL` and let the hook print `CORE.md`.
- No test may depend on the process environment for skill paths; use `Target::dirs_with` with an
  explicit environment.

## Gotchas

- `Lang::name` is an exhaustive match; adding a variant without a name fails to compile. The
  `Lang::ALL` table still owns extensions and file detection.
- `find` reads `\|` as alternation outside `-F`, so an agent's grep habit works. Keep the note on
  stderr.
- `show` treats a path that exists as a whole file even when its name looks like an address.
- A long whole file prints its outline and first 60 lines; `--max-lines` or `--full` overrides it.
- Codex hooks are untrusted until `/hooks`; doctor reports that as a warning, never as an error.
- opencode's plugin directory is `plugins/` (plural) under the effective config dir, and discovery
  is automatic. Do not edit `opencode.jsonc`.
- The opencode plugin reads `skills/acies/INJECT.md`, which `self setup` writes. It is not part of
  the skill manifest; `self uninstall` removes it with the plugin.

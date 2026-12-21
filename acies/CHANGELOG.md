# Changelog

## [0.2.2] - 2026-12-21

### Changed

- `acies find` accepts `-n` / `--line-number` as a no-op (line numbers are always printed),
  avoiding errors from `rg -n` habits.
- `CORE.md` and `SKILL.md` document multi-target `acies show` batching, list `cat`/`sed`/`head` as
  fallbacks alongside `rg`/`grep`, and clarify that unknown-receiver method calls (`x.launch()`)
  in `acies follow` are name-matched across types as `?`.

## [0.2.1] - 2026-12-21

### Fixed

- `acies self doctor` only reports the `opencode` group when opencode is present (or leftover
  plugin/injection files exist), avoiding spurious warnings on machines without opencode.
- `acies def` skips leading attribute/decorator lines (such as Swift `@concurrent`) to print the
  symbol's declaration line.

## [0.2.0] - 2026-12-21

### Added

- `acies def NAME [PATH...]`: fast tree-sitter symbol definition lookup accepting bare names and
  qualified suffixes (`Type::method`, `Type.method`), with `-k`, `-t`, `-g`, `-u`, `--hidden`,
  `--head`, `--cut` and `--json`.
- Bare-name `acies follow NAME`: resolves a unique callable symbol directly without requiring
  `path#Symbol`, and lists exact `acies follow path#Qual` commands when ambiguous.
- Svelte `<script>` call extraction in `acies-syntax` and cross-file JS/TS/Svelte call tracing in
  `acies follow`.
- Native Antigravity (`agy`) support: `Target::Agy` (`~/.gemini/config/skills/acies`),
  `acies hook --agy` (plus automatic camelCase payload detection emitting strict protojson
  `injectSteps`), and `~/.gemini/config/hooks.json` management in `self setup`, `self doctor` and
  `self uninstall`.

### Changed

- `acies follow` separates free functions from `impl`/`trait` methods (and Go `func` vs `method`)
  when matching calls and counting definitions, resolves `mod.rs`/`lib.rs`/`index.*`/`__init__.py`
  parent module names for qualified path calls, skips local bare-call shadows and mismatched
  qualified module calls, sorts sure edges before `?` guesses, and collapses depth-2+ `?` guesses
  unless `--all` is passed.

## [0.1.0] - 2026-12-02

### Added

- `acies` is the read-only successor to the useful half of `acus`: `find`, `show`, `outline`,
  `files`, `map` and `follow`, plus `hook` and `self update|setup|doctor|skill|uninstall`.
- One JSON schema (`"schema": 1`) for every command. `show --json` keeps
  `{address, start, end, text}` so Code Mode scripts can read it.
- One injected session text for Claude Code, Codex and opencode. Claude and Codex get
  `SessionStart` and `SubagentStart` hooks; opencode gets a plugin that seeds every session once.
  Codex hooks carry `commandWindows`.
- `self setup` never touches acus or census. `self doctor` reports leftover acus hooks as a warning.
- `find`, `show`, `outline`, `files`, `map` and `follow` write a small usage log for census.

### Changed

- `capsa-core` honours `CLAUDE_CONFIG_DIR`, `OPENCODE_CONFIG_DIR` and `XDG_CONFIG_HOME` when it
  installs a skill, and names its manifest `.capsa-files` (the old `.acus-files` is read and
  replaced).
- `capsa-core::hooks` supports Codex's `hooks.json` and a Windows command override.
- The Claude Code hook runs `acies hook` from PATH, so a chezmoi-managed `settings.json` can hold
  the entry; the Codex hook keeps the absolute path and `commandWindows`.
- The session hook and the opencode plugin inject `CORE.md`, which names the task-to-command
  table and states that acies replaces `rg`/`grep` for repository search.

### Removed

- acies does not carry over acus's guard, patch, run, script, batch, diff, blame or hooks other
  than session start, and it has no index or cache.

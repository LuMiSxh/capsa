# acies

<img src="../.github/assets/acies.svg" width="96" height="96" align="right" alt="acies icon" />

Fast, read-only code search and navigation for coding agents, especially Code Mode. `acies`
replaces the useful half of the retired `acus`: it finds, reads, outlines, maps and follows code,
and never edits, runs or intercepts it.

| Command | What it does |
| --- | --- |
| `acies find` | Regex search with the enclosing symbol of each hit. |
| `acies show` | Files, line ranges and symbols, at a git revision too. |
| `acies outline` | Symbols with kinds, depth and line ranges. |
| `acies files` | Gitignore-aware file listing, optionally with line counts. |
| `acies map` | A budgeted repository tree with line counts and top symbols. |
| `acies follow` | Syntactic callers and callees, as a tree. |

Every address the tools print parses back into `show`. `--json` prints one document per call with
`"schema": 1`; `show --json` entries are `{address, start, end, text}`.

## Install

```sh
cargo install --path acies/crates/acies-cli
acies self setup                 # every harness found here
acies self setup --target claude # or codex, opencode, all
acies self doctor
```

`self setup` installs the skill and one `SessionStart` hook plus one `SubagentStart` hook:

- **Claude Code**: `~/.claude/skills/acies` and `settings.json`.
- **Codex**: `~/.agents/skills/acies` and `$CODEX_HOME/hooks.json` (or `~/.codex/hooks.json`).
  Codex asks you to trust the new hooks in `/hooks`; doctor says so until you do.
- **opencode**: the skill under the effective config directory, plus a plugin in
  `plugins/acies.ts` that seeds every session once. It needs no edit to `opencode.jsonc`.

Hooks print the same injected text on every harness. A `SessionStart` with `source` `resume` or
`fork` prints nothing.

## Rules

- No index, no cache and no database: every command reads the live working tree.
- No editing, command running, call interception or guard. `find`, `show`, `outline`, `files`,
  `map` and `follow` are the whole surface.
- The CLI is the interface. Code Mode calls it with `--json`; an MCP adapter may wrap the same
  library later, but is not part of this binary.
- No ranking by default: path and line order. A hit budget names the command that shows the rest.

## Build

```sh
cargo test -p acies-cli -p acies-walk -p acies-syntax -p acies-search -p acies-graph
cargo build --release -p acies-cli
```

The engines are `acies-walk` (ignore/globs), `acies-syntax` (tree-sitter outlines and addresses),
`acies-search` (grep-searcher) and `acies-graph` (callers and callees). `acies-cli` owns the
binary, output and `self` commands.

## Usage log

`find`, `show`, `outline`, `files`, `map` and `follow` append one line per run to
`$XDG_STATE_HOME/acies/usage.jsonl` (or `~/.local/state/acies/usage.jsonl`) with the command,
working directory, duration, counts and exit code. It holds no source text and no query. The hook
and the `self` commands never write it.

## License

MPL-2.0. See [LICENSE](../LICENSE).

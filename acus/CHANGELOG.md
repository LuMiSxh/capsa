# Changelog

## [Unreleased]

### Changed

- acus is retired: it receives no new updates or releases. The maintained tools are census and pons.

## [0.29.1]

### Added

- In Claude Code's Code Mode (the REPL) the guard passes every call: rewrites corrupted the output
  scripts read, and refusals threw mid-script. `[guard] code_mode` (`auto`, `on`, `off`) and
  `ACUS_CODE_MODE` select it; `auto` reads `CLAUDE_CODE_EXPERIMENTAL_CODE_MODE` or the `repl-mode`
  record in the first 64 KiB of the session transcript, cached per session. `on` outside Code Mode
  turns the guard off, including its secret and outside-repo checks.
- The skill has a `## Code Mode` section: the REPL runs commands (`$`, `.exitCode`) and edits
  (`edit()`, `write()`), and acus only navigates code through `$` with `--json`. In Code Mode
  SessionStart and SubagentStart print that section instead of `CORE.md` (and no saved-scripts
  note), so a worker no longer gets the core skill twice. `acus script`'s `$` and the REPL's are
  documented as two dialects.
- `acus script` `$` results and the error a failing `$` throws also carry `.exitCode`, the same
  value as `.code`.

## [0.29.0]

### Added

- `acus script` gains a `$` shell tag: ``await $`cargo test`.nothrow().text()`` runs a command
  through acus's command path, joining zero or more `${…}` values as single-quoted shell words (an
  embedded `'` becomes `'\''`). Command handles have `.text()` and `.nothrow()`: a nonzero exit
  throws with its `code` and merged stderr, or resolves as a result with `.nothrow()`. Interpolation
  is refused on Windows, where commands run under `cmd /S /C`.

### Changed

- The skill sends 2+ planned calls in a Code Mode session to the `REPL` tool and keeps
  `acus script` for agents and surfaces without Code Mode and for saved scripts. `CORE.md`
  carries the same split; the skill evals cover the Code Mode phrasing and the fallback.

### Removed

- MCP support is gone from `acus script`: the `acus-mcp` crate, the `import … from "mcp:NAME"`
  modules, the `[script] mcp` config key (an old config that sets it now fails as an unknown key)
  and the script permission checks for `mcp__SERVER` tools. No script used them.
- The script `run()` function is gone; a script call now throws `ReferenceError`. Use the `$` shell
  tag, which has the same guard, `Bash(...)` rules, deadline and noise filter, plus `.text()` and
  `.nothrow()`. The CLI `acus run` and `acus batch`'s `run` lines are unchanged and keep `--tail`,
  `--grep`, `--drop`, `--timeout` and `--json`.

## [0.28.0]

### Added

- C# outlines and addresses: namespaces, classes, interfaces, structs, records, enums, delegates,
  methods, constructors, properties, fields and events, plus calls for invocations and object
  creation. Enabled by the `lang-csharp` feature, on by default; the macOS release binary from
  `cargo build --release -p acus-cli` grows from 26,244,096 to 33,559,088 bytes (+7.3 MB).
- Go outlines and addresses: packages, functions, methods, structs, interfaces, type aliases and
  file-scope consts and vars, plus calls for bare, package-qualified and method calls and generic
  instantiations. Enabled by the `lang-go` feature, on by default; the macOS release binary from
  `cargo build --release -p acus-cli` grows from 33,559,088 to 33,773,792 bytes (+0.21 MB).

## [0.27.0] - 2026-11-27

### Added

- `acus script --check` parses an inline program and stops: nothing runs, no file or command
  changes. It prints the size and exits 0, or the syntax error and exits 2; `--json` prints
  `{"bytes": N}`.
- Script function `readJson(path)` parses a JSON file under the same Read rules as `read`, and
  `parse.csv(text, {delimiter, header})` turns CSV into objects keyed by the header, or arrays with
  `header: false`. Quoted fields may hold the delimiter, a newline and doubled quotes; an unclosed
  quote is an error with a hint.
- `acus batch` caps each line whose command takes `--head` at 100 lines by default; an explicit `--head`
  or `--full` on the line lifts it, and a `--json` or `--format json` line is left whole.
- The guard rewrites a whole-command `acus ctx` to `acus run`, so instructions written before 0.24 no
  longer cost a failed turn.

### Changed

- `acus outline` caps output at 200 lines by default (was 400), and `acus find --block` caps one block
  at 40 lines (was 80).
- The `acus` skill description is 498 characters (was 883), and CORE carries the cap, multi-address
  `show`, `map` and `patch --run` habits. CORE opens with the one-script habit, names
  `acus script --check` and saved scripts, and stays under 400 words.
- `reference/script.md` gains a cookbook of one-call recipes for find-then-read, map-then-edit,
  edit-then-check and JSON/CSV data, and documents `readJson` and `parse.csv`.

### Removed

- The guard's tree hint for `tree`, `ls -R` and `find` listings; CORE names `acus map` and `acus files` directly. An old `tree` line in `guard.jsonl` still parses.
- The guard's edit-script hint for scripts whose file literals are outside the repository; the deny for
  repository source files stays.

## [0.26.0] - 2026-11-26

### Added

- `acus run` detects the test runner from its output: cargo test, cargo nextest, Swift XCTest and
  swift-testing, pytest, go test, vitest and jest, Bun, Deno, RSpec, PHPUnit, CTest and dotnet
  test. It drops their passing, skipped and progress lines, and the footer carries the counts
  (`N passed, M skipped, K failed`). A failing run keeps the failure lines, their captured
  output, the failing summary and the exit error. SwiftPM's `Building for debugging...` and
  `Build complete!` and swift-testing's library banner go too, and nested XCTest `Executed`
  summaries fold to the last one.
- `acus run --explain` names the detected runner and how many lines each noise kind dropped.
- `acus run` with no command prefers `cargo nextest run` on a Cargo project when nextest is
  installed, and falls back to `cargo test -q`.
- `acus run` folds a run of four or more similar status lines from a tool it does not know,
  keeping the first and last line and counting the rest, as long as the run carries no error,
  warning or failure.

### Changed

- `acus run --max-output N` keeps every failure block and the last N lines, instead of the first
  and last halves, so a failure in the middle survives the budget.

### Fixed

- `acus patch` reads a SEARCH block that quotes a whole conflict section correctly: the `=======`
  inside the quoted section is text, not the block's separator. It also refuses to write an
  unmatched conflict marker, or to add conflict markers to a file that had none, unless
  `--allow-broken`.

## [0.25.0] - 2026-11-23

### Added

- `acus script` logs inline programs, from `-e` or stdin, to `script.jsonl` too. Their records have
  `"inline": true` and no `name`, and carry `ms`, `ok`, `cwd` and `calls`, the host calls the program
  made. Saved-script records keep their fields, so existing readers still parse them.
- `acus batch` runs acus commands from stdin, one per line, in parallel, and prints each under a
  `== command` header in line order. `--head N` caps each line's output and `--cut N` clips each
  printed line, and exits 0 when a line found something, 1 when none did and 2 when a line failed. `patch`, `script`, `batch` and `self` lines are refused, and the others still run.
- `acus script` keeps what a failed program printed, and the host calls that finished unawaited,
  before its error. `--json` lists the unawaited ones under `unawaited`.
- `acus script` prints every result kind as its command's text, and other values as compact JSON.
- `acus script` caps its output at 400 lines and 24000 bytes: `--max-output N` or `[script] output`.
  Prints come first and the return value keeps half the budget. `--json` is not capped.
- Script functions `all([...])` (a failed entry becomes `{ok: false, error, hint, call}`),
  `retry(fn, {times, delayMs})` and `sleep(ms)`. A program without `return` or `print` returns its
  last expression.
- `acus script` and `acus batch` follow Claude Code's permission mode. Hooks (`UserPromptSubmit`,
  `PostToolUse` for `ExitPlanMode` (when plan mode ends), and `PreToolUse` when it carries `permission_mode`) record it per session in
  `<state dir>/permission-mode/<session id>.json`; `acus self setup` registers them and `self
doctor` checks them. In `plan` mode a script refuses `run()` and edits; in `dontAsk` mode it
  refuses `run()`, edits, `fetch` and MCP calls that no allow rule covers. `[script] strict = true`
  applies the same to `default`, `auto` and `acceptEdits`. `bypassPermissions` and a mode not
  known behave as before. An edit of `.git/` or a Claude settings file needs an allow rule in
  every other mode, and a `Bash(...)` rule sees the `bash -c` body behind options such as `-o
pipefail`, `-ec` and `--`.
- Script calls obey Claude Code's `Bash(...)`, `Read(...)`, `Edit(...)`, `Write(...)`,
  `WebFetch(...)` and `mcp__` deny and ask rules, and refuse the matching call with a hint. A batch
  applies the `Bash(...)` rules to its `run` lines.
- Script functions `write(path, text)`, `edit(path, old, new, {all})` and `patch([{path, old, new,
all}])` change files under the Edit rules; the array form applies all or nothing.
- Read-only script calls (`find`, `show`, `outline`, `files`, `follow`, `diff`, `log`, `blame`,
  `read`, `stat`, `exists`) are remembered within one run; a write clears them.
- Script function `fetch(url, {grep, head})` reads an http or https page as markdown. `[script]
fetch_deny` lists hosts it refuses, and `[commands] disabled = ["fetch"]` turns it off.
- Script function `read(path, {offset, limit, numbered})` reads files under the repository and
  `permissions.additionalDirectories`; an image or binary file returns its metadata.
- Script functions `stat`, `exists`, `env` (names with `KEY`, `TOKEN`, `SECRET`, `PASS`, `AUTH` or
  `CREDENTIAL` return `"<set>"`), `textDiff`, `parse.toml` and `parse.yaml`. `parse.yaml` reads the
  first document of a multi-document file and returns `null` for empty text.

### Changed

- Building needs Rust 1.100 or newer (was 1.99.1).
- The `script` feature, on by default, adds the `serde_norway` dependency for `parse.yaml`; `htmd`, `ureq`, `url` and `chrono` come with it.
- `acus` records the Claude Code permission mode on `UserPromptSubmit` and on `PostToolUse` for `ExitPlanMode` (when plan mode ends). After updating, run `acus self setup` to install these two hooks in `settings.json`; `SessionStart`, `PreToolUse` and `SubagentStart` are unchanged.
- The skill sends 2+ calls that can be planned to one `acus script`, and independent acus commands
  to `acus batch`, in place of back-to-back Read, Grep, Glob, Edit, Bash and WebFetch calls.

### Fixed

- `acus self update` and `acus self skill --install` remove skill files that an older version
  shipped, such as `reference/ctx.md` after the `ctx` topic became `run`. Each install lists the
  files it wrote in `.acus-files` beside `SKILL.md`, and the next install removes the listed files
  it no longer ships. Without that list, it removes the `.md` files in the subdirectories the skill
  ships files in and leaves every other file in the skill directory alone. `acus self uninstall`
  removes the listed files too, and `acus self doctor --fix` repairs a skill that still holds one.

## [0.24.0]

### Added

- `acus script` imports MCP servers from Claude Code's settings: `import gh from "mcp:github"`
  gives an object whose methods are the server's tools (results as `structuredContent`, else text,
  else the raw content; a tool error throws), and `tools` lists them. It is opt-in per server with
  `[script] mcp = ["github"]` in the acus config; `permissions.deny` and `permissions.ask` rules for
  `mcp__SERVER[__TOOL]` refuse a tool. Stdio servers only, started at the first import, killed with
  their process group at the end of the run or at the deadline. The client is the new crate
  `acus-mcp`, linked only with the `script` feature. Leading `import` lines now work in inline
  programs, and `[script] timeout` sets the script time limit (default 120 s).
- `acus patch --run 'CMD'` runs the command after the patch applies, prints its condensed output
  after the patch's and exits with the command's code. A failed patch runs nothing, and neither
  does `--check`. With `--json` the result is one object with `patch` and `run` keys.
- `acus script` runs a JavaScript program (`-e CODE` or stdin) on an embedded QuickJS engine with
  `find`, `show`, `outline`, `files`, `follow`, `diff`, `log`, `blame`, `patch`, `run` and `read`
  as functions that return structured results, so one call replaces a chain of lookups. Options
  are parsed by each command's own flags; `run()` applies the guard's decision; `patch` is the
  only write. Limits: 120 s, 256 MB memory, 1 MB stack. `--topic script` prints the reference.
- Script functions return promises and run on worker threads, at most 8 or the core count at a
  time, so `await Promise.all([find(a), find(b), run('cargo test')])` runs its calls together.
  Calls start in program order; `patch` waits for every call before it and holds back every call
  after it. Benchmark: `Promise.all` of three `run('sleep 1')` through the debug binary takes
  1.04 s, against 3.18 s for three awaits in a row (the same calls one after the other took
  that long before). A script without `await` on a function now gets a promise, not a value.
  At the script deadline, calls not yet started are dropped and each `run()` timeout is cut to
  the time left, so its command is killed and the script exits 2 within about 2 s. A call the
  script never awaits still finishes before the script ends. A script that finishes after the
  deadline always exits 2, even when a late call result let it complete. No tokio: plain threads
  and a channel, so the `acus hook` path is unchanged.
- `acus script save NAME --note TEXT [--global]` saves a script (an ES module with `description`,
  `params` and a default function) as an immutable version; `acus script NAME[@V] key=value…`
  runs it, and `list`, `show` and `log` report on it. Repo scripts live in `.acus/scripts/` with
  a `.gitignore` of their own, global ones beside the config file; a repo script overrides a
  global one. Scripts import each other as `repo:name@2` or `user:name`. Runs are logged to
  `script.jsonl`. SessionStart adds `acus scripts here: a, b, c` for a repo that has saved
  scripts, from files only; a script unused for 30 days is left out.

### Changed

- The guard adds no context note when it folds a pipe into a flag (`acus find X | head -30` runs as
  `acus find X --head 30`): pipes are accepted syntax. The rewrite and its `rewrite` log entry are
  unchanged, other rewrites keep their notes, and the skill no longer calls piping a mistake.
- `acus ctx` is renamed `acus run`, with no alias: the guard rewrites builds and tests into
  `acus run '…'`, `--topic run` prints its reference, and the config section `[ctx]` is `[run]`,
  so a config file that still has `[ctx]` fails to load until it is renamed. The repeat-failure
  state moves from `acus/ctx/` to `acus/run/`. Guard rule names (`ctx-pipe`, `build-pipe`) and the
  `guard.jsonl` fields are unchanged. The batch `acus run`, which read several commands from stdin,
  is removed with its skill section.
- The skill is shorter: `SKILL.md` 1146 → 1021 words, with flag detail moved to the references,
  and `CORE.md` (297 words) gains the `acus script` row and example. Evals (`no-hooks`, Haiku,
  one run each) before → after: trigger recall 4/12 → 6/14, near-miss specificity 12/12 → 12/12,
  tasks 1/6 → 1/9; the 28 shared cases differ in two, one each way. A rewritten description
  (invoke first, trigger phrasings with their commands) and an exact-forms table in `SKILL.md`
  then raise it (repeat 2) to trigger recall 28/28, near-miss specificity 23/24, tasks 13/18.

## [0.23.0]

### Added

- `acus self doctor` gets an `update` line: ok with `<version> is the latest`, a warning with
  `acus self update` as its fix when a newer release exists, or ok with `could not check for
updates` when GitHub does not answer within 3 seconds. The newest release is saved in
  `latest.json` in acus's state directory and reused for a day; `acus self update` saves it too.
  `CAPSA_UPDATE_CHECK=off` skips the lookup and reports the line as unchecked. Only `self doctor`
  looks, so no hook, guard or proxy start reaches the network. The check and the release lookup
  live in `capsa-core`.
- `acus` publishes the guard blocks of each session in the capsa bulletin, `acus.json` with
  `guard_blocks`: the count per session id for the 16 latest sessions, current for a day. A block
  adds one to its session's count and rewrites the bulletin after the reply is printed. A
  SessionStart registers its session with its count, or 0; a compaction or `/clear` keeps the
  count. An allowed call writes nothing. The per-session state is the `blocks` line of the hint
  state file, `guard-hints/SESSION`. Benchmark (`hyperfine -N -w 5 -r 50`, release, p50 / p95): a
  block decision 2.16 / 2.42 ms before and 2.34 / 2.75 ms after (a second run 2.29 / 2.54 ms); an
  allowed call 2.06 / 2.27 ms before and 1.97 / 2.14 ms after, unchanged. The bulletin is written
  without fsync: `capsa_core::bulletin` in `core` now writes through `fs::write_cache`, since a
  lost write only reads as unknown. With the fsyncs of `write_atomic` a block decision took 10.80 /
  12.07 ms. The bulletin lock costs nothing measurable (2.35 / 2.92 ms p50 / p95 without it).
- `acus ctx` leads its output with `3rd identical failure of this command in this session, same
key line: …` when the same command fails in the same directory with the same error lines three
  times in a row. A session is identified by `CLAUDE_CODE_SESSION_ID`, which Claude Code sets for
  the commands it runs; without it, runs share one state file. A run more than 30 minutes after
  the previous one starts a new count, and a success clears it. The state is
  `acus/ctx/<session>.json` in the state directory. `--json` adds a `repeat` object (`count`,
  `key`) from the third identical failure on; other output is unchanged. The lead line stays
  outside the `--head` budget, so the command output is cut exactly as without it.
- `acus self doctor` reports `guard log file`. A guard log that exists but cannot be opened for
  appending, such as one created by `sudo`, fails with a hint, instead of every decision being
  dropped unseen.
- `acus self doctor` gets an `interop` group, after `guard`, with one line for `census`: `not
installed, off`, or census's bulletin age and the features that use it, adaptive guard hints
  and guard blocks in the census status line. The lines are informational and never fail the
  check. `acus self uninstall` removes acus's bulletins too, `acus.json` and `acus-release.json`,
  with the binary.
- `acus self setup` moves a guard log that older releases left beside the config file, with its
  `.old` copy, into the state directory. If the state directory already has a guard log, setup
  merges the old lines in front of it instead, oldest first, and leaves the state `.old` copy as
  it is. `--dry-run` only reports the move. `acus self doctor` warns about such a leftover, even
  when the state log exists, and names `acus self setup` as the fix.
- `acus self doctor --fix` makes the safe repairs before it reports: it updates an outdated skill
  for Claude Code and Codex and adds missing or outdated hooks in an existing Claude Code setup.
  Each repair is listed under `fixed`, and `--json` adds the same array. A missing skill, a guard
  log an older release left beside the config file, deletions, config values and the network keep
  their hints, and a PreToolUse matcher you chose stays as it is.

### Changed

- Repeated guard hints adapt to how well the agent follows them. When census publishes a current
  follow rate for a rule, the interval between shown hints moves from `[guard] hint_every` (rate
  0.5) up to `hint_every_max` (rate 1.0, default 4 times `hint_every`) or down to
  `hint_every_min` (rate 0.0, default half of `hint_every`, at least 1). A missing, stale or
  unreadable bulletin keeps `hint_every`. The census bulletin is read only when a hint is due
  within the bounds, so most calls never open it. The hint counts in `guard-hints/SESSION` gain a
  third field, the call that last showed; older files still read. Benchmark: `hyperfine -N -w 5
-r 50 acus hook` (release, `hint_every` = 10, temp state dir) for `git status` (hint) and `ls`
  (pass), p50/p95: hint 2.29/2.54 ms before, 2.27/2.95 ms after; pass 1.90/2.02 ms before,
  1.97/2.10 ms after. A second before run read 2.30/2.39 and 2.13/2.25 ms, so the difference is
  inside the run-to-run noise.
- The guard's hint throttle locks a session with an OS file lock (`capsa_core::lock`) instead of a
  `create_new` lock file with a nonce and stale-lock breaking. The kernel drops the lock when a
  process dies, so a crashed guard no longer leaves a lock that hints wait out. Pruning also
  removes the `.lock` files of idle sessions and leftover `.brk` files of older versions.
  Benchmark: 1000 `hints::show` calls with `hint_every = 2` (`cargo test --release`, best of 7)
  take 248 ms before and 148 ms after.
- The guard log lives in the state directory: `$XDG_STATE_HOME/acus/guard.jsonl`, by default
  `~/.local/state/acus/guard.jsonl`, or `%LOCALAPPDATA%\acus\state\guard.jsonl` on Windows. It was
  next to the config file. The guard hints stay next to the config file.
- The config file is read through `capsa_core::config`. A config that does not parse reports the
  line and column that `capsa-core` names, and the guard's config note carries that text instead of
  the TOML snippet. The hint is unchanged. Benchmark: `acus hook` on a PreToolUse Bash call, release
  build, `hyperfine -N -w 5 -r 50`: p50 2.07 ms before and 2.06 ms after, p95 2.74 ms and 2.49 ms,
  median 23.38 M instructions both.
- `acus self doctor` shows the age of the last guard entry in the units `acus log` uses, such as
  `5m ago`, `2h ago` or `3d ago`. It showed `5 min`, `2 h` and `3 d`.
- `acus self update` fails when adding the hooks of the new release fails, as it already did when
  the skill reinstall failed. Before, the update reported success with the hooks missing.
- In a build without the `cmd-update` feature, `acus self update` and `acus self uninstall` both
  report that acus was built without `cmd-update`.

### Fixed

- `acus ctx --timeout` kills the whole command tree on Windows, with `taskkill`, as it already did
  on Unix. Before, only the shell was killed and its children kept running.
- The guard's hint throttle no longer underflows when the stored last-shown call is ahead of the
  count, and a count file from before the third field now sends the next hint where the old
  `n % every == 1` rule showed it, instead of one interval after the last call.

## [0.22.1]

### Added

- `acus self setup` also registers `acus hook` for `SubagentStart` with no matcher, so every
  subagent gets the skill without a hand-written entry. An entry already scoped with a matcher,
  such as `Explore|Plan`, is kept as it is and reported as `already set`; setup never adds a
  second acus entry. `acus self doctor` reports `SubagentStart hook`, and warns with
  `run acus self setup` when it is missing. `acus self uninstall` leaves all hooks in place, as
  it does for the others.
- `acus self update` runs `acus self setup --add-missing` with the new binary, which adds the
  hooks of the new release that the settings lack, such as `SubagentStart`. It keeps every acus
  entry already there, whatever its matcher, replaces the entries of the older `acus skill` and
  `acus guard` forms, and prints nothing when no hook is missing. It writes nothing unless acus
  was set up for Claude Code.

### Changed

- `acus self doctor` reports each hook on its own state: `outdated: <command>` for an acus entry
  that runs another command, `not registered` when it is missing, each with
  `run acus self setup`. The PreToolUse matcher check stays.

## [0.22.0]

### Added

- The guard refuses a shell write into a source file inside the repository (`cat`, `printf` or
  `echo` with `>` or `>>`, heredoc or not, and `tee`) under the new rule `file-write`, and names
  `acus patch` (`*** Add File:` / `*** Update File:`) or the Write tool instead. Targets outside
  the repository or under a `$VAR`, data files, Markdown, `/dev/null`, fd redirects and `cat FILE
    > OUT`copies pass; a write in a loop or group is a hint and`command `escapes. A python or
node edit script (rule`edit-script`) is now refused instead of hinted when every code file it
names is a source file in the repository. A segment without `>`or`tee` returns after one
    > substring check; there is no guard benchmark, so no timing is claimed.
- `acus patch --fuzzy` adds a final, opt-in matching pass that ignores whitespace-only
  differences: tabs vs spaces, runs of horizontal whitespace and blank lines. It must match
  once, REPLACE is written as given, and the output notes each block as
  `matched fuzzily (whitespace): PATH block N at A-B`; `[patch] fuzzy = true` sets it by default,
  and `--no-fuzzy` turns that default off.
- `acus hook` handles `SubagentStart`: it prints the core skill as `additionalContext` for a
  subagent, which does not see `SessionStart` output. `acus self setup` does not register that
  hook entry.
- `skill/CORE.md` must stay under 300 words (was 250), and the skill says not to re-read `acus
patch` output and to send the whole change set in one patch.

### Changed

- The skill tells agents to call `--head`, `--tail`, `--grep` and `--drop` instead of piping
  `acus` output: the guard rewrites such a pipe anyway, so it only costs a call and a notice.

## [0.21.1]

### Fixed

- The skill's `description` in `SKILL.md` is valid YAML: a colon followed by a space ended the plain scalar, so strict frontmatter parsers rejected the file. The colon is now a comma.

## [0.21.0]

### Added

- `acus patch`: `*** Append File: PATH` appends `+` lines after the file's last line, with one newline between them; a missing file still needs `*** Add File:`.
- `acus patch`: `*** Resolve Conflict: PATH --ours|--theirs|--both|--base` resolves every conflict section of a file, and `PATH:LINE --theirs` only the section around a line, so one patch can pick different sides. A file that still has markers is syntax-checked only on its result. In 14 days the guard refused 28 `sed -i` edits and 22 syntax-gated patches over 100 Python conflict scripts.
- `acus diff`: without REV, a status header names the branch, its upstream and ahead/behind position, the staged, unstaged, untracked and conflict counts, and any merge, rebase or cherry-pick in progress; `--stat` prints `path +A -R` per file with a total, `--name-only` one `STATUS path` line each, and `--conflicts` the unmerged paths with their conflict line ranges (exit 1 when there are none). In 14 days: 653 `git status`, 129 `git diff --stat`, 51 `--name-only` and 33 `--diff-filter=U` calls. The header, the untracked list and the conflicts come from one `git status --porcelain=v2 --branch` call, which replaces `git ls-files`.

### Changed

- `acus guard` is now `acus hook` (hard rename, no alias), and `acus hook` dispatches on the
  input's `hook_event_name`: `SessionStart` prints `CORE.md` and resets the hint counts after a
  compaction or `/clear`, `PreToolUse` (or an input without an event, as Codex sends) runs the
  guard as before, and any other event, empty input or invalid input prints nothing and exits 0.
  `acus self skill` stays as the manual command (`--full`, `--topic`, `--install`).
  `acus self setup` writes `acus hook 2>/dev/null || true` for both events and replaces the old
  `acus self skill` and `acus guard` entries in place; `acus self doctor` reports them as
  outdated. Breaking for existing `settings.json` entries and scripts that call `acus guard`:
  rerun `acus self setup`. Guard latency on a passing `PreToolUse` payload, median of 60
  (`hyperfine -N --warmup 20 --runs 60`, release), before → after: 2.73 → 2.77 ms; on a
  `SessionStart` payload 2.73 → 2.70 ms (`acus self skill` 2.73 → 2.70 ms). The dispatch reads
  one field from the JSON the guard already parses.
- Guard: `git log` with a count (`-N`, `-n N`, `--max-count=N`), `--oneline`, `--stat`, a built-in
  `--pretty`/`--format` layout (`oneline`, `short`, `medium`, `full`), `--date=…`, one revision
  and `-- PATH…` is rewritten into the `acus log` call that lists the same commits and paths, with
  `HEAD` named when only paths are given. A format string (`--format=%H`, `--pretty=format:…`),
  `-p`, `--grep`, `-S`, `--author`, `--all`, `--graph`, `--follow`, several revisions, a pipe, `&&`
  and command substitution keep the command as it is. Guard latency: a rewritten `git log` call
  4.7 → 5.1 ms, a `git log --format=%H` that passes 4.8 → 4.8 ms and an unrelated call
  4.7 → 4.7 ms (`hyperfine -N --warmup 20 --runs 60`, release build); the startup path of a
  passing call is unchanged.
- The agent skill follows the skill spec. `SKILL.md` is 107 lines and 6,023 bytes (about 1.5k
  tokens) with a 507-character description, down from 130 lines and 11,223 bytes (about 3k
  tokens); long flag lists moved to `skill/reference/{find,read,patch,git,ctx}.md`, which
  `acus self skill --install` writes beside `SKILL.md` and `acus self skill --topic <topic>`
  prints. `CORE.md` is a line subset of `SKILL.md`: 34 lines, 1,365 bytes and 247 words, under
  the 250-word test (from 31 lines, 1,447 bytes and 247 words). Added `skill/evals/` with 12
  trigger queries, 12 near-misses and 6 task prompts, and a drift test that checks every command
  and flag named in the skill against the clap definition. The evals run through
  `scripts/skill-evals.py`; on Haiku, the CORE hook drove 9/12 triggers and the description
  alone 0/12, with 11/12 and 12/12 near-misses and 2/6 and 1/6 tasks. A description that names
  the Grep, Glob, Read and Edit calls it replaces raised the description alone to 5/12, with the
  hook at 9/12, near-misses unchanged and tasks 3/6 and 1/6.
- `acus diff --json` is an object, `{"header": …, "files": […]}`: the header is present for the working tree and absent for `REV..REV`, and an empty diff is `{"files": []}` where it was `null`. Breaking for scripts that read the old top-level array.
- `acus diff -p` summarises a moved symbol once (`  moved kind name ← path:range (unchanged|edited)`), prints the body diff only when it was edited, outlines an added file (or its first 20 lines without an outline), hides blank changed lines and caps each file at 80 changed lines (`--full` restores the old view). `acus diff -p 7049404..1862ade -- acus/crates/acus-cli/src/cmd_find` went from 8,994 to 3,952 chars (−56%).
- `acus show`: a whole file over 400 lines shows its outline and first 60 lines with pointers instead of every line, and a call stops near 24k characters naming the address that shows the rest; `--full` prints everything; `--json` is never capped (it also ignores `--max-lines`). A 500-line file prints 114 lines instead of 500.
- `--head N` and `--cut N` work on `files`, `map`, `log`, `ctx` and `follow` as on `find`, `show`, `outline` and `diff`; `files --depth N` (`--max-depth`) limits the walk; `map` takes several paths and maps them as one tree; `-b` is short for `find --block`, `--max-columns` is an alias of `--cut`, and `acus log` defaults to `hash subject (age)`.
- `acus run` exits 0 when at least one line succeeded and lists the failed lines in a `failed: N of M lines (…)` footer; it exits 2 only when every line failed or `--fail-fast` stopped at the first. Output is cut fairly within a 24k-character budget, below Claude Code's 30k result cap, and each cut names `acus <cmd> --head N` (or `acus run --full`); `--full` lifts the budget and `--head`/`--cut` cap every line. In 14 days 278 run results were ≥15k chars, 14 hit the 30k cap, and 117 of 1,422 calls exited 2 on one failing line.
- `acus patch` reports every failing block in one run, each with its nearest match, and writes nothing, instead of stopping at the first.

### Fixed

- `acus patch` treats `<<<<<<< SEARCH` / `>>>>>>> REPLACE` blocks as acus's own patch syntax, not
  as git conflict markers: a file that quotes the patch format (such as `CORE.md`) no longer loses
  its syntax check. Both the syntax gate and `*** Resolve Conflict` count only a full `<<<<<<<` …
  `|||||||` … `=======` … `>>>>>>>` section whose opening label is not `SEARCH` and whose closing
  label is not `REPLACE`.
- `acus show` clips a first line larger than its character budget instead of printing only the header and pointing at the same address, and `acus run` clips a first line larger than its share or points at `--full`; `run` quotes every argument a shell would split in its `>>>` header and rerun pointers, replaces an existing `--head` instead of appending a second one, points `show` and `diff -p` cuts at `--full`, and refuses `self …` lines with an error because they write outside the capture sink.
- `acus find` with no path searches standard input only when it is a pipe or a regular file: a pipe is read to EOF (a note on stderr names the wait after 2 s of silence), while a terminal, socket, character device such as `/dev/null`, closed descriptor or empty file walks `.`. `cmd | acus find 'PAT'` and the guard's `grep` rewrite filter the command's output; a silent pipe no longer walks `.` after a fixed wait. An unknown short flag hints at `-e` for a pattern that starts with `-`.
- `acus self setup` installs the skill's `reference/` files, `acus self uninstall` removes them and the empty directory, and `acus self doctor` reports the skill as current only when they match.

## [0.20.0]

### Added

- `acus self setup [--target claude|codex|all] [--dry-run]` installs the skill and registers the SessionStart and PreToolUse hooks in Claude Code's `settings.json` (`$CLAUDE_CONFIG_DIR`, else `~/.claude`). A rerun changes nothing; `--dry-run` writes nothing.
- `acus self doctor` checks the install, config file, skill, hooks and guard files, grouped as in the other capsa tools. `--json` is one value; exit 1 when a check fails.
- `--agent` is a global flag, so `acus self update` and the other commands accept it like `--json` and `--human`.
- Guard corpus for Windows: `scripts/guard-corpus.sh --windows` builds `crates/acus-guard/src/tests/corpus-windows.jsonl` from the Windows guard log, with PowerShell and Git Bash calls, cwds and project roots normalised to `C:\repo`. The golden test `windows_corpus_decisions_are_golden` replays it. Names listed in the private redact file are replaced before the privacy filter.

### Changed

- `self update` works without a GitHub token; a token only lifts the rate limit.
- Dependencies updated (similar 2 → 3, zip 8 → 9, and the other crates to their latest releases).
- `acus self skill --install --agent NAME` is now `--target claude|codex|all` (hard rename, no alias). An older acus running `self update` launches the new binary with `--agent claude`, which fails once with the hint `run acus self skill --install`; run it once by hand, or install the new binary with the installer.
- `acus self update` and `acus self uninstall` print one JSON value under `--json`; the skill lines of uninstall are left out in that mode.
- Setup honours `CLAUDE_CONFIG_DIR` for the settings file; the skill still goes to `~/.claude/skills/acus/`.
- Guard: rewrites check the folded command from a single parse instead of parsing it again; decisions are unchanged. Median of 200 `acus guard` runs per payload, ms before → after: pass 72 → 71 and 69; rewrite 68 → 71 and 79 (two runs each, on a busy machine).
- Guard: hint pruning runs at most once a day, tracked by a `.pruned` marker file in the state directory.
- Guard: the scope's working directory and repository root are resolved on first use, not when the scope is built.
- `acus patch`: formatter binaries are found with the shared PATH lookup (PATHEXT aware) and looked up once per patch run.
- Guard: `guard.jsonl` lines are written by `capsa_core::log`: `ts`, then `level` (`info`) and `event` (`decision`), then the same fields. Lines from before still parse, census reads both, and rotation is unchanged (4 MB to `guard.jsonl.old`). Median of 200 `acus guard` runs per payload, ms before → after: pass 70.5 → 68; rewrite 71.5 → 70.
- Human output (`--human` on a terminal) of `files`, `log` and `diff` is aligned: `files` shows a table of paths and line counts with a total, `log` a titled table of commits, and `diff` lines up the file headers' paths and counts. Agent and `--json` output are unchanged.
- Colour comes from the shared palette (`capsa_core::render`): section headers are bold without colour, and dim notes use the same dim style as before.

### Removed

- `acus decide` and the `acus-decide` crate.
- `acus self skill --install --hooks`; use `acus self setup`.
- `acus self skill --agent NAME`; use `--target` (see Changed).

### Fixed

- Guard: a broken config no longer blocks the hook. Guard runs with the defaults and reports the error once per session as added context; other commands exit 2 with a hint naming the config file.
- `path not found` now carries a hint in `show`, `outline`, `find`, `follow` and `blame`.
- Colour in human output is off when `NO_COLOR` is set and non-empty, as in the other capsa tools; before, only the terminal check applied.

## [0.19.0]

### Changed

- Guard: dropped the `git log` hint; agents ignored it.

### Removed

- `acus usage`; it moved to `census usage` in the new census tool.

## [0.18.1]

### Fixed

- On Windows the guard expanded `~` to a home path with backslashes, so `cat ~/x/a.rs` was not rewritten; the expanded path now uses `/`.
- `guard.jsonl` lines written by parallel hooks could interleave into lines that are not JSON: a line and its newline were written separately. Each decision is now one write call, and a test appends from four threads at once and checks that every line parses.
- `acus guard` read a `command ` prefix on a pipe stage as an unknown command, so `grep X f | command head -30` ran unchanged. The stage is now read as `head`, and the search is rewritten to `acus find X f | command head -30`.

## [0.18.0]

### Added

- `acus usage --tools` shows the size of tool results per category, including each `acus` subcommand: characters and share of the group (`result-chars`, `result-share-of-group`; `result_chars` and `result_share` in `--json`). A result is attributed to the call that it answers.
- Shell writes (`cat > file <<EOF`, `cat >> file`, `tee file`, `printf … > file`) are counted as the `edit-shell` category, not as reads.
- `*** Delete Lines: PATH:A-B` deletes lines A to B (1-based, as `acus show` prints them) and `*** Move Lines: PATH:A-B` moves them, followed by `*** After: PATH:N` (N 0 for the file start), `*** After: PATH#Sym` or the same in another file. Each line directive needs `*** Expect:` with the exact text of line A on the next line, so a stale range fails with the actual line. Line numbers refer to the file before the patch; overlapping ranges, a target inside the moved lines and ranges past the end are refused.

### Changed

- `acus guard` rewrites an `acus patch` whose written lines are thrown away into `acus patch -q`: a `| head` or `| tail` as the last stage, or a redirect to `/dev/null` (also with `2>&1` or `&>`). `-q` prints the summary and errors, not the written lines. Other pipes and redirects are left as they are.
- The agent skill (`acus self skill`) makes `acus patch -q` the default when the written lines are not needed, names `*** Delete Lines` and `*** Move Lines` with their `*** Expect:` line, and says `-g '!dist'` excludes a path. It no longer asks agents to write a patch to a file before `cd DIR &&`; the heredoc is the normal form.
- `acus patch --help` lists `*** Delete Lines`, `*** Move Lines` with `*** Expect:`, and `*** After:`.
- `acus patch` echoes a `*** Replace Symbol:` body longer than 40 lines as its first and last 5 lines, with a `… N more lines` marker that names the `acus show` range; `--json` still lists every line. With `--fmt` the formatted lines are echoed in full.

### Fixed

- Codex `acus` calls were counted as 0 when their command was stored as escaped JSON or in a JS tool body; the command is now decoded first.
- The guard kept the pipe of a heredoc command inside an `&&` or `||` list on the wrong segment, so `cd X && acus patch <<'P' | tail` was not rewritten to `-q`; the pipe now stays on the heredoc command and later list elements no longer inherit its stdin.
- The patch syntax check no longer refuses C files with GNU `__attribute__((…))` or `__asm__(…)` groups, which tree-sitter-c reports as errors, nor JSON files that already use comments or trailing commas (JSONC such as Zed's `settings.json`); a strict JSON file that gains a trailing comma is still refused.

## [0.17.0]

### Added

- `--agent` selects agent output, as `--format agent` does; `CAPSA_HUMAN=1` now selects human output, as in the other capsa tools.
- `acus self uninstall [--dry-run]` removes the installed skill (`SKILL.md` under `~/.claude/skills/acus/` and `~/.agents/skills/acus/`, and the directory when it is then empty) and the binary. It refuses a binary not named `acus` and checks that before removing anything. Hooks in `~/.claude/settings.json` are left.
- `acus self update` writes the new binary beside the old one, syncs it and renames it over; a symbolic link is resolved to the real binary, and a link or non-file found at replacement time is refused with a hint. The checksum is verified before anything is written.

### Changed

- Commands about acus itself are `acus self <action>`: `acus update` is `acus self update` and `acus skill` is `acus self skill` (same flags, including `--install` and `--hooks`). There are no aliases. Every other command stays top-level. The hooks that `self skill --install --hooks` registers run `acus self skill`; registered `acus skill` entries are replaced on the next install. Update the SessionStart hook in `~/.claude/settings.json` when you install this version.
- The release-update code lives in `capsa-core` (feature `update`), shared with pons and velum; `cmd-update` now forwards to it and still gates `self update` and `self uninstall`.
- The guard keeps its tree-sitter parser per thread. Measured with the guard benchmark: no gain beyond noise (within 1%), kept for simplicity.
- Command-line errors from clap are rendered through `capsa-core` like every other error (a JSON object under `--json`), including inside `acus run`, where an unknown flag of `find` now carries the same hint as at the top level.
- Internal: `cmd_patch.rs` is `cmd_patch/` (`syntax.rs`, `tests.rs`) the rules of `acus-syntax` are `rules/mod.rs` and `rules/markup.rs`; `acus-guard` has directory modules for `read`, `search`, `rewrite`, `rules` and `build`.
- The crates are marked `publish = false`.
- Errors in agent output print the cause chain on one line (`error: top: cause`), with `hint:` on its own line after it; human output keeps the `caused by:` layout.
- `--json` errors are printed on stderr as a JSON object with `error`, `causes` and `hint` fields.
- `self update` reads releases from the private LuMiSxh/capsa repository, takes the newest `acus-v*` tag and needs `GITHUB_TOKEN` or `gh auth login`.

### Removed

- `install.sh` and `install.ps1` moved to the root of LuMiSxh/capsa; the copies in `acus/` are gone.

## [0.16.1]

### Added

- `--cut N` on `acus ctx` clips long output lines, as on `show`, `outline`, `diff` and `find`; headers and footers stay whole.

### Changed

- `acus find` leaves out the symbol label when the hit is the symbol's first line (its definition); a label stays when the symbol has hits in its body.

### Fixed

- A refused build or `acus ctx` pipe into `grep`, `cut` and `tail` offers a `Send instead` command only when it covers every stage: a `cut` before `tail` moves behind the ctx flags, and a stage no flag does (`cut` before `grep`, `tr`) or a later non-filter (`awk`) names no command.

## [0.16.0]

### Added

- `--head N` on `show`, `outline`, `diff` and `find` stops after N output lines and says how many were cut; `--cut N` on `show`, `outline` and `diff` clips long lines.
- `acus ctx --log FILE` reads a saved log, such as a background task's output file, through the same filters (`--tail`, `--grep`, `--drop`, context), with a note when the file is still being written.

### Changed

- ctx strips the job, step and timestamp prefixes of `gh run view --log` lines and drops `##[endgroup]`.
- `acus map` reads the symbols of several files in parallel (28 ms → 14 ms on this repository).
- Guard: `acus show|outline|find|diff … | head -N` becomes the same call with `--head N`; `--help`, `--json`, `--format`, `--head` and `--cut` calls are left alone.
- Guard: `cat`, `tail -N` and `grep` of a background task's `tasks/*.output` file become `acus ctx --log FILE` with the matching flags.
- Guard: `sed -i ['' ] 's/OLD/NEW/g' FILE` with literal text on one regular file becomes an `acus patch` Replace All, left to the agent's permission prompt. Unlike sed, the patch fails and writes nothing when OLD is not found. Directories, symlinks, regex characters, other flags and several files keep the refusal.
- Guard: `git log --oneline` runs without a hint.
- Guard: `gh run view --log` / `--log-failed` piped through filters becomes `acus ctx`.
- Guard: `timeout N BUILD | …` becomes `acus ctx 'BUILD' --timeout SECS …`; a timed build whose filters do not fold runs as written.
- Guard: a quoted `<` or `>` in a filter no longer blocks the ctx rewrite.
- Guard: `grep --exclude-dir={a,b}` (also `--include`/`--exclude`) with plain names becomes one `-g` per name.
- `acus patch` echoes at most 120 written lines and names the remaining regions as `acus show` addresses.
- `acus follow` analyses candidate files in parallel (123 ms → 56 ms for callers, 151 ms → 52 ms with `--down` on this repository).
- `acus find` parses only the files it prints and reuses read buffers and searchers (27 ms → 18 ms on this repository, 154 ms → 49 ms on a larger one).
- Guard: `acus ctx '…' --tail T | head -H` and `BUILD | tail -T | head -H` fold to the command without the head when H >= T; H < T keeps the refusal.
- Internal: the guard is its own crate, `acus-guard`; the Cargo features `guard-bash`, `guard-zsh` and `guard-powershell` are unchanged. Tree-sitter grammar versions are set once in the workspace. `acus follow`'s call-graph engine lives in `acus-search`.
- Guard: a grep or rg whose pattern or path the shell expands (`$VAR`, `${…}`, `$(…)`, backticks) runs as written with a hint to `acus find`, where it used to be refused.
- Guard: a build or `acus ctx` piped into a chain with `sort` or `uniq` runs as written, and so do `acus ctx '…'` and a build piped into stacked greps that no single ctx flag set expresses (`| grep a | grep b`); chains that fold, such as `| grep -v x | grep y`, still fold, and other unfoldable filters (`awk`, `sed`, `cut`) are still refused.

### Fixed

- `acus patch` writes through a symlink: an edit to a file that is a symlink, such as `CLAUDE.md` → `AGENTS.md`, changes the target and keeps the link, where it used to replace the link with a regular file.
- Guard: a grep or rg option word that is wholly quoted, such as `'-i'` or `"--exclude=target"`, is read as the option it is once the shell removes the quotes, where it used to become a file operand; a quoted word with braces, globs or `$` is still refused.
- Guard: a refused pipe into several filters names every one that no ctx flag does (`sort`, `uniq`), in order, where it used to name only the first.
- Symbol directives refuse a name that a type and its impl share, such as `enum Mode` with `impl Mode`, and write nothing; they used to act on only the impl and leave the type behind.

## [0.15.4]

### Changed

- Guard: filters piped after `acus ctx '…'` fold into its flags instead of refusing the command: `grep RE` → `--grep`, `grep -v RE` → `--drop`, a final `head -N` → `--max-output N`, a final `tail -N` → `--tail N`; a trailing `cut -c…` stays behind the rewritten command and a `2>&1` after it is dropped, since ctx already merges stderr. `sort`/`uniq`, filters with no exact ctx form, and a pipe inside the quoted command still refuse; the `Send instead:` line is given only when it covers every filter of the chain. A `2>&1` inside the quoted build command no longer blocks the build-pipe rewrite.
- Guard: grep over several files or directories, with `--include=GLOB` (→ `-g`), flags after the pattern, or glob paths, and `cat` of several files or a glob, are rewritten to one `acus find` / `acus show` call; globs are left for the shell to expand.
- Guard: guard.jsonl keeps calls up to 8000 characters (was 300), so logged calls can be replayed whole.

### Fixed

- Diff: untracked files are marked `?` in `acus diff` and in the `--json` `status`, like git's `??`, instead of `A`. `A` stays for files that are staged or new in a `REV..REV` diff.
- Guard: `grep -A/-B/-C … | grep -v …` after a build or `acus ctx` is refused instead of folded, because ctx drops lines before it cuts the context window. A grep without `-r` on a directory, and an `--include`/`--exclude` glob with braces, are no longer rewritten to a recursive or brace-expanding `acus find`.
- `acus show` exits 1 when one of its addresses fails (missing path or symbol), like cat, after printing the others.

## [0.15.3]

### Changed

- Guard: more read pipelines fold into one `acus show` range instead of being refused: `sed -n 'A,Bp' F | head -M` / `| tail -M`, `head -N F | head -M` / `| tail -M`, `sed -n 'N,$p' F | head -M`, and `cat F | sed -n 'A,Bp'` (also `'N,$p'`, `'Np'`). A tail over a range is clamped to the file's last line, so `head -20 F | tail -5` on a 10-line file shows lines 6-10.
- Guard: `grep … F | head -N` is rewritten to `acus find … --max-hits N`, and `| tail -N` on one file to `--last N`. With context flags (`-A`/`-B`/`-C`) the refusal names the find with `--max-hits N`.
- Guard: grep basic-regex escapes convert to `acus find`: `\b`, `\B`, `\w`, `\W`, `\s`, `\S` pass through, `\<` and `\>` become `\b`, and `$` or `<`/`>` inside a quoted pattern no longer block the rewrite. `grep -n 'R1\b\|R12' F` becomes `acus find 'R1\b|R12' 'F'`.
- Guard: a read piped into grep becomes one `acus find` over that range: `sed -n 'A,Bp' F | grep X` → `acus find 'X' 'F:A-B'`, likewise `cat F`, `head -N F`, `tail -N F` and `sed -n 'N,$p' F`, with a trailing `| head -N` as `--max-hits N`.
- Guard: a build piped through a filter chain becomes one `acus ctx` call: `grep RE` → `--grep`, `grep -v RE` → `--drop` (repeatable), a final `head -N` → `--max-output N` and `tail -N` → `--tail N`. A chain that contains `sort` is refused instead: ctx only drops adjacent repeats, not repeats sorted apart.
- Guard: a display filter (`head`, `tail`, `cut -c`) after a folded read or search stays behind the rewritten acus command instead of blocking the rewrite.
- Guard: refusals end with a `Send instead:` line holding the full replacement command when one exists, and a `Blocked:` line naming the refused segment otherwise.

### Fixed

- Guard: help and version output (`--help`, `-h`, `help`, `--version`, `-V`) of cargo, swift, `acus ctx` and other build tools is no longer treated as a build, so `acus ctx --help | grep X` passes.
- Guard: `tail -n +N F | head -M` is clamped to the file's last line like the other range folds.

## [0.15.2]

### Added

- `path:N-` is an address (line N to the end of the file, past the end as an out-of-range `A-B`) in `acus show`, `find` and `blame`. The guard rewrites `tail -n +N FILE` (also `tail +N`, `--lines=+N` and `cat FILE | tail -n +N`) and `sed -n 'N,$p' FILE` to `acus show 'FILE:N-'`, and `tail -n +N FILE | head -M` (also `cat FILE | tail -n +N | head -M`) to the line range N to N+M-1 of FILE.

### Fixed

- `acus follow` finds the callers and callees of functions that share a line, as in minified JS: each call is matched to its enclosing symbol by byte offset, not by line.
- Guard: `cat FILE 2>/dev/null | head -N` (also `2> /dev/null`, `2>&1`, and `| tail -N`) is rewritten to `acus show 'FILE:1-N' 2>/dev/null` (`:-N` for tail), as `head -N FILE 2>/dev/null` already is. A refusal of a `cat | head` pair that cannot be rewritten names its range when it has one, and never the whole file. `tail -n +N` reads from line N, not N lines, so it is rewritten to the open-ended `FILE:N-` range instead of a count.
- Guard: the per-session hint counter takes a short lock, so parallel hook calls no longer lose counts. A call that cannot get the lock within 50 ms shows its hint and leaves the count alone.

## [0.15.1]

### Changed

- Guard: a repeated pure hint (git log, git diff, edit scripts, reads and searches in loops) is shown on the first call of its rule per Claude Code session and then on every `[guard] hint_every`th call (default 10). The calls in between pass silently. A SessionStart after a compaction or `/clear` shows the hints again. Rewrites and refusals still show on every call.

### Fixed

- Guard: `grep -c`, `rg -c` and `--count` run as written. They were rewritten to `acus find … -c`, whose per-file output and total line differ from grep's count, so no rewrite, refusal or hint is given for a count.
- `acus files -g GLOB` (and `acus find -g`) matches a glob without a `/` at any depth, as `rg -g` does: `-g FooTests.swift` finds `Tests/A/B/FooTests.swift`. A glob with a `/` stays relative to the search root. An empty result with `-g` names what was searched.
- `acus diff` with no revision names the staged changes in a footer (`staged: N files +A -D (acus diff --staged)`) and prints it instead of `(no changes)` when only staged changes exist. The exit code stays 0; JSON output is unchanged.
- `acus patch` counts `+N -M` per file from the file's text before and after the patch, so context lines repeated unchanged in REPLACE no longer count as changes. The counts match `git diff --numstat`, also for `--check` and `--fmt`; a file touched by several directives, including an edit and a move of the same file, gets one line with its net count.

## [0.15.0]

### Added

- `acus follow ADDR` lists the callers of a symbol, recursively (`-d N`, default 2); `--down` lists what it calls, resolved to definitions in the repo. Calls are matched by name in the source, so only sure calls are followed; `?` edges are shown but not followed. `--json` for scripts.
- `acus show REV:path` reads a file as of a git revision (commit, branch or tag) with the same addresses: `REV:src/a.rs` counts from the repo root as git does, `REV:./src/a.rs` from the current directory.
- `acus blame path#Sym`, `path:A-B` or `path:-N` says who last changed each run of lines, one line per commit; `--json` for scripts. It reads the working tree, so `REV:path` is not accepted.
- `acus outline --kind` (`-k fn,struct`, comma-separated or repeated) keeps only symbols of those kinds; a match's parents stay as context lines.
- `acus patch --diff` prints a unified diff instead of the written lines; with `--check` it is a preview that writes nothing.
- `acus patch` SEARCH falls back to matching ignoring leading indentation (tabs vs spaces), writes REPLACE in the file's indentation and prints a `note:`.
- Guard: zsh and PowerShell are read by their own tree-sitter grammars. Claude Code runs Bash-tool commands in the user's login shell, so under zsh (`$SHELL`) the guard now parses `${(f)x}`, `=(cmd)`, glob qualifiers such as `*(.)`, `repeat 3 { … }` and `|&`, and guards the commands in them instead of letting the call through unparsed. The PowerShell tool is parsed by tree-sitter-powershell, with the old splitter as the fallback for a line the grammar rejects (for example `Get-Content a.rs,b.rs`). Cargo features `guard-bash`, `guard-zsh` and `guard-powershell` (all default) pick the grammars at build time; without them the hand-written splitter is used. The release binary grows by about 5.8 MB.
- Guard corpus: each case has a `dialect` (`bash`, `zsh` or `powershell`); the golden test runs it on the backend that dialect selects and skips cases whose grammar is not built. A hidden `acus guard --replay FILE` runs a file of cases through the guard.
- `acus find` takes an address in place of a path: `path:A-B`, `path:-N`, `path:LINE` or `path#Symbol` searches only that range, with line numbers counted from the start of the file. Addresses mix with plain paths, and `-g`/`-t` are ignored for them. Replaces `sed -n A,Bp f | grep x`.
- `acus find --cut N` clips each printed hit line to N characters (default 200), and `--last N` keeps only the last N hits of each file, applied after `-m`. Together they replace `grep x log | cut -c1-200 | tail -30`.
- `acus files --lines` appends each file's line count and a total; `--json` gives the same as data. Replaces `wc -l`.

### Changed

- `acus patch --check` reports what would change (`would update a.rs +1 -1`), and `--fmt` with `--check` is an error.
- Guard: Bash commands are split with tree-sitter-bash instead of a hand-written scanner. Each segment now knows where its stdin and stdout go and how deeply it is nested, so a rewrite replaces exact byte ranges. A command with `$( )` or backticks is no longer left unrewritten as a whole: `x=$(cat a.md); cat a.md` rewrites the outer `cat`. `FOO=1 cat a.md` becomes `FOO=1 acus show 'a.md'`. A command the grammar cannot parse (an unterminated quote, zsh-only syntax under the Bash grammar) runs unchanged.
- Guard: the golden corpus test no longer depends on `$HOME`; `~` expands through the scope, which a test fixes.
- Guard: `git diff` whose output reaches the agent is rewritten to `acus diff`: `git diff [REV] [-- PATHS]` becomes `acus diff -p …`, and `git diff --stat …` becomes `acus diff …`. `--staged`/`--cached` convert too. `A...B`, several revisions, other flags, a diff that gates `&&`/`||`, and a piped diff keep the hint.
- Guard: `BUILD | tail -N; echo "exit=${PIPESTATUS[0]}"` is rewritten to `acus ctx 'BUILD' --tail N; echo "exit=$?"`, so the pipeline converts too; zsh `${pipestatus[1]}` works the same. The echo must directly follow with `;`; other shapes keep today's behaviour.
- Guard: a read or search inside a loop or group whose output reaches the agent gets a hint naming the acus command (`for f in a.rs; do head -3 a.rs; done` hints `acus show 'a.rs:1-3'`), instead of passing silently. Captured or piped output in a group still runs unchanged.
- Guard: `cat f | head -N` becomes `acus show f:1-N`, and `sed -n '3p;7,9p' f` becomes `acus show f:3 f:7-9`. A `sed -n` script with a regex address is refused. `head -c` and `tail -c` pass.
- Guard: `acus ctx … | tail -N` becomes `--tail` with the smaller count: `--tail 5 | tail -3` gives `--tail 3`, and `--tail 3 | tail -5` gives `--tail 3`.

### Fixed

- Guard: a segment whose stdout is captured as data is no longer rewritten, refused or hinted. This covers `$( )`, backticks, `<( )`, `>( )` and every stdout redirect (`>`, `>>`, `1>`, `&>`, `>&2`, `>|`). Before, `{ cat old.md; } > new.md` became `acus show`, which put line numbers into the file.
- Guard: git hints and the other hints and refusals inside a loop or group whose output reaches the agent are hints, never refusals or rewrites, so `for f in a b; do git diff -- $f; done` gets the `acus diff` hint and runs.
- `acus blame` runs git from the file's directory, so an absolute path works from any directory. Lines not committed yet show `00000000`, author `-` and summary `uncommitted` (also in `--json`), instead of git's `Not Committed Yet` text.
- Guard: display-filter pipelines (`| head`, `| grep`, `| sort`, …) after a search, read or `acus ctx` count as output the agent reads, so they are refused or hinted again. Real consumers still pass: `xargs`, `sh`, `python`, `jq`, `awk`, `sed`, `while read`, `tee` and file redirects.
- Guard: a build command that contains `$` or a backtick is refused, not rewritten, because `acus ctx` would expand the text a second time. The suggestion still shows the double-quoted form; plain builds keep single quotes.
- Guard: rewrites and suggestions keep `$VAR` and globs unquoted, so the shell expands them as it did in the original command (`grep foo docs/*.md | head -3` suggests `acus find 'foo' docs/*.md`).

## [0.14.0]

### Added

- Guard converter: `acus guard` rewrites a command into an exact acus call and refuses only what it cannot convert. Claude Code runs the rewritten call in the same turn. `grep` and `rg` become `acus find`, `cat`, `head` and `sed -n` become `acus show`, and `BUILD | filter` becomes `acus ctx` flags. `grep -r` becomes plain `acus find`, which reports the hidden and ignored files it skipped; `-A/-B/-C N`, `-NUM`, `--include`, `--exclude` and `--exclude-dir` become `acus find` flags; `fgrep` becomes `-F`. POSIX basic and extended patterns are translated to Rust regex, or the call is not converted when the meaning could differ. `VAR=x`, quotes and `time` in a build are kept, and a build that uses `$` is left alone.
- Guard: `tail -N FILE` and `tail -n N FILE` become `acus show FILE:-N`; `head`, `head -N FILE` and `cat -n FILE` become `acus show`.
- Guard: `find DIR -name GLOB` (and `-iname`) and `rg --files` become `acus files`, and `fd` gets a hint that names it.
- Guard: `grep -x`, `grep -R`, `rg -L` (and `--follow`), and `-U` / `--multiline` map to the matching `acus find` flags (`-x`, `-L`, `-U`).
- `acus files [PATH…] [-g GLOB] [--hidden] [-u] [-t TYPE] [-L]` lists files under the given paths, with the ignore rules of `find`.
- `acus show path:-N` prints the last N lines of a file.
- `acus find` takes `-x` (whole-line matches), `-L` (follows symlinks, as in rg) and `-U` (multiline patterns), and `--files` gets a hint to `acus files`.
- `acus ctx --timeout SECS` kills the command's process group after SECS seconds, keeps the output so far and exits 124.
- New languages with outlines and symbols: Shell (`.sh`, `.bash`, `.zsh`), C (`.c`, `.h`), CSS (`.css`), SCSS (`.scss`, not on Windows), HTML (`.html`, `.htm`) and XML (`.xml`, `.plist`, `.xib`, `.storyboard`). `Info.plist#CFBundleIdentifier` resolves a plist key.
- `acus patch` checks each written file that tree-sitter supports before writing anything: a patch that gives a file more syntax errors than it had fails as a whole, naming the first new error's line with a few lines around it. `--check` reports it too. Files already broken and not made worse pass, and unsupported languages are skipped. `--allow-broken` writes the file anyway and prints a `note:`.
- `acus find` takes grep's `-A N`, `-B N` and `-C N`: N lines of context around each hit, overlapping ranges merged and non-adjacent groups split by `--`. Context lines print as `N-` and hits as `N`. An explicit `-A` or `-B` overrides `-C` on its side, and the last repeat wins. `--block` conflicts with them; `-o`, `-c`, `-l` and `--json` do not print context.
- `acus ctx CMD --grep RE` takes `-A N`, `-B N` and `-C N`, which keep the output lines after, before or around each match, like grep: groups that do not touch are separated by `--`, the last of repeated flags wins, and `-A`/`-B` override `-C`. Without `--grep` they are an error.

### Changed

- `acus log --oneline` and `acus diff --stat` are accepted as hidden no-ops, so git habits do not fail.
- `acus find` searches outside the result lock, and `acus show` parses each file once.
- Internal: `guard`, `ctx` and `apply` are directory modules; patch directives come from one table (`DIRECTIVES`), languages from one table (`Lang::ALL`); the tests are split by area.
- `acus patch` matches a multi-line SEARCH in a CRLF file against its LF text, writes the REPLACE with CRLF line endings, and prints `note: matched with CRLF line endings`.

### Fixed

- The guard no longer refuses or rewrites a search or read whose output goes into a pipe (`grep -l X | xargs …`, `grep X | wc -l`, `cat f | python3 …`), is redirected to a file, or is `grep -q`: it runs as written. A build piped into `grep -q`, or into a filter and then another command, runs as written too.
- The guard no longer mistakes a pattern in double quotes for its text when it holds `\`, `$` or a quote: such calls are not converted, and a `'` inside `"…"` is no longer dropped.
- The guard's rewrite of `grep` and `rg` into `acus find` keeps `-c`, `-l`, `-o`, `-v`, `-w`, `-i`, `-F`, `-m`, `-t`, `-g` and `--hidden`, and refuses a search with a flag it cannot reproduce exactly (such as `-P` or `-z`) instead of dropping it: a `grep -c` had been rewritten into the matching lines. `sed -n` ranges that are reversed or start at 0 are refused too.

## [0.13.0]

### Added

- `acus find PAT -` searches standard input.
- `acus skill --full` prints the whole skill.

### Changed

- `acus skill`, which the SessionStart hook runs, prints a short core (routing table and patch skeleton, under 200 words) instead of the full skill.
- The guard rewrites refused segments of compound commands in place when each has an exact acus equivalent, including commands with heredocs, segments ending in `2>/dev/null` or `2>&1`, and `acus ctx … | head -N`/`tail -N` (now `--max-output`/`--tail`). A segment without an exact equivalent still refuses the whole command.
- `acus find` and `acus show` with several paths warn about missing ones and go on with the rest; only when none exists is it an error.
- `acus patch` skips a SEARCH/REPLACE block whose SEARCH equals REPLACE, after checking it matches once, and prints a `note:`. A patch of only such blocks is still an error.
- `acus find` accepts repeated `-A`/`-B`/`-C`; the last wins.
- The skill says that `+` prefixes only Replace Symbol, Insert Before/After and Add File lines.

## [0.12.0]

### Added

- `acus skill --install` takes `--agent claude|codex|all` (default `claude`, which writes only `~/.claude/skills/acus/`); `acus update` reinstalls the skill for the agents that already have it.

### Changed

- `acus patch` edits text with SEARCH/REPLACE blocks under `*** Update File:`, with the semantics of Claude's Edit tool: the old text is a substring (part of a line or several lines) that must occur exactly once in the file. With no match the error shows the nearest lines; with several it lists their line numbers. Blocks of one file and files of one patch apply all or nothing. If the text is not found as written, acus also accepts it with `acus show` line-number prefixes stripped, or ignoring trailing whitespace, and prints a `note:`.
- The skill, the README and `acus patch --help` teach SEARCH/REPLACE as the one way to edit text; `*** Replace All:` is unchanged.

### Removed

- `@@` hunks with `-`/`+`/context lines in `*** Update File:`, and the `@@ anchor` line that could narrow a block. The 0.11.0 hunk fallbacks (split hunks, partial-line matches, tolerant whitespace matching) are removed too. A patch using hunk lines fails with an error that shows the SEARCH/REPLACE form. The `*** End of File` marker is gone with them.

## [0.11.0]

### Added

- `acus patch` falls back to two more matches after exact and whitespace-tolerant matching fail, and prints a `note:` for each: a hunk whose lines are not adjacent in the file is split between its `-`/`+` groups and applied as separate parts when every part matches once, in order; and a hunk of k `-` lines followed by k `+` lines whose `-` texts each occur once inside a line replaces that text in place.
- Paths starting with `~` are expanded to the home directory in every command's path arguments, in `acus run` lines and in patch file paths.

### Changed

- `acus guard` rewrites a Bash command instead of refusing it when every offending segment has an exact acus replacement: reads (`cat`, `head -n`, `sed -n`, `grep`, `rg`) run as `acus show`/`acus find` with `permissionDecision: allow`; build pipes (`CMD | tail/head/grep`) run as `acus ctx` and go through the normal permission flow. The agent is told what ran through `additionalContext`. Codex hook calls keep the refusals. `acus usage --guard` counts rewrites separately.
- The skill leads with an "Instead of … run" table and adds batching advice and hunk rules.

## [0.10.0]

### Added

- `acus usage --agents`: one row per subagent role (from `agentType` in the subagent's meta file, else the parent's Agent call; top-level sessions are `main`) with spawns, models, median requests and first-request context per spawn, weighted cost, share and median cost per spawn. The default JSON report gains an `agents` key.

## [0.9.0]

### Added

- `acus patch` accepts `*** Insert Before: PATH#Symbol` and `*** Insert After: PATH#Symbol` (also `PATH:N`), followed by `+` lines. Before inserts above the symbol's doc comments and attributes.
- `acus patch` accepts `*** Copy File: SRC` with `*** To: DST` to copy a file. The copy fails if DST exists, and later hunks in the same patch may update DST.
- A `context not found` error from `acus patch` ends with `nearest: path:A-B` and up to 8 lines of the most similar region, so the retry needs no search.
- `acus find` accepts `-c`/`--count` (per-file counts plus a total), `-o`/`--only-matching`, `-v`/`--invert-match`, `-m N`/`--max-count N` (per file; `--max-hits` stays the global cap), `-E` (a no-op), and `-P` (look-around and backreferences get a hint). `--include`, `--exclude` and `--exclude-dir` are mapped onto `-g`. All of them work inside `acus run` too. A grep-style `\|` is read as alternation, with a note on stderr, unless `-F`, `-E` or `-P` is given or the pattern already uses `|`.
- `acus show path:A,B` is the same as `path:A-B`.
- `acus ctx --tail N` keeps the last N lines plus every failure block, and `--grep RE` keeps the matching lines. The code they reference is computed from what is shown, and the full log is saved when lines were dropped.
- `acus guard` rule `ctx-pipe` refuses `acus ctx '…' | tail/head/grep` with the matching flag.

### Changed

- `acus patch` re-indents `+` lines when a hunk matched only after ignoring whitespace and indentation, and prints `note: tolerant match …`.
- `acus guard` build-pipe refusals give the exact rewrite: `cargo test -q | tail -n 40` becomes `acus ctx 'cargo test -q' --tail 40`, `head -n N` becomes `--max-output N`, and `grep PAT` or `Select-String` becomes `--grep`.
- `acus guard` no longer refuses `cat`, `head`, `tail`, `sed -n` or `Get-Content` reads, or Read tool calls, of files outside the session's repository.
- A trailing `/` in an exclude glob (`-g '!node_modules/'`) now works.

## [0.8.0]

### Added

- `acus guard` names the refused part of a compound command: the reason quotes the segment, says that no part of the command ran, and shows the acus command to run in its place (`acus find` with the grep flags carried over, `acus show path:A-B` for `head`/`sed -n`/`Get-Content -TotalCount`, `acus patch` with `*** Replace All: FILES` for `sed -i`), so the retry is one step.
- `acus guard` on Windows and PowerShell: `findstr` (cmd.exe and PowerShell, `/s /i /n /c:`), `type` and `more` reads, `grep.exe`-style and backslash command paths, `Get-ChildItem … | Select-String` pipelines (`gci`, `ls`, `dir`), `ls -r` and any `-Recurse` abbreviation as a recursive listing, `-creplace`/`-ireplace` and `.Replace()` edits written with `sc`, `Out-File`, `>` or `WriteAllText`, `ReadAllText` reads of source files, comma-separated `Get-Content a.rs,b.rs`, and `-Wait` followed like `tail -f`.
- `acus find` accepts `-r`, `-R` and `-H` as no-ops, like `-n`. Other grep and rg flags it lacks (`-c`, `-v`, `-o`, `-x`, `-m`, `--include`, `--exclude`) fail as before, now with a hint at the nearest `acus find` equivalent and `acus find --help`, also inside `acus run`.
- `acus patch --help` documents the patch format, including `*** Replace All: PATH [PATH...]` with its literal and regex blocks. `skill/SKILL.md` and the README describe it too.

### Changed

- `acus guard` no longer refuses `cat`, `head`, `tail`, `type` or `Get-Content` of `.json`, `.toml`, `.yaml` and `.yml` files, which agents read whole on purpose (the Read tool already leaves them alone). `sed -i` on them is still refused.
- `acus guard` no longer refuses `grep`, `rg`, `findstr` or `Select-String` on plain files that are not source (`.log`, `.txt`, `.csv`, data formats, `*.log` globs) or on stdin (`grep -c x <<< "$v"`, `grep -l x <(cmd)`). A directory, a glob, a variable, no operand with `rg`, `-r`, or a source file still counts as a code search.
- `acus guard` treats `cat a.rs >> all.txt` and `cat a.rs b.rs > all.txt` as copies, as before, but `2>&1` and `2>/dev/null` no longer make `cat a.rs 2>&1` look like one.
- `acus guard` also refuses `find … -exec grep` and `grep` inside `env`, `uv run` and `xargs` wrappers by their real command name.
- `acus patch` errors for a `-` or SEARCH line that holds only part of a line point at `*** Replace All: PATH` with a SEARCH or REGEX block in every case (before, only some). An unknown `***` directive lists every accepted form with its arguments and suggests the right one for a near miss (`*** Replace all:`, `*** Replace All:src`); a `<<<<<<< REGEX` block under `Update File` says it belongs under `Replace All`.

### Fixed

- `acus guard` parsed an escaped quote inside double quotes as the end of the string, which hid the commands after it; in PowerShell, backslash is a path character and the backtick the escape, so `ls src\; Select-String x a.rs` is two commands.

## [0.7.1]

### Changed

- `acus guard` also hints at edit scripts written to a file with `cat > x.py <<EOF` or `tee x.rb <<EOF` (`.py`, `.js`, `.mjs`, `.cjs`, `.rb`), not only at `python - <<EOF`. Writing a script file that does not rewrite a source file stays unhinted.

## [0.7.0]

### Added

- `acus log [REV] [PATH...] [-n N]`: one line per commit with date, author and changed lines, in agent, JSON and `run` output.
- `acus guard` hints at `acus diff` for plain `git status` and `git diff`, at `acus log` for `git log`, and at `acus diff REV^..REV` for `git show`, in Bash and PowerShell. Calls already compacted by a flag and `git show REV:path` pass without a hint.

## [0.6.1]

### Fixed

- Empty diffs now exit successfully; empty `find` and `diff` JSON results, including entries in `run --json`, emit `null`.

## [0.6.0]

### Added

- `acus update` replaces the binary in place with the latest GitHub release when it is newer, verified against the release's SHA-256, and reinstalls the skill; `--check` only reports, `--force` reinstalls. On by default as the `cmd-update` feature; it only goes online when called.

## [0.5.0]

### Added

- `acus guard` handles the Grep tool (refused with the equivalent `acus find`; counts and multiline searches pass), the Glob tool (a hint at `acus outline`) and the PowerShell tool on Windows (`Select-String`, `Get-Content`, builds piped into `Select-Object`, `-replace … | Set-Content`).
- `acus guard` logs every decision next to the config file, including calls run through the escape; `acus usage --guard` counts them per rule and lists the escaped calls.
- A trailing `# acus-skip` comment runs a refused shell command anyway, in Bash and PowerShell.
- `acus ctx` without a command runs `[ctx] command` or the project's tests, detected from Cargo.toml, Package.swift, go.mod, package.json (npm, pnpm, yarn or bun) or pytest files.
- `acus map [DIR]`: directory tree within a token budget. The largest directories open first, tests and docs last; single-child chains and single-file directories are rolled up; manifests tag project roots; small directories show their files' top-level symbols. `acus guard` hints at it for `tree`, `ls -R`, unfiltered `find` and `Get-ChildItem -Recurse`.
- `acus skill --install --hooks` registers the SessionStart and PreToolUse hooks in `~/.claude/settings.json`, keeping other settings and a backup.

### Changed

- `acus ctx` only points to the full log when output was cut or the command failed.
- `--json` output keeps keys in their natural order instead of sorting them.
- CI also runs on macOS.

### Fixed

- `acus ctx` on Windows passes the command to `cmd` verbatim, so quoted paths work.

## [0.4.0]

### Added

- `acus guard` refuses builds and tests (cargo, swift, go, npm/pnpm/yarn/bun, tsc, pytest, xcodebuild and others) piped into `tail`, `head` or `grep`, and suggests `acus ctx` with the same command.
- `acus guard` handles the Read tool: a Read without `offset`/`limit` of a source or Markdown file over 300 lines is refused with the file's outline. Add `Read` to the hook matcher (`"Bash|Read"`).
- `acus ctx` saves the full output to a temp file when it cuts or drops lines, and prints the path, so more of the output can be read without running the command again.

## [0.3.1]

### Added

- `acus guard` recognises Python, Node and Ruby scripts (heredoc, `-c`, `-e`) that read a source file, replace text and write it back. They still run, but the agent gets a hint to use `acus patch` next time.

## [0.3.0]

### Added

- `acus guard`, a Claude Code PreToolUse hook for Bash. It refuses `grep`/`rg` searches, `cat`/`head`/`tail`/`sed -n` reads of source files and `sed -i`/`perl -i` edits, and names the acus command to use instead. Pipe filters such as `git log | grep fix`, heredoc bodies and commands prefixed with `command ` pass.

## [0.2.0]

First release with prebuilt binaries for macOS, Windows and Linux.

### Added

- `acus skill` prints the bundled agent skill for a SessionStart hook; `acus skill --install` writes it to `~/.claude/skills/acus/` and `~/.agents/skills/acus/`.
- `install.sh` and `install.ps1` install the latest release and the skill.
- `find`: `-w`, `-l`, `-t TYPE`, `-u` and `-n`; long lines are clipped around the match.
- `patch`: `--fmt`, `Class.method` addresses, `Replace All` over directories and globs, better near-miss hints.
- `outline`/`show`: nested config keys, Markdown setext headings, Swift initialisers, decorators and doc comments belong to their symbol.
- `ctx` groups references per symbol and drops library frames; `usage --tools`.

### Changed

- `decide` warns and exits 2 without calling the API when no API key is set.
- `diff` compares unstaged changes against the index.
- `run` keeps going after a line that fails to parse.

### Fixed

- `find` no longer adds the regex hint to errors that are not regex errors, such as a missing path.
- `acus … | head` ends quietly instead of panicking on a closed pipe.

## [0.1.0]

Initial version: `find`, `outline`, `show`, `patch`, `ctx`, `diff`, `run`, `usage` and `decide`.

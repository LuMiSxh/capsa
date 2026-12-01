# script

## Contents

- [Overview](#overview)
- [Cookbook](#cookbook)
- [Surface](#surface)
- [Shell calls](#shell-calls)
- [Results and errors](#results-and-errors)
- [Parallel calls and output](#parallel-calls-and-output)
- [Permissions](#permissions)
- [Saved scripts](#saved-scripts)
- [Batch](#batch)
- [Common mistakes](#common-mistakes)

## Overview

`acus script` runs a JavaScript program as the body of an async function, so `await` and `return`
work at the top level. Use one script for 2+ calls you can plan before seeing results; await an
earlier result in the code. Keep a step that needs your judgement as its own call.

- `` $`cmd` `` runs one shell command; it is the only shell path in a script
  ([Shell calls](#shell-calls)).
- `read`, `write`, `edit` and `fetch` replace Claude's Read, Write, Edit and WebFetch under the same
  permission rules. `$` obeys the `Bash(...)` rules and the acus guard.
- `--check` parses the program and stops; nothing runs and nothing changes.
- The `$` here is acus's, not the Code Mode REPL's: it has `.code` (also `.exitCode`), `.text()` and
  `.nothrow()`, and no `.quiet()` or `.timeout()`.
- `run()` and MCP imports were removed; `$` takes no options, while the CLI `acus run` keeps its
  flags. See [Common mistakes](#common-mistakes).

## Cookbook

Change the paths and patterns; keep the `await`.

```js
const hits = await find("fn parse", { block: true, maxHits: 20 });
return await show(hits.head(3).map((h) => `${h.path}:${h.start}-${h.end}`));

await edit("src/lib.rs", "fn old() {}", "fn new() {}");
return await $`cargo test -p app`.nothrow().text();
```

A recipe that keeps its use belongs in a saved script ([Saved scripts](#saved-scripts)). `readJson`
obeys the same Read rules as `read`, and `parse.csv` takes `{delimiter, header}`, `header` default
`true`.

## Surface

The program is JavaScript; these are TypeScript-style shapes. An options object is the last
argument: a camelCase key is the command's long flag (`ignoreCase` is --ignore-case), one letter is
a short flag, `true` is a bare flag, an array repeats it, and `paths` adds paths. `acus help` lists
every flag.

```ts
type Run = { kind: "run"; ok: boolean; code: number; text: string; failures?: unknown[] };
type Shell = PromiseLike<Run> & { text(): Promise<string>; nothrow(): Shell };

find(pattern, o?)            // block: views; filesWithMatches or count: files
show(...addresses), outline(paths), files(paths?, o?: {glob, lines})
follow(address, o?: {down}), blame(address), diff(rev?, o?: {patch, paths}), log(o?: {n})
patch(text, o?: {check, diff, run}) / patch([{path, old, new, all}]),
write(path, text), edit(path, old, new, o?: {all})
$`cmd ${x}`: Shell
read(path, o?: {offset, limit, numbered}), readJson(path), stat(path), exists(path), env(name)
fetch(url, o?: {grep, head}), textDiff(old, new, o?: {context}), parse.{toml,yaml,csv}(text[, o])
sleep(ms), retry(fn, o?: {times, delayMs}), all(calls), print(...values)
```

## Shell calls

`` $`cmd` `` joins the template parts and the quoted values, then runs the command through acus's
command path with the `acus run` defaults: the guard, the `Bash(...)` rules, the 120 s deadline,
the noise filter and the output cap apply. The template text is shell syntax; only the interpolated
values are data.

```js
const out = await $`cargo test`.nothrow().text();
const found = (await $`test -f ${"src/a b.rs"}`.nothrow()).ok;
```

- Zero, one or many `${value}`: each fills one argument. A string is single-quoted for `sh`, and
  each `'` in it is written `'\''`; numbers and booleans are stringified and quoted the same way.
  Spaces, `;`, `$`, backticks and quotes stay inside the one word. A `null`, `undefined`, object or
  array throws a `TypeError`. With no interpolation the command is the template text unchanged.
- A nonzero exit rejects the tag with an `Error` carrying `.code` (also `.exitCode`), `.text`, `.stderr` (the merged
  output) and `.result`; its hint names `.nothrow()`. `.nothrow()` resolves with the result instead,
  `{kind: "run", ok: false, code, text}`; `.exitCode` reads the same as `.code`. `.text()` resolves to the command's text, also after
  `.nothrow()`, and lives on the call handle before the `await`. A guard refusal or another host
  error still throws with `.nothrow()`.
- `$` takes no `tail`, `grep`, `drop`, `timeout` or `json` options; run the CLI `acus run`
  for those.
- On Windows commands run under `cmd /S /C`, where single quotes do not quote, so a template with
  interpolation is refused; pass the value inside the template text instead. `$` is global, so a
  saved script module can use it.

## Results and errors

- `print` values come first, then the result. Strings print as they are, command results as the text
  of their command, anything else as compact JSON. Without `return` or `print` anywhere in the
  program, its last expression is the result: naming either word turns that off.
- A `hits`, `views`, `files`, `outline`, `follow`, `diff`, `log`, `blame` or `run` result prints as
  its command would. A plain array or object prints as compact JSON: print each result to get text.
- `--json` prints `{prints, unawaited, result}` whole and is not capped.
- A failed call throws an `Error` with `.message`, `.hint`, `.call` and `.args`. Catch it, or let it
  end the script: the output names the program line, `error: line N: ...`, with its `hint:`.
- `all([...])` turns each failure into `{ok: false, error, hint, call}` and keeps the other results.
- A failed script still prints what it printed and the calls that finished unawaited, then exits 2
  (0 a result, 1 empty, 2 an error).
- Use `read`, `show` or `find` for files; `show('f:1-20')` replaces a shell read.

## Parallel calls and output

Every function returns a promise and starts at once, so `await Promise.all([find(a), find(b),
$`cargo test`.nothrow()])` runs them together, up to 8 at a time; `$` handles are thenables, so
`all()` accepts them too, and calls you do not await still finish. `patch`, `write` and `edit` are
exclusive: each waits for every call started before it and holds back the calls after it.
Identical read-only calls (`find`, `show`, `outline`, `files`, `follow`, `diff`, `log`, `blame`,
`read`, `stat`, `exists`) in one run return the first result. Any write or `$` clears that memo;
`$`, `fetch`, `sleep` and `env` are never memoized. The 120 s deadline drops calls that have not
started and kills each `$` command; output is capped at 400 lines and 24000 bytes
(`--max-output N` or `[script.output]`), and the return value keeps half the budget.

## Permissions

A script obeys the deny and ask rules of Claude Code's settings: managed, user, project and local.
The mode comes from the hooks `acus self setup` installs; an unknown mode behaves as if there were
none. A call a rule denies or asks about is refused with a hint, because a script cannot prompt:
`a script cannot prompt; run it as its own tool call so Claude Code asks, or remove the rule`. Deny
and ask apply in every mode, `bypassPermissions` included.

| Mode                              | `$`, `write`/`edit`/`patch`                                                             | `fetch`                      | `read`, `find`, `show` |
| --------------------------------- | --------------------------------------------------------------------------------------- | ---------------------------- | ---------------------- |
| `plan`                            | refused: `refused in plan mode`                                                         | goes                         | goes                   |
| `dontAsk`                         | goes only with an allow rule                                                            | goes only with an allow rule | goes                   |
| `default`, `auto`, `acceptEdits`  | goes; `strict` makes it `dontAsk`, except `acceptEdits` allows edits in the working dir | same                         | goes                   |
| `bypassPermissions`, mode unknown | goes (`strict` has no effect)                                                           | goes                         | goes                   |

An edit of `.git/` or a settings file Claude Code reads needs an allow rule in every mode but
`bypassPermissions` and an unknown mode. A compound `$` command needs an allow rule for every
subcommand. In `plan`, every `$` is refused, also a read-only one.

| Rule                      | Applies to                                                                                                                                                       |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `Bash(...)`               | `$` and `run` lines of a batch; sees through shell keywords, `{ }`, `!`, `( )` and `bash -c`/`sh -c`/`eval` bodies, not `xargs`/`exec`/`find -exec`              |
| `Read(...)`               | `read`, `stat`, `exists`, and the explicit path of `show`, `outline`, `blame`, `follow` or `find`; outside the repository and `additionalDirectories` is refused |
| `Edit(...)`, `Write(...)` | `write`, `edit`, `patch`                                                                                                                                         |
| `WebFetch(domain:...)`    | `fetch`, checked at every redirect hop                                                                                                                           |

A directory-wide `find`, `files` or `diff` does not filter denied files. String-form `patch()`
refuses paths outside the repository. `fetch` reads an http or https page as markdown; `[script]
fetch_deny` lists hosts it refuses, and `[commands] disabled = ["fetch"]` turns it off. No script
function searches the web; call a search CLI with `$`.

## Saved scripts

A script you will run again is an ES module. `$` is global, so a saved module can use it too:

```bash
acus script save fix-imports --note 'first version' <<'JS'
export const description = 'Lists files that import a module';
export const params = {module: 'module path to look for'};
export default async function (args) {
  return await find(`from '${args.module}'`, {filesWithMatches: true});
}
JS
acus script fix-imports module=./util
```

| Task                                       | Command                                                                 |
| ------------------------------------------ | ----------------------------------------------------------------------- |
| Save a version (`--global` for every repo) | `acus script save NAME --note TEXT`                                     |
| Run the latest, or version 2               | `acus script NAME key=value…`, `acus script NAME@2 …`                   |
| List, read, see the history                | `acus script list`, `acus script show NAME[@V]`, `acus script log NAME` |

- `args` holds the `key=value` words as strings; a repeated key makes an array. `acus script
--check` parses a long script first; `save` also checks it and refuses a module without
  `description`, `params` and a default function. Names use `a-z0-9-`; `save`, `list`, `show` and
  `log` are taken.
- Versions are immutable; `--note` is required and becomes the changelog line. Repo scripts live in
  `.acus/scripts/`, global ones beside the config file. Import another with
  `import f from "repo:name@2"` or `"user:name"`; relative and bare imports are refused. A repo
  with saved scripts starts its sessions with `scripts here: a, b`.

## Batch

`acus batch` runs several acus commands at once without JavaScript: stdin, one command per line,
without the `acus` prefix.

```bash
acus batch <<'EOF'
find 'fn parse' --block
show src/parser.rs:40-80
run 'cargo test' --tail 30
EOF
```

- Each line runs as its own process, in parallel, and prints under a `== command` header in line
  order. Blank lines and `#` comments are skipped; quotes work as in a shell. `--head N` caps each
  line's output (default 100 for commands that take `--head`), `--cut N` clips each line, and a
  line's own `--head` or `--full` keeps it. All output is cut at about 24000 characters.
- Refused, and the other lines still run: `patch`, `batch`, `script` and `self` lines. A `run` line
  obeys the `Bash(...)` rules and the guard, as `$` does. Exit: 0 when a line found something, 1
  when none did, 2 when a line failed. `acus run <<'EOF'` is not a batch: it takes one command.

## Common mistakes

- A patch with backticks or `${` in a JS string breaks the string: apply it with `acus patch`.
- A function without `await` returns a promise, not the result: write `await find(...)`.
- `parse.csv` and `readJson` return values: do not `JSON.parse(await read(...))`.
- `` $`cmd` `` is a template tag, not a function: write `` $`cargo test` ``, not `$("cargo test")`.
  `.text()` is on the call handle, before the `await`; the awaited `Run` carries `text` as a field,
  and a plain `$` rejects on a nonzero exit, so use `.nothrow()` when a failure is expected.
- Do not quote `${value}` yourself; the tag quotes each value as one word. `null`, `undefined`,
  objects and arrays are refused. `$` interpolation is refused on Windows (`cmd /S /C`).
- Limits: 120 s (`[script] timeout`), 256 MB of memory, 1 MB of stack. There is no filesystem,
  network or process access besides these functions; only `patch`, `write` and `edit` write.

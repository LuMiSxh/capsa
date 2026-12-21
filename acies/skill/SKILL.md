---
name: acies
description: Fast read-only code search and navigation for a repository, covering regex search, symbol outlines, file listing, repository maps and syntactic callers or callees. Use when locating code, definitions, call sites or symbols, reading a symbol or range, listing files, understanding a repository's layout, or tracing who calls a function.
---

# acies

Read-only search and navigation. This session has acies installed; use it for search and reading code instead of `rg`, `grep`, `cat`, `sed`, `head` or reading whole files. Every command exits 0 with results, 1 with nothing found and 2 with an error; a cut output names the command that shows the rest.

## Pick the command

| Task                                | Command                                      |
| ----------------------------------- | -------------------------------------------- |
| Find text or a regex                | `acies find PATTERN [PATH...]`               |
| Find a symbol definition            | `acies def NAME [PATH...]`                   |
| Read files, ranges or symbols (batch) | `acies show PATH#Symbol [PATH:START-END ...]` |
| List the symbols of a file or tree  | `acies outline [PATH...]`                    |
| List files                          | `acies files [PATH...]`                      |
| Understand a repository's layout    | `acies map [DIR]`                            |
| Find callers or callees             | `acies follow NAME\|PATH#Symbol [--down]`    |

Every address that `def`, `outline`, `map` or `follow` prints parses back into `show`.

A worked path: `acies def parse src` names the file and symbol, `acies show src/main.rs#parse src/lib.rs:1-40` reads multiple targets in one call, and `acies follow parse` (or `acies follow src/main.rs#parse`) names its callers. `rg`, `grep`, `cat`, `sed` and `head` remain for cases acies cannot express, such as piped output or non-syntax files outside the repository.

## find

Search with the enclosing symbol attached to each hit:

```sh
acies find 'fn parse' src
acies find -t rust -w 'Builder' .
acies find -F 'TODO' --hidden -u .
acies find -C 3 'unsafe' crates/acies-search
acies find 'retry' 'src/lib.rs:40-90'
```

- `-g GLOB` includes, `-g '!GLOB'` excludes; `-t TYPE` selects a language.
- `-F` literal, `-i` ignore case, `-w` whole word, `-x` whole line.
- `-A/-B/-C N` context lines, `-b` whole enclosing symbol.
- `-l` files only, `-c` counts, `-o` matched text, `-v` inverted.
- `--max-hits N` caps the total (default 50), `--last N` keeps each file's last hits.
- `-U` matches across lines; it cannot combine with `-c`, `-v`, `-b` or context.

## def

Locate symbol definitions by plain name or qualified suffix without regexes:

```sh
acies def find_hint
acies def Parser::parse src
acies def WindowKind -k enum ~/.cargo/registry/src/gpui-0.3.0
```

- Accepts `Type::method` and `Type.method` suffixes, plus `-k KIND`, `-t TYPE`, `-g GLOB`, `-u` and `--hidden`.
- Prints `PATH#Qual` addresses that pass straight into `acies show` and `acies follow`.

## show

```sh
acies show src/main.rs                     # whole file
acies show src/main.rs:40-90               # a range
acies show src/lib.rs#Parser::parse         # a symbol
acies show a.rs:10- b.rs:-20               # line 10 on; last 20 lines
acies show HEAD:src/main.rs                # a file at a git revision
```

A whole file over 400 lines prints its outline and first 60 lines; `--max-lines N` raises the per-address limit, `--full` prints everything.

## outline

```sh
acies outline src/lib.rs
acies outline src --depth 2 -k fn -k struct
acies outline Cargo.toml --depth 1
```

Top-level only for TOML, JSON and YAML unless `--depth` is given. `-k` keeps the ancestors of a matching kind.

## files and map

```sh
acies files -t rust --lines
acies map src --budget 300
```

`files` is gitignore-aware and sorted. `map` opens the largest directories first within a line budget.

## follow

```sh
acies follow find_hint                     # bare name when unique; lists candidates if ambiguous
acies follow src/lib.rs#parse              # direct callers, then their callers
acies follow src/lib.rs#parse --down -d 1 # direct callees
acies follow src/lib.rs#parse --all       # lift the edge caps
```

Calls are matched syntactically by name across Rust, Swift, TypeScript, TSX, JavaScript, Svelte, Python, Go, C#, C and Shell. Free functions and unique type/module paths resolve as sure edges; method calls with an unknown receiver (`x.launch()`) match every same-named method as `?` (never followed). Sure edges print before `?` matches.

## JSON and scripts

`--json` prints one document with `"schema": 1`; every document is stable across releases within a schema version. Use it from scripts and Code Mode:

```sh
acies find -e 'pattern' --json
acies show file.rs#Symbol --json
```

`show --json` entries are `{address, start, end, text}`. `find --json` groups hits under `files`, each with `path`, `lang` and `hits`.

## Common mistakes

| Mistake                            | Fix                                                             |
| ---------------------------------- | --------------------------------------------------------------- |
| `acies show file.rs 40 90`         | One address: `acies show file.rs:40-90`.                        |
| `-A` together with `-b`            | `-b` prints whole symbols; drop the context flags.              |
| A pattern starting with `-`        | `acies find -e '-x' PATH`.                                      |
| `\|` for alternation               | acies reads it as `                                             | `outside`-F`, and prints a note. |
| Expecting matches in ignored files | Add `-u`, and `--hidden` for dotfiles.                          |
| A symbol address misses            | Run `acies outline PATH`; the qualified name is what `#` takes. |

## More

`acies self skill --full` prints this skill; `acies self doctor` checks the install, skill and hooks.

Search with `acies find` or `acies def`, batch reads with `acies show`, trace with `acies follow`; fall back to `rg`, `grep`, `cat` or `sed` only when acies cannot express the lookup.

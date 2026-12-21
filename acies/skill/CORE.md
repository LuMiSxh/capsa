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

`--json` prints one document with `"schema": 1`; every document is stable across releases within a schema version. Use it from scripts and Code Mode:

`acies self skill --full` prints this skill; `acies self doctor` checks the install, skill and hooks.

Search with `acies find` or `acies def`, batch reads with `acies show`, trace with `acies follow`; fall back to `rg`, `grep`, `cat` or `sed` only when acies cannot express the lookup.

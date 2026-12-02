# acies

Read-only search and navigation. Every command exits 0 with results, 1 with nothing found and 2 with an error; a cut output names the command that shows the rest.

## Pick the command

| Task | Command |
| --- | --- |
| Find text or a regex | `acies find PATTERN [PATH...]` |
| Read a file, range or symbol | `acies show PATH#Symbol` or `acies show PATH:START-END` |
| List the symbols of a file or tree | `acies outline [PATH...]` |
| List files | `acies files [PATH...]` |
| Understand a repository's layout | `acies map [DIR]` |
| Find callers or callees | `acies follow PATH#Symbol [--down]` |

Every address that `outline`, `map` or `follow` prints parses back into `show`.

`--json` prints one document with `"schema": 1`; every document is stable across releases within a schema version. Use it from scripts and Code Mode:

`acies self skill --full` prints this skill; `acies self doctor` checks the install, skill and hooks.

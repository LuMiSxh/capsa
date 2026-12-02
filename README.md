<div align="center">
<img src=".github/assets/capsa.svg" width="112" height="112" alt="Capsa logo" />

# Capsa

**Tools for coding agents, in one repository.** Each active tool has its own version, tag and release; acus and vicarius are retired.

[![CI](https://img.shields.io/github/actions/workflow/status/LuMiSxh/capsa/ci.yml?branch=main&style=flat-square&labelColor=23252a&color=d9973f&label=CI)](https://github.com/LuMiSxh/capsa/actions/workflows/ci.yml)
[![Rust 1.100+](https://img.shields.io/badge/Rust-1.100%2B-d9973f?style=flat-square&labelColor=23252a)](rust-toolchain.toml)
![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-d9973f?style=flat-square&labelColor=23252a)
[![MPL-2.0 license](https://img.shields.io/badge/license-MPL--2.0-d9973f?style=flat-square&labelColor=23252a)](LICENSE)

**[acus](acus/README.md) (retired)** · [census](census/README.md) · [pons](pons/README.md) · [vicarius](vicarius/README.md) (retired)

</div>

## Tools

| Tool                   | What it does                                                           | Docs                         |
| ---------------------- | ---------------------------------------------------------------------- | ---------------------------- |
| **acus** (retired)     | Code search, outline and editing for coding agents.                    | [README](acus/README.md)     |
| **pons**               | Transparent stdio proxy between Zed and the Claude ACP adapter.        | [README](pons/README.md)     |
| **census**             | Usage, limits, budget and context awareness for Claude Code and Codex. | [README](census/README.md)   |
| **vicarius** (retired) | Routes Claude Code subagents to DeepSeek while credit lasts.           | [README](vicarius/README.md) |

acus and vicarius are retired: they stay in the repository for now and receive no new updates or releases. The active tools are pons and census.

## Install

```sh
./install.sh pons census        # active tools
./install.sh acus               # a retired tool, from its last published release
```

```powershell
.\install.ps1 pons census       # active tools
.\install.ps1 acus              # a retired tool, from its last published release
```

Each tool installs from its newest release tagged `<tool>-v<version>`; a retired tool has only its last published release. Passing `all` or no tool name installs every published tool, retired ones included. The binaries go to `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows); set `CAPSA_INSTALL_DIR` to change that. `CAPSA_INSTALL_SCOPE=system` adds the directory to the system-wide PATH instead of the user PATH. The installer runs `acus self skill --install --target all` after installing acus, which writes the skill for Claude Code and Codex; set `CAPSA_NO_SKILL=1` to skip it.

The installers send a GitHub token when one is available (`GITHUB_TOKEN`, else `gh auth token`), which lifts GitHub's rate limit for anonymous requests. None is required.

Uninstall with `./install.sh --uninstall <tool|all>` or `.\install.ps1 -Uninstall <tool|all>`. It removes each binary from the directory the installer uses, and the acus skill unless `CAPSA_NO_SKILL` is set.

Management commands about a tool itself sit under `self`: `census self update|setup|doctor|skill|config|uninstall` and `pons self update|setup|doctor|uninstall`. `census self setup` registers its hooks in Claude Code's `settings.json`, which the installers do not do. `pons self setup` installs the Claude ACP adapter. The retired tools keep their `self` commands as documented in their READMEs.

## Build from source

```sh
cargo install --path census
cargo install --path pons --profile release-unwind
```

`rust-toolchain.toml` selects the stable toolchain. pons uses the `release-unwind` profile, which keeps panics unwinding for its failsafe. The retired tools still build with the commands in their READMEs.

## Releases

Each active tool has its own version in its `Cargo.toml` and its own section in its `CHANGELOG.md`. The `release` workflow takes a `tool` and a `version`, builds the binaries and publishes the GitHub release `<tool>-v<version>` with the notes from that changelog section. It accepts only `pons` and `census`; acus and vicarius are retired and cannot be released.

## License

MPL-2.0. See [LICENSE](LICENSE).

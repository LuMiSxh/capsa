<div align="center">
<img src=".github/assets/capsa.svg" width="112" height="112" alt="Capsa logo" />

# Capsa

**Tools for coding agents, in one repository.** Each tool has its own version, tag and release.

[![CI](https://img.shields.io/github/actions/workflow/status/LuMiSxh/capsa/ci.yml?branch=main&style=flat-square&labelColor=23252a&color=d9973f&label=CI)](https://github.com/LuMiSxh/capsa/actions/workflows/ci.yml)
[![Rust 1.100+](https://img.shields.io/badge/Rust-1.100%2B-d9973f?style=flat-square&labelColor=23252a)](rust-toolchain.toml)
![Platform](https://img.shields.io/badge/platform-macOS%20%7C%20Linux%20%7C%20Windows-d9973f?style=flat-square&labelColor=23252a)
[![MPL-2.0 license](https://img.shields.io/badge/license-MPL--2.0-d9973f?style=flat-square&labelColor=23252a)](LICENSE)

**[acies](acies/README.md)** · [census](census/README.md) · [pons](pons/README.md)

</div>

## Tools

| Tool       | What it does                                                           | Docs                       |
| ---------- | ---------------------------------------------------------------------- | -------------------------- |
| **acies**  | Read-only code search, outline, map and call tracing for agents.       | [README](acies/README.md)  |
| **pons**   | Transparent stdio proxy between Zed and an ACP agent (Claude or OpenCode). | [README](pons/README.md)   |
| **census** | Usage, limits, budget and context awareness for Claude Code and Codex. | [README](census/README.md) |

## Install

```sh
./install.sh acies pons census
```

```powershell
.\install.ps1 acies pons census
```

Each tool installs from its newest release tagged `<tool>-v<version>`. Passing `all` or no tool name installs every tool. The binaries go to `~/.local/bin` (`%USERPROFILE%\.local\bin` on Windows); set `CAPSA_INSTALL_DIR` to change that. `CAPSA_INSTALL_SCOPE=system` adds the directory to the system-wide PATH instead of the user PATH. The installer runs `acies self skill --install --target all` after installing acies, which writes the skill for Claude Code, Codex and opencode; set `CAPSA_NO_SKILL=1` to skip it.

The installers send a GitHub token when one is available (`GITHUB_TOKEN`, else `gh auth token`), which lifts GitHub's rate limit for anonymous requests. None is required.

Uninstall with `./install.sh --uninstall <tool|all>` or `.\install.ps1 -Uninstall <tool|all>`. It removes each binary from the directory the installer uses, and the tool's skill unless `CAPSA_NO_SKILL` is set. Run `acies self uninstall` for the hooks, opencode plugin and skill it installed.

Management commands about a tool itself sit under `self`: `acies self update|setup|doctor|skill|uninstall`, `census self update|setup|doctor|skill|config|uninstall` and `pons self update|setup|doctor|uninstall`. `acies self setup` and `census self setup` register hooks in Claude Code's `settings.json`, which the installers do not do. `pons self setup` installs the Claude ACP adapter.

## Build from source

```sh
cargo install --path acies/crates/acies-cli
cargo install --path census
cargo install --path pons --profile release-unwind
```

`rust-toolchain.toml` selects the stable toolchain. pons uses the `release-unwind` profile, which keeps panics unwinding for its failsafe.

## Releases

Each tool has its own version in its `Cargo.toml` and its own section in its `CHANGELOG.md`. The `release` workflow takes a `tool` and a `version`, builds the binaries and publishes the GitHub release `<tool>-v<version>` with the notes from that changelog section. It accepts `acies`, `pons` and `census`.

## License

MPL-2.0. See [LICENSE](LICENSE).

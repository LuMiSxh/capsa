# Changelog

## [Unreleased]

### Changed

- vicarius is retired: it receives no new updates or releases. The maintained tools are census and pons.

## [0.4.0]

### Added

- A provider table in `config.toml`: `[providers.<name>]` names the model prefixes, base URL,
  `key_env`, auth mode, models and `[providers.<name>.compat]` request flags. The proxy routes each
  model to the provider with the longest matching prefix and sends that provider's key as
  `x-api-key` or `Authorization: Bearer`.
- One balance refresher per provider with a `[providers.<name>.balance]` block. `vicarius status`
  and `GET /v1/models` list every route and model.
- `vicarius status` shows each provider's gate and balance in the human and JSON views, and
  `vicarius.json` gains a `providers` map beside the DeepSeek summary census reads.
- `self config` shows one row per provider with its prefixes, URL, `key_env`, auth, models, compat
  flags and balance. `self doctor` checks every provider's `key_env` and warns about an agent model
  that no provider serves.

### Changed

- `min_balance_usd` and `balance_refresh_minutes` still load when no `providers` table exists and
  move to `providers.deepseek.balance` on save. `self config set min-balance` and `balance-refresh`
  write that block.
- A request whose model matches no provider prefix still goes to Anthropic, and now logs an
  `unknown_model` line so a typo is visible; Claude model ids are expected and stay silent. A
  closed gate or a missing key refuses only its own provider and names the provider and its key
  variable.
- `vicarius hook` names the provider whose agents it advertises, so a second provider does not
  inherit the DeepSeek wording. The DeepSeek line is unchanged.

## [0.3.1]

### Fixed

- The SessionStart hook waits up to 2 seconds for the first balance check and agent sync after the
  service starts, polling every 100 ms, instead of printing nothing. A session that began just after
  a restart used to get no `vicarius:` line and never used the `-ds` agents. A service that does not
  answer, or a gate closed for another reason (no key, payment required, rejected, low balance),
  still ends the hook at once.
- The derived `-ds` agent descriptions drop the sentence "Always try worker first", which told the
  main agent to prefer the Claude worker over the DeepSeek variant.

## [0.3.0]

### Added

- `vicarius self doctor` gets an `update` line in its install group: ok with `<version> is the
  latest`, a warning with `vicarius self update` as its fix when a newer release exists, or ok with
  `could not check for updates` when GitHub does not answer within 3 seconds. The newest release is
  saved in `latest.json` in vicarius's state directory and reused for a day; `vicarius self update`
  saves it too. `CAPSA_UPDATE_CHECK=off` skips the lookup and reports the line as unchecked. Only
  `self doctor` looks, so no hook, serve or proxy start reaches the network. The check and the
  release lookup live in `capsa-core`.
- `vicarius` publishes the DeepSeek route to the capsa bulletin as `vicarius.json`: `open` and the
  last `balance_usd` (USD only), current for twice `balance_refresh_minutes`. It is written after
  each balance refresh and when a 401 or 402 closes the route, on a blocking thread so no request
  waits on the disk, which lets census read the route without a socket call. `vicarius self
  uninstall` removes the file. A failed write is logged as `bulletin.write` in `proxy.jsonl` and
  otherwise ignored.
- `vicarius self doctor --fix` rewrites an outdated SessionStart hook, such as
  `vicarius hook session-start`, to `vicarius hook`, and adds it when it is missing from an agent
  that was set up. The launchd plist, the settings `env` keys and the service are left to
  `self setup` and `self start`, each with its hint. A `fixed` section lists the repairs; JSON
  gets a `fixed` array.
- `vicarius self doctor` gets an `interop` group, printed last: the `census` line is ok with
  `installed, active` when census is on `PATH`, since it reads the DeepSeek gate and balance from
  the vicarius bulletin for its status line, and ok with `not installed, off` without it. The line
  never fails, so a missing sibling does not change the exit code.

### Changed

- The settings moved from `config.json` to `config.toml` in the vicarius config directory, in
  TOML through the shared core config module. Nothing is migrated: `vicarius self doctor` warns
  when `config.json` still exists and names `vicarius self config set` and the new file.
- `vicarius self doctor` checks `proxy.jsonl`: that it is writable, its size against the 8 MiB
  rotation limit and the age of its last entry.
- `vicarius hook` gives the whole status call at most 50 ms, down from 300 ms, so a service
  that answers slowly in small chunks no longer stretches the wait. A healthy mock endpoint
  answered in 4.3 ms median over 20 runs (debug build); a hanging one took 58 ms, against up
  to 300 ms before.

### Fixed

- `config.toml` and the derived agent files are written through a temporary file with a name
  unique to each write, so two concurrent writers no longer overwrite each other's temporary file.
- A failing write to `proxy.jsonl` prints one `vicarius: cannot write <file>` line on stderr
  instead of being dropped silently; proxying continues.

## [0.2.1]

### Changed

- `vicarius self setup`, `self uninstall` and `self doctor` share their hook handling with the
  other capsa tools. `vicarius self doctor` warns `outdated: <command>` with the command it found,
  such as `vicarius hook session-start`, and `not registered` where it said `not installed`.

## [0.2.0]

### Added

- `vicarius self config agent suspend <from>`/`--all` and `agent activate` keep or withdraw a
  derived agent without dropping its model or effort; `self config` marks it `suspended`.
- `self config agent add` warns when the model id is outside the ids vicarius knows
  (`deepseek-flash`, `deepseek-v4-pro`) and saves it anyway, so a new upstream model keeps working.

### Changed

- The SessionStart hook tells the main agent to use a healthy mix of the DeepSeek agents and their
  Claude source agents, and to report the DeepSeek cost afterwards.

### Fixed

- `self config agent add`, `remove`, `suspend` and `activate` sync the derived files at once instead
  of waiting for the service's next 60 s tick; when the service is not running, the output says the
  files are written when it starts.

## [0.1.0]

### Added

- `vicarius self config agent add` accepts `--effort keep|low|high|max`; `keep` preserves
  the source agent's effort and is the default for existing and new config entries.
- `vicarius serve` runs the local proxy in the foreground on `127.0.0.1:<port>` until SIGTERM or
  SIGINT. It routes each `/v1/messages` and `/v1/messages/count_tokens` request by the body's
  `model`: `deepseek-*` goes to DeepSeek's Anthropic API with `DEEPSEEK_API_KEY`, everything else
  to `api.anthropic.com` unchanged. Responses stream without buffering. A closed gate, a DeepSeek
  402 or a DeepSeek 401 answers HTTP 400 with `x-should-retry: false` and no upstream call. Each
  request is logged to `proxy.jsonl` in the state directory (never a secret value), and
  `GET /vicarius/status` shows the gate and the counters.
- `vicarius serve` reads the DeepSeek balance at start and every `balance_refresh_minutes` and
  opens or closes the DeepSeek route with it. A 401 or 402 from DeepSeek closes it, a later
  successful refresh reopens it, and a failed refresh keeps the gate as it was.
- `vicarius serve` keeps the derived `<agent>-ds.md` files in `$CLAUDE_CONFIG_DIR/agents` (else
  `~/.claude/agents`) in step with the gate: it re-reads `config.json` on every sync, syncs every
  60 s, removes a derived file whose source is gone, and removes all of them on SIGTERM or SIGINT.
- `POST /vicarius/refresh` runs a refresh and a sync at once. `GET /vicarius/status` adds `agents`
  (the last sync report) and `refresh` (`last_ok_at`, `last_error`, `next_at`).
- Each configured agent gets `~/.claude/agents/<from>-ds.md`, derived from its file with `name`,
  `model` and `description` changed, and `effort` changed only when explicitly configured; the
  rest is left byte for byte. A file without the vicarius marker is never overwritten or removed.
- The DeepSeek balance answer is parsed and availability is decided against the USD minimum. An
  account with only CNY is available while its balance is above zero.
- `vicarius self setup`, `start`, `stop` and `doctor` manage the launchd agent
  `io.github.lumisxh.vicarius` (macOS only). It starts through `zsh -c`, so `DEEPSEEK_API_KEY`
  comes from the login environment and never reaches the plist. The settings `env` keys are
  written only after the service's status answers and removed before the agent is booted out.
- `vicarius status` (agent text, `--human`, `--json` passes the service's bytes) and the
  hook `vicarius hook`, which reads the Claude Code hook input and prints the DeepSeek agent line
  only on `SessionStart`, when the gate is open and an agent file is ready. Under 15 ms with the
  service up or down (debug build, `/usr/bin/time`, 3 runs). `vicarius self setup` replaces a
  `vicarius hook session-start` entry from a pre-release build, and `vicarius self doctor`
  reports one as outdated.
- `vicarius self uninstall` stops the service and removes the agent, the plist and the
  SessionStart hook before it removes the binary.
- `self config set port` restarts a loaded agent on the new port and rewrites
  `ANTHROPIC_BASE_URL` once its status answers there; a port that does not answer rolls
  `config.json`, the loaded agent and the settings back to the old port. `self config set
  max-context` rewrites `CLAUDE_CODE_MAX_CONTEXT_TOKENS` when it holds the value vicarius wrote; a
  hand-set value is kept.
- Installable with `install.sh` and `install.ps1`, released by the release workflow as
  `vicarius-vX.Y.Z`.
- The proxy answers 403 to any request that carries an `Origin` header or whose `Host` is not
  `127.0.0.1:<port>` or `localhost:<port>`, on every path including `/vicarius/*`, so a web page
  cannot spend the DeepSeek key or trigger a refresh. Refusals are logged and counted in
  `counters.forbidden`.
- A balance refresh that started before a DeepSeek 402 or 401 no longer reopens the route after
  the close.
- `self start` and `self setup` refuse a hand-set `ANTHROPIC_BASE_URL` or
  `CLAUDE_CODE_MAX_CONTEXT_TOKENS` that differs from the config, before writing or launching.
- `self uninstall` off macOS runs neither `id -u` nor launchctl; it removes only the SessionStart
  hook and the matching env keys.
- A restart waits up to 5 s for launchd to unload the agent before bootstrapping it.
- Initial crate with `vicarius self config`: shows the settings, sets the port, the minimum
  balance, the refresh interval and the context window, and adds or removes the agents that get a
  DeepSeek variant. `self update` and `self uninstall` work as in the other tools.
- On the DeepSeek route, a `tool_definition` block that Claude Code puts in a message when an agent
  loads a deferred tool moves into the request's `tools` array and the block is removed, because
  DeepSeek rejects it with a 422 that ends the subagent. A tool whose name is already in `tools` is
  not added twice. Anthropic requests are forwarded unchanged.

### Fixed

- `vicarius self start` no longer reads the DeepSeek balance twice when its refresh request
  overlaps the service's own startup refresh; overlapping refreshes share one balance request
  and one `balance.refresh` log line.

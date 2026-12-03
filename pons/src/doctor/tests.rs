// SPDX-License-Identifier: MPL-2.0

use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::render::{Render, Status, emit_to};
use serde_json::json;
#[cfg(unix)]
use std::time::{Duration, Instant};

use super::*;

#[test]
fn jsonc_comments_and_trailing_commas_are_stripped_outside_strings() {
    let src = r#"{
            // line
            "a": "x // not a comment, } ",  /* block */
            "b": [1, 2,],
            "c": {"d": "q\"/*",},
        }"#;
    let v: Value = serde_json::from_str(&strip_jsonc(src)).unwrap();
    assert_eq!(v["a"], "x // not a comment, } ");
    assert_eq!(v["b"], serde_json::json!([1, 2]));
    assert_eq!(v["c"]["d"], "q\"/*");
}

#[test]
fn settings_text_yields_the_pons_servers_or_an_unparsed_marker() {
    let text = r#"{
            "agent_servers": {
                // mine
                "claude-pons": {"type": "custom", "command": "/Users/me/.cargo/bin/pons", "args": [],
                    "env": {"ANTHROPIC_MODEL": "deepseek-flash", "ANTHROPIC_CUSTOM_MODEL_OPTION": "deepseek-flash"}},
                "wrapped": {"command": "sh", "args": ["-c", "pons --log /tmp/x -- npx"]},
                "win": {"command": "C:\\bin\\PONS.exe"},
                "other": {"command": "npx", "args": ["-y", "pkg"]},
            },
        }"#;
    let Settings::Servers(found) = find_pons_servers(text) else {
        panic!("should parse");
    };
    let names: Vec<_> = found.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, vec!["claude-pons", "win", "wrapped"]);
    assert_eq!(found[0].command, "/Users/me/.cargo/bin/pons");
    assert_eq!(
        found[0].env,
        vec![
            ("ANTHROPIC_MODEL".to_owned(), "deepseek-flash".to_owned()),
            (
                "ANTHROPIC_CUSTOM_MODEL_OPTION".to_owned(),
                "deepseek-flash".to_owned()
            ),
        ]
    );
    assert_eq!(find_pons_servers("{}"), Settings::Servers(Vec::new()));
    assert_eq!(
        find_pons_servers("{ broken pons\n more"),
        Settings::Unparsed { mentions: 1 }
    );
}

fn env(platform: Platform) -> Env {
    Env {
        platform,
        path: Vec::new(),
        home: Some(PathBuf::from("/h")),
        appdata: Some(PathBuf::from("/appdata")),
        local_appdata: Some(PathBuf::from("/local")),
        pathext: Vec::new(),
    }
}

#[test]
fn settings_and_adapter_locations_per_platform() {
    assert_eq!(
        settings_path(&env(Platform::Macos)),
        Some(PathBuf::from("/h/.config/zed/settings.json"))
    );
    assert_eq!(
        settings_path(&env(Platform::Linux)),
        Some(PathBuf::from("/h/.config/zed/settings.json"))
    );
    assert_eq!(
        settings_path(&env(Platform::Windows)),
        Some(PathBuf::from("/appdata/Zed/settings.json"))
    );
    assert!(
        adapter_dir(&env(Platform::Macos))
            .unwrap()
            .starts_with("/h/Library/Application Support/Zed/external_agents")
    );
    assert!(
        adapter_dir(&env(Platform::Windows))
            .unwrap()
            .starts_with("/local/Zed/external_agents")
    );
}

#[test]
fn adapter_version_comes_from_the_manifest() {
    let read = |p: &Path| {
        p.ends_with("claude-agent-acp/package.json")
            .then(|| r#"{"name":"x","version":"0.85.1"}"#.to_owned())
    };
    assert_eq!(
        adapter_version(Path::new("/d"), &read).as_deref(),
        Some("0.85.1")
    );
    assert_eq!(adapter_version(Path::new("/d"), &|_| None), None);
}

/// One line of the JSON-lines wire log, as `capsa_core::log` writes it.
fn wire_line(dir: &str, text: &str) -> String {
    json!({"ts": 1, "level": "info", "event": "wire", "ms": 0, "dir": dir, "text": text})
        .to_string()
}

#[test]
fn summarizes_the_log() {
    let cancel = r#"{"jsonrpc":"2.0","method":"session/cancel","params":{}}"#;
    let log = [
        wire_line("client->agent", cancel),
        wire_line("pons", "message sent while subagents run: dropped the held session/cancel for s1 (108ms before prompt 2); steered"),
        wire_line("client->agent", cancel),
        wire_line("pons", "stop escape: forwarding repeated session/cancel for s1 (1 subagent(s) in flight)"),
        wire_line("client->agent", cancel),
        wire_line("pons", "background subagent A launched, card kept open"),
        wire_line("pons", "background subagent B launched, card kept open"),
        wire_line("pons", "background subagent A finished (task-notification)"),
        wire_line("pons", "dropped a task-notification user message (10 chars)"),
        wire_line("pons", "fail-safe: rules failed (x), forwarded the line unchanged (1 in a row for s1)"),
        wire_line("agent->client", "session/update session=s1 kind=agent_message_chunk textLen=1"),
        wire_line("pons", "exiting: error: agent exited (boom)"),
        "not a log line".to_owned(),
    ]
    .join("\n");
    let s = summarize_log(&log);
    assert_eq!(s.lines, 12);
    assert!(!s.legacy_text);
    assert_eq!(s.cancels_seen, 3);
    assert_eq!(s.cancels_dropped, 2);
    assert_eq!(s.cancels_forwarded(), 1);
    assert_eq!(s.stop_escapes, 1);
    assert_eq!(s.subagents_tracked, 2);
    assert_eq!(s.subagents_finished, 1);
    assert_eq!(s.fail_safe_events, 1);
    assert_eq!(s.notifications_dropped, 1);
    assert!(!s.stepped_aside);
    assert_eq!(
        s.last_exit.as_deref(),
        Some("exiting: error: agent exited (boom)")
    );
    // Eight notes in the log, the last five kept in order.
    assert_eq!(s.notes_total, 8);
    assert_eq!(s.last_notes.len(), 5);
    assert!(s.last_notes[0].contains("subagent B launched"));
    assert!(s.last_notes[4].starts_with("exiting: error"));

    // A meta-level wire line still counts as a cancel.
    let s = summarize_log(&wire_line("client->agent", "method=session/cancel"));
    assert_eq!(s.cancels_seen, 1);

    // Exits and provisional finishes are counted too.
    let s = summarize_log(
        &[
            wire_line("pons", "background subagent A finished (idle, provisional)"),
            wire_line("pons", "background subagent A finished (prompt response)"),
            wire_line("pons", "exiting: client closed stdin"),
        ]
        .join("\n"),
    );
    assert_eq!((s.subagents_finished, s.subagents_provisional), (2, 1));
    assert_eq!(s.last_exit.as_deref(), Some("exiting: client closed stdin"));

    let s = summarize_log("1.000 pons fail-safe: rules failed\n");
    assert!(s.legacy_text);
    assert_eq!(s.lines, 0);
    assert!(!summarize_log("").legacy_text);
}

/// Executables the launcher can find, nothing else.
struct Files(Vec<PathBuf>);

impl Fs for Files {
    fn is_executable(&self, path: &Path) -> bool {
        self.0.iter().any(|f| f == path)
    }
    fn is_dir(&self, _: &Path) -> bool {
        false
    }
    fn subdirs(&self, _: &Path) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// Builds the report for auto-detection with `files` executable and `path` as PATH.
fn detect_report(files: &[&str], path: &[&str]) -> Report {
    let mut env = env(Platform::Linux);
    env.path = path.iter().map(PathBuf::from).collect();
    let inputs = Inputs {
        env,
        agent_cmd: Vec::new(),
        log: None,
        all_notes: false,
        model: ModelEnv::default(),
    };
    let fs = Files(files.iter().map(PathBuf::from).collect());
    gather(&inputs, &fs, &|_| None, &NoSys)
}

#[test]
fn the_adapter_check_reports_missing_and_ready_launchers() {
    let check = |files: &[&str]| detect_report(files, &["/bin"]).adapter;
    let none = check(&[]);
    assert_eq!(none.status, "fail");
    assert_eq!(
        none.hint.as_deref(),
        Some(format!("install Node.js, then run: npm install -g {PACKAGE}").as_str())
    );
    assert_eq!(
        check(&["/bin/npm"]).hint.as_deref(),
        Some(format!("npm install -g {PACKAGE}").as_str())
    );
    assert_eq!(
        check(&["/bin/npm", "/bin/bun"]).hint.as_deref(),
        Some(format!("bun add -g {PACKAGE}").as_str())
    );
    // pnpm on PATH is itself a runner (`pnpm dlx`), so the adapter is ok;
    // the preference is checked on the hint directly.
    let mut on_bin = env(Platform::Linux);
    on_bin.path = vec![PathBuf::from("/bin")];
    let all = Files(
        ["/bin/npm", "/bin/bun", "/bin/pnpm"]
            .into_iter()
            .map(PathBuf::from)
            .collect(),
    );
    assert_eq!(
        install_hint(&on_bin, &all, &NoSys),
        format!("pnpm add -g {PACKAGE}")
    );
    assert_eq!(check(&["/bin/pnpm"]).status, "ok");

    // Ready through the binary itself, or through a runner.
    let binary = detect_report(&["/bin/claude-agent-acp"], &["/bin"]).adapter;
    assert_eq!(binary.status, "ok");
    let adapter = Path::new("/bin").join("claude-agent-acp");
    assert!(
        binary
            .detail
            .contains(&format!("{} (version unknown)", adapter.display())),
        "{}",
        binary.detail
    );
    assert_eq!(binary.hint, None);
    let fetched = detect_report(&["/bin/npx"], &["/bin"]).adapter;
    assert_eq!(fetched.status, "ok");
    assert!(fetched.detail.contains("through npx"), "{}", fetched.detail);

    // OpenCode present, Claude adapter missing: pons falls back to it, and the
    // adapter line warns rather than failing.
    let report = detect_report(&["/bin/opencode"], &["/bin"]);
    assert!(report.would_run.is_ok(), "{:?}", report.would_run);
    let opencode = report.adapter;
    assert_eq!(opencode.status, "warn");
    let opencode_path = Path::new("/bin").join("opencode");
    assert!(
        opencode
            .detail
            .contains(&format!("OpenCode is at {}", opencode_path.display())),
        "{}",
        opencode.detail
    );
    assert!(
        opencode.detail.contains("--harness opencode"),
        "{}",
        opencode.detail
    );
    assert!(opencode.hint.is_some());
}

/// Answers the same global bin directory for every manager.
struct BinSys(PathBuf);

impl Sys for BinSys {
    fn global_bin_dir(&self, _: capsa_core::pkg::Manager) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

#[test]
fn the_install_hint_names_the_global_bin_dir_only_when_it_is_off_the_path() {
    let fs = Files(["/bin/pnpm"].into_iter().map(PathBuf::from).collect());
    let sys = BinSys(PathBuf::from("/g/bin"));
    let mut off = env(Platform::Linux);
    off.path = vec![PathBuf::from("/bin")];
    assert_eq!(
        install_hint(&off, &fs, &sys),
        format!("pnpm add -g {PACKAGE}, then put /g/bin on PATH")
    );
    let mut on = env(Platform::Linux);
    on.path = vec![PathBuf::from("/bin"), PathBuf::from("/g/bin")];
    assert_eq!(
        install_hint(&on, &fs, &sys),
        format!("pnpm add -g {PACKAGE}")
    );
}

#[test]
fn explicit_commands_skip_the_check_and_text_and_json_show_it() {
    let explicit = adapter_check(true, None, None, None, String::new);
    assert_eq!(explicit.status, "ok");
    assert_eq!(explicit.hint, None);
    let view = View::new(detect_report(&[], &["/bin"]));
    let plain = text(&view, false);
    assert!(plain.contains("claude-agent-acp adapter"), "{plain}");
    assert!(
        plain.contains(&format!(
            "install Node.js, then run: npm install -g {PACKAGE}"
        )),
        "{plain}"
    );
    assert!(!plain.contains('\x1b'));
    assert!(text(&view, true).contains('\x1b'));
    assert!(matches!(view.outcome(), Outcome::Empty));
    let v: Value = serde_json::from_str(&json_of(&view)).unwrap();
    assert_eq!(v["tool"], "pons");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["ok"], false);
    assert_eq!(v["groups"][0]["name"], "launcher");
    assert_eq!(v["groups"][0]["checks"][1]["status"], "fail");
    assert!(
        v["groups"][0]["checks"][1]["detail"]
            .as_str()
            .is_some_and(|d| d.starts_with("not found"))
    );
    assert_eq!(
        v["groups"][0]["checks"][1]["hint"],
        format!("install Node.js, then run: npm install -g {PACKAGE}")
    );
}

#[test]
fn the_report_is_ascii_and_survives_missing_everything() {
    struct NoFs;
    impl Fs for NoFs {
        fn is_executable(&self, _: &Path) -> bool {
            false
        }
        fn is_dir(&self, _: &Path) -> bool {
            false
        }
        fn subdirs(&self, _: &Path) -> Vec<PathBuf> {
            Vec::new()
        }
    }
    let inputs = Inputs {
        env: env(Platform::Macos),
        agent_cmd: Vec::new(),
        log: Some(PathBuf::from("/nope.log")),
        all_notes: false,
        model: ModelEnv::default(),
    };
    let view = View::new(gather(&inputs, &NoFs, &|_| None, &NoSys));
    let plain = text(&view, false);
    assert!(plain.is_ascii(), "{plain}");
    assert!(plain.contains("nothing would run"));
    assert!(plain.contains("not found or unreadable"));
    assert!(plain.contains(concat!("pons ", env!("CARGO_PKG_VERSION"))));
    assert!(plain.contains("no running pons proxy found"));
    let json = json_of(&view);
    assert!(json.is_ascii());
    let v: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["tool"], "pons");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(v["groups"][0]["checks"][0]["name"], "would run");
    assert_eq!(v["groups"][0]["checks"][0]["status"], "fail");
    let groups = v["groups"].as_array().unwrap();
    let interop = groups.last().unwrap();
    assert_eq!(interop["name"], "interop");
    assert_eq!(interop["checks"][0]["name"], "census");
    assert!(
        interop["checks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["status"] == "ok")
    );
}

/// Answers the npm registry and `claude --version`, and nothing else.
struct Machine {
    latest: Option<&'static str>,
    claude: Option<&'static str>,
}

impl Sys for Machine {
    fn latest_version(&self, _: &str) -> Option<String> {
        self.latest.map(str::to_owned)
    }
    fn claude_version(&self, _: &Path) -> Option<String> {
        self.claude.map(str::to_owned)
    }
}

/// Gathers the freshness facts for `files` executable on `/bin`, with the adapter 0.85.1 and the
/// Claude Code 2.1.286 bundled in its SDK.
fn freshness_of(files: &[&str], machine: &Machine) -> Freshness {
    let mut env = env(Platform::Linux);
    env.path = vec![PathBuf::from("/bin")];
    let inputs = Inputs {
        env,
        agent_cmd: Vec::new(),
        log: None,
        all_notes: false,
        model: ModelEnv::default(),
    };
    let fs = Files(files.iter().map(PathBuf::from).collect());
    let read = |p: &Path| {
        if p == Path::new("/bin/package.json") {
            Some(format!(r#"{{"name":"{PACKAGE}","version":"0.85.1"}}"#))
        } else if p == Path::new("/bin/node_modules/@anthropic-ai/claude-agent-sdk/package.json") {
            Some(
                r#"{"name":"@anthropic-ai/claude-agent-sdk","claudeCodeVersion":"2.1.286"}"#
                    .to_owned(),
            )
        } else {
            None
        }
    };
    gather(&inputs, &fs, &read, machine).freshness
}

#[test]
fn a_stale_adapter_warns_with_the_latest_install_command_of_each_manager() {
    let machine = Machine {
        latest: Some("0.106.0"),
        claude: None,
    };
    for (manager, command) in [
        ("/bin/pnpm", "pnpm add -g"),
        ("/bin/bun", "bun add -g"),
        ("/bin/npm", "npm install -g"),
    ] {
        let freshness = freshness_of(&["/bin/claude-agent-acp", manager], &machine);
        let checks = freshness_checks(&freshness);
        let latest = &checks[0];
        assert_eq!(latest.status, Status::Warn, "{manager}");
        assert_eq!(latest.detail, "0.85.1 is older than the npm latest 0.106.0");
        let expected = format!("{command} {PACKAGE}@latest");
        assert_eq!(latest.hint.as_deref(), Some(expected.as_str()), "{manager}");
    }
}

#[test]
fn the_adapter_at_npm_latest_passes_and_an_unreachable_registry_only_informs() {
    let machine = Machine {
        latest: Some("0.85.1"),
        claude: None,
    };
    let current = freshness_checks(&freshness_of(&["/bin/claude-agent-acp"], &machine));
    assert_eq!(current[0].status, Status::Ok);
    assert_eq!(current[0].hint, None);

    let offline = Machine {
        latest: None,
        claude: None,
    };
    let checks = freshness_checks(&freshness_of(
        &["/bin/claude-agent-acp", "/bin/npm"],
        &offline,
    ));
    assert_eq!(checks[0].status, Status::Ok);
    assert!(
        checks[0].detail.starts_with("could not check"),
        "{}",
        checks[0].detail
    );
    assert_eq!(checks[0].hint, None);
}

#[test]
fn an_older_bundled_claude_code_than_the_terminal_warns_with_the_install_command() {
    let machine = Machine {
        latest: Some("0.85.1"),
        claude: Some("2.1.311 (Claude Code)\n"),
    };
    let freshness = freshness_of(
        &["/bin/claude-agent-acp", "/bin/claude", "/bin/npm"],
        &machine,
    );
    assert_eq!(freshness.bundled.as_deref(), Some("2.1.286"));
    assert_eq!(freshness.terminal.as_deref(), Some("2.1.311"));
    let checks = freshness_checks(&freshness);
    assert_eq!(checks[0].status, Status::Ok);
    let bundled = &checks[1];
    assert_eq!(bundled.name, "bundled Claude Code");
    assert_eq!(bundled.status, Status::Warn);
    assert_eq!(
        bundled.detail,
        "the adapter runs Claude Code 2.1.286, terminal has 2.1.311; models added since 2.1.286 are missing from the picker"
    );
    assert_eq!(
        bundled.hint.as_deref(),
        Some(format!("npm install -g {PACKAGE}@latest").as_str())
    );
}

#[test]
fn a_missing_claude_skips_the_bundled_comparison() {
    let machine = Machine {
        latest: Some("0.85.1"),
        claude: Some("2.1.311"),
    };
    let freshness = freshness_of(&["/bin/claude-agent-acp"], &machine);
    assert_eq!(freshness.terminal, None);
    let checks = freshness_checks(&freshness);
    assert_eq!(checks[1].status, Status::Ok);
    assert_eq!(
        checks[1].detail,
        "skipped: claude is not on PATH to compare with"
    );
    assert_eq!(checks[1].hint, None);
}

#[test]
fn the_bundled_claude_code_is_read_beside_the_adapter_or_in_its_own_modules() {
    const SDK_JSON: &str = r#"{"claudeCodeVersion":"2.1.286"}"#;
    let adapter = Path::new("/x/node_modules/@agentclientprotocol/claude-agent-acp/package.json");
    let hoisted = |p: &Path| {
        (p == Path::new("/x/node_modules/@anthropic-ai/claude-agent-sdk/package.json"))
            .then(|| SDK_JSON.to_owned())
    };
    let nested = |p: &Path| {
        (p == Path::new(
            "/x/node_modules/@agentclientprotocol/claude-agent-acp/node_modules/@anthropic-ai/claude-agent-sdk/package.json",
        ))
        .then(|| SDK_JSON.to_owned())
    };
    assert_eq!(
        bundled_claude_code(adapter, &hoisted).as_deref(),
        Some("2.1.286")
    );
    assert_eq!(
        bundled_claude_code(adapter, &nested).as_deref(),
        Some("2.1.286")
    );
    assert_eq!(bundled_claude_code(adapter, &|_| None), None);
}

#[test]
fn the_version_line_of_claude_gives_its_number() {
    assert_eq!(
        leading_version("2.1.311 (Claude Code)\n").as_deref(),
        Some("2.1.311")
    );
    assert_eq!(leading_version("claude: not a version"), None);
    assert_eq!(
        leading_version("2.1.311-beta.1 (Claude Code)").as_deref(),
        Some("2.1.311-beta.1")
    );
}

/// The latest-version check's status for an installed adapter against the registry's `latest`.
fn latest_status(installed: &str, latest: &str) -> Status {
    freshness_checks(&Freshness {
        installed: Some(installed.to_owned()),
        latest: Some(latest.to_owned()),
        bundled: None,
        terminal: None,
        hint: String::new(),
    })[0]
        .status
}

/// Answers a newer pons release and nothing else.
struct Newer;

impl Sys for Newer {
    fn update_check(&self) -> UpdateCheck {
        UpdateCheck::Available("9.9.9".to_owned())
    }
}

#[test]
fn a_newer_pons_release_warns_with_the_self_update_command() {
    let inputs = Inputs {
        env: env(Platform::Macos),
        agent_cmd: Vec::new(),
        log: None,
        all_notes: false,
        model: ModelEnv::default(),
    };
    let view = View::new(gather(&inputs, &Files(Vec::new()), &|_| None, &Newer));
    let v: Value = serde_json::from_str(&json_of(&view)).unwrap();
    let update = v["groups"][0]["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "update")
        .unwrap();
    assert_eq!(update["status"], "warn");
    assert_eq!(
        update["detail"],
        format!("9.9.9 available (running {})", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(update["hint"], "run pons self update");
}

#[test]
fn versions_compare_by_semver_core_and_never_warn_when_unparseable() {
    for (installed, latest, want) in [
        ("1.0.0-beta", "1.0.0", Status::Warn),
        ("1.0.0-beta.1", "1.0.0", Status::Warn),
        ("1.0.0", "1.0.0-beta.1", Status::Ok),
        ("1.0.0-beta.1", "1.0.0-beta.2", Status::Ok),
        ("2.1", "2.1.0", Status::Ok),
        ("2.1.0", "2.1", Status::Ok),
        ("0.85.1+build.7", "0.85.1", Status::Ok),
        ("0.85.1", "0.106.0", Status::Warn),
        ("garbage", "0.85.1", Status::Ok),
        ("0.85.1", "garbage", Status::Ok),
    ] {
        assert_eq!(
            latest_status(installed, latest),
            want,
            "{installed} {latest}"
        );
    }
}

#[test]
fn the_view_names_the_environment_model_and_the_zed_entry_model() {
    let mut env = env(Platform::Linux);
    env.path = vec![PathBuf::from("/bin")];
    let inputs = Inputs {
        env,
        agent_cmd: Vec::new(),
        log: None,
        all_notes: false,
        model: ModelEnv {
            model: Some("deepseek-flash".to_owned()),
            option: Some("deepseek-v4-pro".to_owned()),
            option_name: Some("DeepSeek".to_owned()),
        },
    };
    let settings = r#"{"agent_servers": {"claude-pons": {"command": "pons",
        "env": {"ANTHROPIC_MODEL": "deepseek-flash", "PONS_LOG": "/tmp/x"}}}}"#;
    let settings_file = settings_path(&inputs.env).unwrap();
    let read = move |p: &Path| (p == settings_file).then(|| settings.to_owned());
    let view = View::new(gather(&inputs, &Files(Vec::new()), &read, &NoSys));
    let plain = text(&view, false);
    assert!(
        plain.contains(
            "startup model: deepseek-flash; custom option: deepseek-v4-pro; option name: DeepSeek"
        ),
        "{plain}"
    );
    assert!(
        plain.contains("agent_servers claude-pons sets: ANTHROPIC_MODEL=deepseek-flash"),
        "{plain}"
    );
    assert!(!plain.contains("/tmp/x"), "{plain}");
}

#[cfg(unix)]
#[test]
fn a_command_past_its_limit_is_killed_and_reported_as_none() {
    let started = Instant::now();
    assert_eq!(
        run_bounded(Path::new("/bin/sleep"), &["30"], Duration::from_millis(100)),
        None
    );
    assert!(started.elapsed() < Duration::from_secs(10));
    assert_eq!(
        run_bounded(
            Path::new("/bin/echo"),
            &["2.1.311 (Claude Code)"],
            Duration::from_secs(10)
        )
        .as_deref(),
        Some("2.1.311 (Claude Code)\n")
    );
}

#[test]
fn etime_and_ps_lines_are_parsed() {
    assert_eq!(parse_etime("05:07"), Some(307));
    assert_eq!(parse_etime("01:02:03"), Some(3723));
    assert_eq!(parse_etime("2-00:00:10"), Some(172_810));
    assert_eq!(parse_etime("x"), None);
    let ps = "\
  101    10:00 /Users/me/.cargo/bin/pons --log /tmp/pons.log
  102       00:05 /Users/me/.cargo/bin/pons self doctor
  103   1-00:00:00 node /x/pons.js
  104   00:09 /usr/bin/pons
  garbage
";
    let procs = parse_ps(ps, 104);
    assert_eq!(
        procs,
        vec![Proc {
            pid: 101,
            age_secs: 600
        }]
    );
    assert!(is_stale(&procs[0], Some(100)));
    assert!(!is_stale(&procs[0], Some(600)));
    assert!(!is_stale(&procs[0], None));
}

#[test]
fn the_configured_adapter_version_is_read_next_to_the_real_binary() {
    struct Sym;
    impl Sys for Sym {
        fn canonicalize(&self, p: &Path) -> Option<PathBuf> {
            (p == Path::new("/bin/claude-agent-acp")).then(|| {
                PathBuf::from(
                    "/lib/node_modules/@agentclientprotocol/claude-agent-acp/dist/index.js",
                )
            })
        }
    }
    let read = |p: &Path| {
        (p == Path::new("/lib/node_modules/@agentclientprotocol/claude-agent-acp/package.json"))
            .then(|| {
                r#"{"name":"@agentclientprotocol/claude-agent-acp","version":"0.9.9"}"#.to_owned()
            })
    };
    let (v, manifest) =
        configured_adapter(Path::new("/bin/claude-agent-acp"), &[], &Sym, &read).unwrap();
    assert_eq!(v, "0.9.9");
    assert!(manifest.ends_with("package.json"));
    assert!(configured_adapter(Path::new("/bin/other"), &[], &Sym, &read).is_none());
}

#[test]
fn more_notes_than_shown_get_a_footer_naming_all() {
    let log = (0..8)
        .map(|i| wire_line("pons", &format!("note {i}")))
        .collect::<Vec<_>>()
        .join("\n");
    let inputs = Inputs {
        env: env(Platform::Linux),
        agent_cmd: Vec::new(),
        log: Some(PathBuf::from("/log")),
        all_notes: false,
        model: ModelEnv::default(),
    };
    let view = View::new(gather(
        &inputs,
        &Files(Vec::new()),
        &|_| Some(log.clone()),
        &NoSys,
    ));
    let plain = text(&view, false);
    assert!(
        plain.contains("… 3 more; run pons self doctor --all"),
        "{plain}"
    );

    let inputs = Inputs {
        all_notes: true,
        ..inputs
    };
    let view = View::new(gather(
        &inputs,
        &Files(Vec::new()),
        &|_| Some(log.clone()),
        &NoSys,
    ));
    let plain = text(&view, false);
    assert!(plain.contains("note 0"), "{plain}");
    assert!(!plain.contains("more; run"), "{plain}");
}

/// The agent view of `view`, or the human view with `colour`.
fn text(view: &View, colour: bool) -> String {
    let format = if colour { Format::Human } else { Format::Agent };
    let mut out = Vec::new();
    emit_to(view, format, colour, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

/// The `--json` line of `view`.
fn json_of(view: &View) -> String {
    let mut out = Vec::new();
    emit_to(view, Format::Json, false, &mut out).unwrap();
    String::from_utf8(out).unwrap()
}

// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn statusline_records_snapshots_once_per_change() {
    let home = Scratch::new("cli-statusline");
    let cwd = home.path().to_path_buf();
    home.write("claude/settings.json", r#"{"autoCompactWindow": 400000}"#);
    let out = census(home.path(), &cwd, &["statusline", "--line"], STATUS, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), "ctx 44k/400k · 5h 6% · wk 1%\n");
    let file = home.path().join(if cfg!(windows) {
        "state/census/state/snapshots"
    } else {
        "state/census/snapshots"
    });
    assert_eq!(
        std::fs::read_to_string(&file)
            .expect("snapshots")
            .lines()
            .count(),
        2
    );

    census(home.path(), &cwd, &["statusline"], STATUS, &[]);
    assert_eq!(
        std::fs::read_to_string(&file)
            .expect("snapshots")
            .lines()
            .count(),
        2
    );
}

#[test]
fn statusline_is_silent_by_default_and_exits_zero_on_bad_input() {
    let home = Scratch::new("cli-silent");
    let cwd = home.path().to_path_buf();
    let quiet = census(home.path(), &cwd, &["statusline"], STATUS, &[]);
    assert_eq!(quiet.status.code(), Some(0));
    assert!(quiet.stdout.is_empty());
    let bad = census(
        home.path(),
        &cwd,
        &["statusline", "--line"],
        "not json",
        &[],
    );
    assert_eq!(bad.status.code(), Some(0));
    assert!(bad.stdout.is_empty());
}

#[test]
fn statusline_still_prints_the_line_when_the_state_dir_is_unwritable() {
    let home = Scratch::new("cli-unwritable");
    let cwd = home.path().to_path_buf();
    home.write("claude/settings.json", r#"{"autoCompactWindow": 400000}"#);
    home.write("state", "a file, not a directory");
    let out = census(home.path(), &cwd, &["statusline", "--line"], STATUS, &[]);
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(text(&out.stdout), "ctx 44k/400k · 5h 6% · wk 1%\n");
}

const NOW: u64 = 1_791_964_800;

fn bulletin_path(tool: &str) -> String {
    if cfg!(windows) {
        format!("state/capsa/state/bulletin/{tool}.json")
    } else {
        format!("state/capsa/bulletin/{tool}.json")
    }
}

fn write_bulletin(home: &Scratch, tool: &str, value: &Value) {
    home.write(&bulletin_path(tool), &value.to_string());
}

/// Runs `statusline --line` at `NOW` with a 400k window, as `session`.
fn line_as(home: &Scratch, session: &str) -> String {
    home.write("claude/settings.json", r#"{"autoCompactWindow": 400000}"#);
    let input = STATUS.replace(
        r#""session_id":"s1""#,
        &format!(r#""session_id":"{session}""#),
    );
    let now = NOW.to_string();
    let out = census(
        home.path(),
        home.path(),
        &["statusline", "--line"],
        &input,
        &[("CENSUS_NOW", now.as_str())],
    );
    assert_eq!(out.status.code(), Some(0));
    text(&out.stdout)
}

#[test]
fn update_segment_names_the_tools_with_a_current_newer_release() {
    let home = Scratch::new("cli-statusline-update");
    let now = capsa_core::bulletin::now();
    let release = |at: u64, version: &str, latest: &str| json!({"at": at, "ttl": 86400, "value": {"version": version, "latest": latest}});
    write_bulletin(&home, "acies-release", &release(now, "0.1.0", "0.2.0"));
    write_bulletin(&home, "pons-release", &release(now, "0.11.0", "0.11.0"));
    assert_eq!(
        line_as(&home, "s1"),
        "ctx 44k/400k · 5h 6% · wk 1% · update acies\n"
    );
    write_bulletin(&home, "census-release", &release(now, "0.7.0", "0.8.0"));
    assert_eq!(
        line_as(&home, "s1"),
        "ctx 44k/400k · 5h 6% · wk 1% · update acies,census\n"
    );
}

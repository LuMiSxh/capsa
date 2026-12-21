// SPDX-License-Identifier: MPL-2.0

use super::Skill;
use super::{
    LEGACY_MANIFEST_FILE, MANIFEST_FILE, SkillState, Target, install_with, installed_target_with,
    state_with, uninstall_with,
};

const SKILL: Skill = Skill {
    tool: "demo",
    text: "# demo\n",
    extra: &[],
};

const EXTRA: Skill = Skill {
    tool: "demo",
    text: "# demo\n",
    extra: &[
        ("reference/one.md", "# one\n"),
        ("reference/two.md", "# two\n"),
    ],
};

const SHRUNK: Skill = Skill {
    tool: "demo",
    text: "# demo\n",
    extra: &[("reference/one.md", "# one\n")],
};

fn skill_file(home: &std::path::Path, dir: &str) -> std::path::PathBuf {
    home.join(dir).join("demo").join("SKILL.md")
}

const CLAUDE: &str = ".claude/skills";
const CODEX: &str = ".agents/skills";
const OPENCODE: &str = ".config/opencode/skills";
const AGY: &str = ".gemini/config/skills";

fn none(_: &str) -> Option<std::ffi::OsString> {
    None
}

fn install(
    home: &std::path::Path,
    skill: &Skill,
    target: Target,
) -> Result<Vec<std::path::PathBuf>, super::SkillError> {
    install_with(home, skill, target, &none)
}

fn uninstall(
    home: &std::path::Path,
    skill: &Skill,
    dry_run: bool,
) -> Result<Vec<std::path::PathBuf>, super::SkillError> {
    uninstall_with(home, skill, dry_run, &none)
}

fn state(home: &std::path::Path, skill: &Skill, target: Target) -> SkillState {
    state_with(home, skill, target, &none)
}

fn installed_target(home: &std::path::Path, tool: &str) -> Option<Target> {
    installed_target_with(home, tool, &none)
}

#[test]
fn target_dirs_follow_the_agent_layout() {
    let home = std::path::Path::new("/h");
    assert_eq!(
        Target::Claude.dirs_with(home, "demo", &none),
        [home.join(".claude/skills/demo")]
    );
    assert_eq!(
        Target::Codex.dirs_with(home, "demo", &none),
        [home.join(".agents/skills/demo")]
    );
    assert_eq!(
        Target::Opencode.dirs_with(home, "demo", &none),
        [home.join(".config/opencode/skills/demo")]
    );
    assert_eq!(
        Target::Agy.dirs_with(home, "demo", &none),
        [home.join(".gemini/config/skills/demo")]
    );
    assert_eq!(Target::All.dirs_with(home, "demo", &none).len(), 4);
}

#[test]
fn target_dirs_follow_the_harness_config_variables() {
    let home = std::path::Path::new("/h");
    let env = |key: &str| match key {
        "CLAUDE_CONFIG_DIR" => Some(std::ffi::OsString::from("/cfg/claude")),
        "OPENCODE_CONFIG_DIR" => Some(std::ffi::OsString::from("/cfg/opencode")),
        "XDG_CONFIG_HOME" => Some(std::ffi::OsString::from("/xdg")),
        _ => None,
    };
    assert_eq!(
        Target::Claude.dirs_with(home, "demo", &env),
        [std::path::Path::new("/cfg/claude/skills/demo")]
    );
    assert_eq!(
        Target::Opencode.dirs_with(home, "demo", &env),
        [std::path::Path::new("/cfg/opencode/skills/demo")]
    );
    let xdg = |key: &str| (key == "XDG_CONFIG_HOME").then(|| std::ffi::OsString::from("/xdg"));
    assert_eq!(
        Target::Opencode.dirs_with(home, "demo", &xdg),
        [std::path::Path::new("/xdg/opencode/skills/demo")]
    );
}

#[test]
fn install_writes_only_the_chosen_targets_dirs() {
    for target in [
        Target::Claude,
        Target::Codex,
        Target::Opencode,
        Target::Agy,
        Target::All,
    ] {
        let t = tempfile::tempdir().unwrap();
        let written = install(t.path(), &SKILL, target).unwrap();
        assert_eq!(
            written.len(),
            target.dirs_with(t.path(), "demo", &none).len(),
            "{target:?}"
        );
        let has = |dir: &str| skill_file(t.path(), dir).is_file();
        assert_eq!(
            has(CLAUDE),
            matches!(target, Target::Claude | Target::All),
            "{target:?}"
        );
        assert_eq!(
            has(CODEX),
            matches!(target, Target::Codex | Target::All),
            "{target:?}"
        );
        assert_eq!(
            has(OPENCODE),
            matches!(target, Target::Opencode | Target::All),
            "{target:?}"
        );
        assert_eq!(
            has(AGY),
            matches!(target, Target::Agy | Target::All),
            "{target:?}"
        );
        assert_eq!(std::fs::read_to_string(&written[0]).unwrap(), SKILL.text);
        assert!(!t.path().join(".claude/settings.json").exists());
    }
}

#[test]
fn uninstall_removes_only_the_skill_files() {
    let t = tempfile::tempdir().unwrap();
    install(t.path(), &SKILL, Target::All).unwrap();
    let other = t.path().join(CODEX).join("demo").join("notes.md");
    std::fs::write(&other, "mine").unwrap();

    let planned = uninstall(t.path(), &SKILL, true).unwrap();
    assert_eq!(planned.len(), 4);
    assert!(skill_file(t.path(), CLAUDE).is_file());

    let removed = uninstall(t.path(), &SKILL, false).unwrap();
    assert_eq!(removed.len(), 4);
    assert!(!t.path().join(CLAUDE).join("demo").exists());
    assert!(other.is_file(), "a file the user wrote stays");
    assert!(!skill_file(t.path(), CODEX).exists());
    assert!(uninstall(t.path(), &SKILL, false).unwrap().is_empty());

    let t = tempfile::tempdir().unwrap();
    install(t.path(), &SKILL, Target::Codex).unwrap();
    let dir = t.path().join(CODEX).join("demo");
    std::fs::write(dir.join("extra.md"), "x").unwrap();
    uninstall(t.path(), &SKILL, false).unwrap();
    assert!(dir.is_dir());
    assert!(dir.join("extra.md").is_file());
}

#[test]
fn state_tracks_missing_outdated_and_current() {
    let t = tempfile::tempdir().unwrap();
    assert_eq!(state(t.path(), &SKILL, Target::All), SkillState::Missing);
    install(t.path(), &SKILL, Target::Claude).unwrap();
    assert_eq!(state(t.path(), &SKILL, Target::Claude), SkillState::Current);
    assert_eq!(state(t.path(), &SKILL, Target::All), SkillState::Current);
    std::fs::write(skill_file(t.path(), CLAUDE), "# old\n").unwrap();
    assert_eq!(
        state(t.path(), &SKILL, Target::Claude),
        SkillState::Outdated
    );
    assert_eq!(state(t.path(), &SKILL, Target::Codex), SkillState::Missing);

    let t = tempfile::tempdir().unwrap();
    install(t.path(), &EXTRA, Target::Claude).unwrap();
    assert_eq!(state(t.path(), &EXTRA, Target::Claude), SkillState::Current);
    let one = t.path().join(CLAUDE).join("demo/reference/one.md");
    std::fs::remove_file(&one).unwrap();
    assert_eq!(
        state(t.path(), &EXTRA, Target::Claude),
        SkillState::Outdated
    );
    std::fs::write(&one, "# changed\n").unwrap();
    assert_eq!(
        state(t.path(), &EXTRA, Target::Claude),
        SkillState::Outdated
    );

    let t = tempfile::tempdir().unwrap();
    install(t.path(), &EXTRA, Target::Claude).unwrap();
    assert_eq!(
        state(t.path(), &SHRUNK, Target::Claude),
        SkillState::Outdated
    );
    install(t.path(), &SHRUNK, Target::Claude).unwrap();
    assert_eq!(
        state(t.path(), &SHRUNK, Target::Claude),
        SkillState::Current
    );
}

#[test]
fn install_writes_the_extra_files_and_a_manifest_of_them() {
    let t = tempfile::tempdir().unwrap();
    let written = install(t.path(), &EXTRA, Target::Claude).unwrap();
    assert_eq!(written.len(), 3);
    let dir = t.path().join(CLAUDE).join("demo");
    assert_eq!(
        std::fs::read_to_string(dir.join("reference/one.md")).unwrap(),
        "# one\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("reference/two.md")).unwrap(),
        "# two\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join(MANIFEST_FILE)).unwrap(),
        "SKILL.md\nreference/one.md\nreference/two.md\n"
    );
}

#[test]
fn uninstall_removes_extra_files_and_manifest_entries() {
    let t = tempfile::tempdir().unwrap();
    install(t.path(), &EXTRA, Target::Codex).unwrap();
    let dir = t.path().join(CODEX).join("demo");
    let removed = uninstall(t.path(), &EXTRA, false).unwrap();
    assert_eq!(removed.len(), 3);
    assert!(!dir.exists(), "the skill directory and reference/ are gone");
    assert!(uninstall(t.path(), &EXTRA, false).unwrap().is_empty());

    let t = tempfile::tempdir().unwrap();
    install(t.path(), &EXTRA, Target::Claude).unwrap();
    let dir = t.path().join(CLAUDE).join("demo");
    let manifest = dir.join(MANIFEST_FILE);
    let listed = std::fs::read_to_string(&manifest).unwrap() + "reference/ctx.md\n";
    std::fs::write(&manifest, listed).unwrap();
    std::fs::write(dir.join("reference/ctx.md"), "# ctx\n").unwrap();
    uninstall(t.path(), &EXTRA, false).unwrap();
    assert!(!manifest.exists());
    assert!(!dir.join("reference/ctx.md").exists());
    assert!(!dir.exists());
}

#[test]
fn installed_target_reports_where_the_skill_lives() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    assert_eq!(installed_target(h, "demo"), None);
    std::fs::create_dir_all(h.join(OPENCODE).join("demo")).unwrap();
    assert_eq!(installed_target(h, "demo"), Some(Target::Opencode));
    std::fs::create_dir_all(h.join(CODEX).join("demo")).unwrap();
    assert_eq!(installed_target(h, "demo"), Some(Target::Codex));
    std::fs::create_dir_all(h.join(CLAUDE).join("demo")).unwrap();
    assert_eq!(installed_target(h, "demo"), Some(Target::All));
    assert_eq!(installed_target(h, "other"), None);
}

#[test]
fn present_follows_the_agent_homes() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    assert!(!Target::All.present_in(h, &none));
    std::fs::create_dir_all(h.join(".config/opencode")).unwrap();
    assert!(Target::Opencode.present_in(h, &none));
    assert!(Target::All.present_in(h, &none));
    assert!(!Target::Claude.present_in(h, &none));
    assert!(!Target::Codex.present_in(h, &none));
    assert!(!Target::Agy.present_in(h, &none));
    std::fs::create_dir_all(h.join(".gemini/config")).unwrap();
    assert!(Target::Agy.present_in(h, &none));
}

#[test]
fn install_removes_stale_files_and_keeps_a_user_file() {
    let t = tempfile::tempdir().unwrap();
    install(t.path(), &EXTRA, Target::Claude).unwrap();
    install(t.path(), &SHRUNK, Target::Claude).unwrap();
    let dir = t.path().join(CLAUDE).join("demo");
    assert!(!dir.join("reference/two.md").exists());
    assert!(dir.join("reference/one.md").is_file());
    assert_eq!(
        state(t.path(), &SHRUNK, Target::Claude),
        SkillState::Current
    );

    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join(CLAUDE).join("demo");
    std::fs::create_dir_all(dir.join("reference")).unwrap();
    std::fs::write(dir.join("SKILL.md"), "# old\n").unwrap();
    std::fs::write(dir.join("reference/ctx.md"), "# ctx\n").unwrap();
    std::fs::write(dir.join("notes.md"), "mine").unwrap();
    install(t.path(), &EXTRA, Target::Claude).unwrap();
    install(t.path(), &SHRUNK, Target::Claude).unwrap();
    assert!(!dir.join("reference/ctx.md").exists());
    assert!(dir.join("reference/one.md").is_file());
    assert_eq!(
        std::fs::read_to_string(dir.join("notes.md")).unwrap(),
        "mine"
    );
}

#[test]
fn a_legacy_manifest_is_read_and_replaced() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join(CLAUDE).join("demo");
    std::fs::create_dir_all(dir.join("reference")).unwrap();
    std::fs::write(dir.join("SKILL.md"), "# demo\n").unwrap();
    std::fs::write(dir.join("reference/old.md"), "# old\n").unwrap();
    std::fs::write(
        dir.join(LEGACY_MANIFEST_FILE),
        "SKILL.md\nreference/old.md\n",
    )
    .unwrap();
    install(t.path(), &SKILL, Target::Claude).unwrap();
    assert!(!dir.join("reference/old.md").exists());
    assert!(!dir.join(LEGACY_MANIFEST_FILE).exists());
    assert!(dir.join(MANIFEST_FILE).is_file());
}

#[test]
fn a_manifest_entry_outside_the_skill_directory_is_not_removed() {
    let t = tempfile::tempdir().unwrap();
    let dir = t.path().join(CLAUDE).join("demo");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(t.path().join("outside.md"), "mine").unwrap();
    std::fs::write(dir.join(MANIFEST_FILE), "../../../outside.md\n").unwrap();
    install(t.path(), &SKILL, Target::Claude).unwrap();
    assert!(t.path().join("outside.md").is_file());
}

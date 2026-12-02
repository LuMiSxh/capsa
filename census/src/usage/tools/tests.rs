// SPDX-License-Identifier: MPL-2.0

use super::*;

fn categories(cmd: &str) -> Vec<&'static str> {
    classify_shaped(cmd)
}

#[test]
fn classifies() {
    let t: &[(&str, &[&str])] = &[
        ("acies find 'a|b' --block", &["acies:find"]),
        ("acies show a.rs:1-5", &["acies:show"]),
        ("acies outline src", &["acies:outline"]),
        ("acies files -t rust", &["acies:files"]),
        ("acies map src", &["acies:map"]),
        ("acies follow a.rs#parse", &["acies:follow"]),
        ("acies self doctor", &["acies:other"]),
        ("cargo test 2>&1 | tail -20", &["build-filtered"]),
        ("cargo build --release", &["build-unfiltered"]),
        ("cd x && npm run build | grep error", &["build-filtered"]),
        ("go test ./...", &["build-unfiltered"]),
        ("sed -i '' s/a/b/ f", &["edit-sed"]),
        ("perl -pi -e 's/a/b/' f", &["edit-sed"]),
        ("sed -n '1,5p' f", &["read"]),
        ("grep -rn x . | head", &["search"]),
        (
            "find . -name '*.rs' | xargs sed -i s/a/b/",
            &["search", "edit-sed"],
        ),
        ("cat a.rs | grep x", &["read"]),
        (
            "python3 - <<'PY'\nimport pathlib\np=pathlib.Path('a')\np.write_text(p.read_text().replace('a','b'))\nPY",
            &["edit-python"],
        ),
        (
            "python3 -c \"import re;print(re.sub('a','b','a'))\"",
            &["edit-python"],
        ),
        ("python3 script.py", &["python-other"]),
        ("git diff HEAD~1 | head", &["diff"]),
        ("git -C x show abc", &["diff"]),
        (
            "apply_patch <<'EOF'\n*** Begin Patch\nEOF",
            &["edit-builtin"],
        ),
        ("cat > notes.md <<'EOF'\nhi\nEOF", &["edit-shell"]),
        ("cat >> log.txt", &["edit-shell"]),
        ("cat <<'EOF' > f.txt\nx\nEOF", &["edit-shell"]),
        ("tee out.txt <<'EOF'\nx\nEOF", &["edit-shell"]),
        ("printf 'a\\n' > f", &["edit-shell"]),
        ("cat a.rs 2>&1 | head", &["read"]),
        ("cat a.rs > /dev/null", &["read"]),
        ("ls", &[]),
    ];
    for (cmd, want) in t {
        assert_eq!(&categories(cmd), want, "{cmd}");
    }
}

#[test]
fn codex_arguments_are_decoded() {
    assert_eq!(
        codex_commands(r#""{cmd: \"acies find x --block\"}""#),
        ["acies find x --block"]
    );
    assert_eq!(
        codex_commands(r#""{\"cmd\":\"acies show a.rs:1-5\"}""#),
        ["acies show a.rs:1-5"]
    );
    assert_eq!(
        codex_commands(r#"{"command":["bash","-lc","cargo test"]}"#),
        ["cargo test"]
    );
}

#[test]
fn builtin_tools() {
    assert_eq!(claude_tool("Read", "").categories, ["read"]);
    assert_eq!(claude_tool("Glob", "").categories, ["search"]);
    assert_eq!(claude_tool("MultiEdit", "").categories, ["edit-builtin"]);
    assert_eq!(
        claude_tool("Bash", r#"{"command":"rg x"}"#).categories,
        ["search"]
    );
    assert_eq!(
        codex_tool("shell", r#""{\"cmd\":\"sed -n 1p a\"}""#).categories,
        ["read"]
    );
    assert_eq!(
        codex_tool("shell", r#"{"command":["bash","-lc","git diff"]}"#).categories,
        ["diff"]
    );
    assert_eq!(
        codex_tool("apply_patch", "*** Begin Patch").categories,
        ["edit-builtin"]
    );
}

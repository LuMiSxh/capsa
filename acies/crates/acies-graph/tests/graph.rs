// SPDX-License-Identifier: MPL-2.0

use acies_graph::{Node, addr_of, callees, callers, container_of, is_method};
use acies_syntax::{Lang, calls};
use std::path::Path;
use std::sync::Mutex;

/// Serializes tests that temporarily switch the process working directory.
static CWD_LOCK: Mutex<()> = Mutex::new(());

#[expect(clippy::unwrap_used, reason = "integration test helper")]
fn with_cwd<R>(dir: &Path, f: impl FnOnce() -> R) -> R {
    let _guard = CWD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let prev = std::env::current_dir().unwrap();
    std::env::set_current_dir(dir).unwrap();
    let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    std::env::set_current_dir(prev).unwrap();
    match res {
        Ok(v) => v,
        Err(p) => std::panic::resume_unwind(p),
    }
}

#[expect(clippy::unwrap_used, reason = "integration test helper")]
fn node_in(root: &Path, rel: &str, lang: Lang, name: &str) -> Node {
    let src = std::fs::read_to_string(root.join(rel)).unwrap();
    let (outline, _) = calls::analyze(lang, &src).unwrap();
    let sym = outline
        .symbols
        .iter()
        .find(|s| s.qual == name || s.name == name)
        .unwrap()
        .clone();
    Node {
        path: rel.to_owned(),
        addr: addr_of(rel, &outline, &sym),
        name: sym.name.clone(),
        container: container_of(&sym.qual),
        is_method: is_method(&outline, &sym),
        lang,
        sym,
    }
}

#[test]
fn free_function_callers_ignore_same_named_methods_and_resolve_mod_rs_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src/render")).unwrap();
    std::fs::write(root.join("src/render/mod.rs"), "pub fn emit(x: &str) {}\n").unwrap();
    std::fs::write(
        root.join("src/budget.rs"),
        "pub struct Budget;\nimpl Budget { pub fn emit(&mut self, s: &str) {} }\npub fn use_budget(b: &mut Budget) { b.emit(\"hi\"); }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/caller.rs"),
        "use crate::render;\npub fn qualified() { render::emit(\"ok\"); }\npub fn bare() { emit(\"ok\"); }\n",
    )
    .unwrap();

    let edges = with_cwd(root, || {
        let mut nodes = vec![node_in(root, "src/render/mod.rs", Lang::Rust, "emit")];
        callers(&mut nodes, 1).unwrap()
    });

    let addrs: Vec<(&str, bool)> = edges.iter().map(|e| (e.addr.as_str(), e.sure)).collect();
    assert!(
        addrs.contains(&("src/caller.rs#qualified", true)),
        "render::emit must resolve as sure: {addrs:?}"
    );
    assert!(
        addrs.contains(&("src/caller.rs#bare", true)),
        "unique free fn emit must resolve as sure despite Budget::emit: {addrs:?}"
    );
    assert!(
        !addrs.iter().any(|(a, _)| a.contains("budget.rs")),
        "b.emit() method call must not appear as caller of free fn emit: {addrs:?}"
    );
}

#[test]
fn qualified_path_and_local_shadow_calls_do_not_bleed_across_modules() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/cmd_setup.rs"), "pub fn run() {}\n").unwrap();
    std::fs::write(root.join("src/cmd_update.rs"), "pub fn run() {}\n").unwrap();
    std::fs::write(
        root.join("src/dispatch.rs"),
        "pub fn go() { cmd_setup::run(); cmd_update::run(); }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/local_test.rs"),
        "fn run() {}\nfn check() { run(); }\n",
    )
    .unwrap();

    let edges = with_cwd(root, || {
        let mut nodes = vec![node_in(root, "src/cmd_setup.rs", Lang::Rust, "run")];
        callers(&mut nodes, 1).unwrap()
    });

    assert_eq!(
        edges.len(),
        1,
        "expected only cmd_setup::run caller: {edges:?}"
    );
    assert_eq!(edges[0].addr, "src/dispatch.rs#go");
    assert!(edges[0].sure);
    assert_eq!(edges[0].lines, vec![1]);
}

#[test]
fn callees_resolve_mod_rs_qualified_calls() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src/render")).unwrap();
    std::fs::write(root.join("src/render/mod.rs"), "pub fn emit() {}\n").unwrap();
    std::fs::write(root.join("src/main.rs"), "fn run() { render::emit(); }\n").unwrap();

    let (edges, _) = with_cwd(root, || {
        let mut nodes = vec![node_in(root, "src/main.rs", Lang::Rust, "run")];
        callees(&mut nodes, 1, false).unwrap()
    });

    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].addr, "src/render/mod.rs#emit");
    assert!(edges[0].sure);
}

#[test]
fn svelte_callers_trace_into_typescript_helpers() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/api.ts"),
        "export function fetchUser() { return 1; }\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/App.svelte"),
        "<script lang=\"ts\">\n  import { fetchUser } from './api';\n  function load() { return fetchUser(); }\n</script>\n<p>ok</p>\n",
    )
    .unwrap();

    let edges = with_cwd(root, || {
        let mut nodes = vec![node_in(root, "src/api.ts", Lang::TypeScript, "fetchUser")];
        callers(&mut nodes, 1).unwrap()
    });

    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].addr, "src/App.svelte#load");
    assert!(edges[0].sure);
}

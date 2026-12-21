// SPDX-License-Identifier: MPL-2.0
//! `acies follow`: the callers or callees of a symbol, as a tree of call edges.

use crate::out::{Out, clip};
use crate::usage::{Stats, Timer};
use acies_graph::{CALLABLE, Edge, Node, addr_of, callees, callers, container_of, is_method};
use acies_syntax::calls;
use acies_syntax::{Address, Lang, Resolve, Target, resolve};
use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::hint::hinted;
use serde::Serialize;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(clap::Args)]
pub struct Args {
    /// `path#Sym` or bare symbol name (`find_hint`, `Type::method`) whose callers are listed.
    #[arg(value_parser = crate::home::<String>)]
    addr: String,
    /// How many levels to follow (1 = direct callers or callees only).
    #[arg(short = 'd', long, default_value_t = 2)]
    depth: usize,
    /// List callees (what the symbol calls) instead of callers.
    #[arg(long)]
    down: bool,
    /// Lift the output caps: every edge and every unsure call is printed.
    #[arg(long)]
    all: bool,
    /// Stop after N printed lines, headers and footers included; the rest is counted in a footer.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    head: Option<u64>,
    /// Clip each printed line to N characters; a clipped line ends with `… (+N chars)`.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    cut: Option<u64>,
}

/// Sure edges printed per node, and unsure ones; more than this collapse unless `--all`.
const SURE_CAP: usize = 10;
const UNSURE_CAP: usize = 15;
/// Text lines before the walk stops expanding, unless `--all`.
const LINE_BUDGET: usize = 40;

pub fn run(a: &Args, out: &Out) -> Result<Outcome> {
    let timer = Timer::start("follow");
    let report = compute(a)?;
    print(&report, out);
    let outcome = report.outcome();
    let symbols = std::iter::once(&report.root.addr)
        .chain(report.edges.iter().flat_map(|e| [&e.to, &e.from]))
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    timer.finish(
        Stats {
            symbols,
            truncated: report.truncated.len(),
            hits: report.edges.len(),
            ..Stats::default()
        },
        outcome,
    );
    Ok(outcome)
}

/// What `follow` found: the JSON fields, and the text header and rows that print lays out.
#[derive(Debug, Serialize)]
pub(crate) struct FollowReport {
    root: Root,
    direction: &'static str,
    edges: Vec<EdgeRow>,
    truncated: Vec<Truncation>,
    header: String,
    lines: Vec<String>,
    head_cut: Option<HeadCut>,
    found: bool,
}

impl FollowReport {
    fn outcome(&self) -> Outcome {
        if self.found {
            Outcome::Found
        } else {
            Outcome::Empty
        }
    }
}

/// The symbol `follow` starts from, as the JSON `target` names it.
#[derive(Debug, Serialize)]
struct Root {
    addr: String,
    kind: &'static str,
    start: usize,
    end: usize,
}

/// One printed edge, as the JSON `edges` lists it.
#[derive(Debug, Serialize)]
struct EdgeRow {
    from: String,
    to: String,
    lines: Vec<usize>,
    text: String,
    sure: bool,
    depth: usize,
}

/// One cap that cut the tree, as the JSON `truncated` lists it.
#[derive(Debug, Serialize)]
struct Truncation {
    at: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    more: Option<usize>,
    next: String,
}

/// The lines that `--head` dropped, and the cap they were dropped under.
#[derive(Debug, Serialize)]
struct HeadCut {
    head: usize,
    dropped: usize,
}

/// Computes what `follow` prints for `a`, without printing it.
pub(crate) fn compute(a: &Args) -> Result<FollowReport> {
    let max = a.depth.max(1);
    let dir = if a.down { "callees" } else { "callers" };
    let mut nodes = vec![resolve_target(&a.addr)?];
    let (edges, unresolved) = if a.down {
        callees(&mut nodes, max, a.all)?
    } else {
        (callers(&mut nodes, max)?, HashMap::new())
    };
    let root = &nodes[0];
    let mut tree = Tree {
        nodes: &nodes,
        edges: &edges,
        callers: !a.down,
        all: a.all,
        max,
        sure_parents: edges
            .iter()
            .filter(|e| e.sure && e.child.is_some())
            .map(|e| e.parent)
            .collect(),
        unresolved,
        printed: HashSet::from([0]),
        lines: Vec::new(),
        shown: Vec::new(),
        more: Vec::new(),
        stopped: false,
    };
    tree.node(0, 1);
    if tree.stopped {
        tree.lines
            .push(format!("… more: acies follow {} --all", root.addr));
    }
    let (lines, head_cut) = text_lines(&tree.lines, a);
    Ok(FollowReport {
        root: Root {
            addr: root.addr.clone(),
            kind: root.sym.kind,
            start: root.sym.start_line,
            end: root.sym.end_line,
        },
        direction: dir,
        edges: tree
            .shown
            .iter()
            .map(|&(i, depth)| edge_row(a.down, &nodes, &edges[i], depth))
            .collect(),
        truncated: tree
            .more
            .iter()
            .map(|(at, more, next)| Truncation {
                at: at.clone(),
                more: *more,
                next: next.clone(),
            })
            .collect(),
        header: format!(
            "{}  {} {}-{}  {dir} depth {max}",
            root.addr, root.sym.kind, root.sym.start_line, root.sym.end_line
        ),
        lines,
        head_cut,
        found: !edges.is_empty(),
    })
}

/// Returns the tree's text lines after the header, clipped by `--cut`, and the lines that
/// `--head` drops. The header is the first line that `--head` counts.
fn text_lines(lines: &[String], a: &Args) -> (Vec<String>, Option<HeadCut>) {
    let cut = a.cut.map(|n| n as usize);
    let room = a
        .head
        .map_or(usize::MAX, |n| (n as usize).saturating_sub(1));
    let kept = lines
        .iter()
        .take(room)
        .map(|l| cut.map_or_else(|| l.clone(), |n| clip(l, 0, n)))
        .collect();
    let dropped = lines.len().saturating_sub(room);
    let head_cut = a.head.filter(|_| dropped > 0).map(|head| HeadCut {
        head: head as usize,
        dropped,
    });
    (kept, head_cut)
}

/// Returns the JSON row of one printed edge; `down` flips it to callee direction.
fn edge_row(down: bool, nodes: &[Node], e: &Edge, depth: usize) -> EdgeRow {
    let parent = nodes[e.parent].addr.as_str();
    let (from, to) = if down {
        (parent, e.addr.as_str())
    } else {
        (e.addr.as_str(), parent)
    };
    EdgeRow {
        from: from.to_owned(),
        to: to.to_owned(),
        lines: e.lines.clone(),
        text: e.text.clone(),
        sure: e.sure,
        depth,
    }
}

/// Prints a `FollowReport`: its JSON object, or the header and tree lines under `--head`.
pub(crate) fn print(report: &FollowReport, out: &Out) {
    if out.format == Format::Json {
        outln!(
            "{}",
            json!({
                "schema": crate::SCHEMA,
                "target": report.root,
                "direction": report.direction,
                "edges": report.edges,
                "truncated": report.truncated,
            })
        );
        return;
    }
    outln!("{}", out.header(&report.header));
    for line in &report.lines {
        outln!("{line}");
    }
    if let Some(HeadCut { head, dropped }) = report.head_cut {
        outln!(
            "… output cut at --head {head}; {dropped} more lines (rerun with --head {})",
            head + dropped
        );
    }
}

/// The rows `follow` prints, in tree order, with the caps applied. Text and JSON both come
/// from one walk, so they cannot disagree about what was cut.
struct Tree<'a> {
    nodes: &'a [Node],
    edges: &'a [Edge],
    callers: bool,
    all: bool,
    /// The deepest level printed; edges at this level may end in a depth-limit line.
    max: usize,
    /// Nodes with a sure edge of their own: only those get a depth-limit line.
    sure_parents: HashSet<usize>,
    /// Unsure method calls per node that `--down` left out of the edges.
    unresolved: HashMap<usize, usize>,
    /// Nodes expanded so far, in print order: a later copy is marked `(seen above)`.
    printed: HashSet<usize>,
    lines: Vec<String>,
    /// `(edge index, level)` printed, in order (the JSON `edges`).
    shown: Vec<(usize, usize)>,
    /// `(at, more, next)` per truncation; `more` is absent for a depth limit (the JSON
    /// `truncated`).
    more: Vec<(String, Option<usize>, String)>,
    stopped: bool,
}

impl Tree<'_> {
    /// The edges under node `idx`; `depth` is their level, which sets the indent.
    fn node(&mut self, idx: usize, depth: usize) {
        let edges = self.edges;
        let at = self.nodes[idx].addr.clone();
        let ind = "  ".repeat(depth);
        let (mut n_sure, mut n_unsure, mut hidden_sure) = (0, 0, 0);
        let mut hidden_unsure: Vec<&str> = Vec::new();
        // Print sure edges before `?` guesses so uncertain calls never crowd out sure callers.
        let mut child_edges: Vec<usize> = (0..edges.len())
            .filter(|&i| edges[i].parent == idx)
            .collect();
        child_edges.sort_by_key(|&i| !edges[i].sure);
        let unsure_cap = if depth == 1 { UNSURE_CAP } else { 0 };
        for i in child_edges {
            let e = &edges[i];
            let over = if e.sure {
                n_sure += 1;
                n_sure > SURE_CAP
            } else {
                n_unsure += 1;
                n_unsure > unsure_cap
            };
            if over && !self.all {
                if e.sure {
                    hidden_sure += 1;
                } else {
                    hidden_unsure.push(e.addr.split(['#', ':']).next().unwrap_or(""));
                }
                continue;
            }
            self.edge(i, depth);
        }
        if hidden_sure > 0 {
            let next = format!("acies follow {at} --all");
            self.lines
                .push(format!("{ind}… {hidden_sure} more: {next}"));
            self.more.push((at.clone(), Some(hidden_sure), next));
        }
        if !hidden_unsure.is_empty() {
            let mut files = hidden_unsure.clone();
            files.sort_unstable();
            files.dedup();
            let head = if self.callers {
                if self.nodes[idx].is_method {
                    format!(".{}() ", self.nodes[idx].name)
                } else {
                    format!("{}() ", self.nodes[idx].name)
                }
            } else {
                String::new()
            };
            let n = hidden_unsure.len();
            let next = format!("acies follow {at} --all");
            let unit = if files.len() == 1 { "file" } else { "files" };
            self.lines.push(format!(
                "{ind}? {n} more {head}calls in {} {unit}: {next}",
                files.len()
            ));
            self.more.push((at.clone(), Some(n), next));
        }
        // In `--down` without `--all`, unsure method calls are no edges: one line counts them.
        if let Some(&n) = self.unresolved.get(&idx) {
            let next = format!("acies follow {at} --down --all");
            self.lines
                .push(format!("{ind}? {n} unresolved method calls: {next}"));
            self.more.push((at, Some(n), next));
        }
    }

    fn edge(&mut self, i: usize, depth: usize) {
        let edges = self.edges;
        let e = &edges[i];
        if !self.all && self.lines.len() >= LINE_BUDGET {
            self.stopped = true;
            return;
        }
        let ind = "  ".repeat(depth);
        let lines: Vec<String> = e.lines.iter().map(usize::to_string).collect();
        let mark = if e.sure { "" } else { "?  " };
        // A node is expanded where it is first printed; a later copy only points back.
        let seen = e.child.is_some_and(|c| self.printed.contains(&c));
        let seen_mark = if seen { "  (seen above)" } else { "" };
        self.lines.push(format!(
            "{ind}{}  {}  {mark}{}{seen_mark}",
            e.addr,
            lines.join(","),
            e.text
        ));
        self.shown.push((i, depth));
        let Some(c) = e.child.filter(|_| !seen) else {
            return;
        };
        if depth < self.max {
            self.printed.insert(c);
            self.node(c, depth + 1);
        } else if self.sure_parents.contains(&c) {
            let next = format!("acies follow {}", e.addr);
            self.lines.push(format!("{ind}  … depth limit: {next}"));
            self.more.push((e.addr.clone(), None, next));
        }
    }
}

/// Resolves `path#Sym` or a bare symbol name to a callable symbol; anything else exits 2 with a
/// concrete hint.
fn resolve_target(raw: &str) -> Result<Node> {
    let addr = Address::parse(raw);
    let Target::Symbol(q) = &addr.target else {
        if addr.target != Target::Whole || Path::new(raw).exists() {
            return Err(hinted(
                "follow needs path#Sym or a symbol name, not a line range",
                format!("acies follow {}#Symbol", addr.path),
            ));
        }
        return resolve_bare_name(raw);
    };
    let path = addr.path.as_str();
    let src = crate::source::read_text(path)?;
    let lang = Lang::from_path(Path::new(path));
    let supported = lang.is_some_and(calls::supports_calls);
    let Some((outline, _)) = lang
        .filter(|_| supported)
        .and_then(|l| calls::analyze(l, &src))
    else {
        return Err(hinted(
            "acies follow supports Rust, Swift, TypeScript, JavaScript, Svelte, Python, Go, C#, C and Shell",
            format!("{path} has no call rules; use acies outline {path} to find a function"),
        ));
    };
    let sym = match resolve(&outline, q) {
        Resolve::Found(s) => s.clone(),
        Resolve::Missing => {
            return Err(hinted(
                format!("no symbol `{q}` in {path}"),
                format!("acies outline {path}"),
            ));
        }
        Resolve::Ambiguous(v) => {
            let c: Vec<_> = v
                .iter()
                .map(|s| format!("{path}:{}-{} ({})", s.start_line, s.end_line, s.qual))
                .collect();
            return Err(hinted(
                format!("`{q}` is ambiguous in {path}"),
                c.join(", "),
            ));
        }
    };
    if !CALLABLE.contains(&sym.kind) {
        return Err(hinted(
            format!("`{}` is a {}, not callable", sym.qual, sym.kind),
            format!("acies follow works on {}", CALLABLE.join(", ")),
        ));
    }
    let method = is_method(&outline, &sym);
    let lang = lang.unwrap_or(Lang::Rust);
    let addr = addr_of(path, &outline, &sym);
    Ok(node_from_symbol(path, addr, lang, sym, method))
}

/// Resolves a bare symbol name (`find_hint`, `Parser::parse`) across the current directory when it
/// matches exactly one callable symbol, or names the exact `acies follow` command for each match.
fn resolve_bare_name(raw: &str) -> Result<Node> {
    let hits: Vec<_> = crate::cmd_def::lookup(raw, &[], &[], vec![], vec![], false, false)?
        .into_iter()
        .filter(|h| CALLABLE.contains(&h.sym.kind) && calls::supports_calls(h.lang))
        .collect();
    match hits.as_slice() {
        [] => Err(hinted(
            format!("no callable symbol `{raw}` found"),
            format!("acies def {raw}"),
        )),
        [one] => Ok(node_from_symbol(
            &one.path,
            one.addr.clone(),
            one.lang,
            one.sym.clone(),
            one.is_method,
        )),
        many => {
            const SHOW_MAX: usize = 10;
            let mut choices: Vec<String> = many
                .iter()
                .take(SHOW_MAX)
                .map(|h| format!("acies follow {}", h.addr))
                .collect();
            if many.len() > SHOW_MAX {
                choices.push(format!(
                    "… and {} more (acies def {raw})",
                    many.len() - SHOW_MAX
                ));
            }
            Err(hinted(
                format!("`{raw}` matches {} callable symbols; pick one", many.len()),
                choices.join("; "),
            ))
        }
    }
}

fn node_from_symbol(
    path: &str,
    addr: String,
    lang: Lang,
    sym: acies_syntax::Symbol,
    method: bool,
) -> Node {
    let container = container_of(&sym.qual);
    let ctor = matches!(sym.name.as_str(), "init" | "__init__" | "constructor");
    let name = if ctor {
        container.clone().unwrap_or_else(|| sym.name.clone())
    } else {
        sym.name.clone()
    };
    Node {
        path: path.to_owned(),
        addr,
        lang,
        sym,
        name,
        container,
        is_method: method,
    }
}

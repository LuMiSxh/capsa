// SPDX-License-Identifier: MPL-2.0
//! `acies def`: finds symbol definitions by name or qualified suffix across files and directories.

use crate::globs::add_type_globs;
use crate::out::{Budget, Out, clip};
use crate::usage::{Stats, Timer};
use acies_graph::{addr_of, is_method};
use acies_search::{FileHits, FindOpts, find};
use acies_syntax::{KINDS, Lang, Symbol, outline};
use acies_walk::WalkOpts;
use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::hint::hinted;
use serde::Serialize;
use serde_json::json;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// Symbol name or qualified suffix, e.g. `find_hint`, `Parser::parse` or `Parser.parse`.
    name: String,
    /// Files or directories to search (default: current directory).
    #[arg(value_name = "PATH", value_parser = crate::home::<PathBuf>)]
    paths: Vec<PathBuf>,
    /// Only symbols of these kinds, e.g. `fn,struct` (comma-separated or repeated).
    #[arg(short = 'k', long = "kind", value_delimiter = ',')]
    kinds: Vec<String>,
    /// Include only files of this type, e.g. `rust`, `swift`, `ts` (repeatable).
    #[arg(short = 't', long = "type")]
    types: Vec<String>,
    /// Include glob; prefix with ! to exclude (repeatable).
    #[arg(short = 'g', long = "glob")]
    globs: Vec<String>,
    /// Include dotfiles and dot-directories.
    #[arg(long)]
    hidden: bool,
    /// Ignore `.gitignore` and `.ignore` rules.
    #[arg(short = 'u', long = "no-ignore")]
    no_ignore: bool,
    /// Stop after N printed lines; the rest is counted in a footer.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    head: Option<u64>,
    /// Clip each printed line to N characters; a clipped line ends with `… (+N chars)`.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    cut: Option<u64>,
}

/// One matched definition, with the address `acies show` and `acies follow` accept.
#[derive(Debug, Clone)]
pub(crate) struct DefHit {
    pub path: String,
    pub addr: String,
    pub lang: Lang,
    pub sym: Symbol,
    pub is_method: bool,
    pub text: String,
}

#[derive(Debug, Serialize)]
struct DefRow<'a> {
    addr: &'a str,
    path: &'a str,
    lang: Lang,
    kind: &'static str,
    name: &'a str,
    qual: &'a str,
    start: usize,
    end: usize,
    text: &'a str,
}

pub fn run(a: &Args, out: &Out) -> Result<Outcome> {
    let timer = Timer::start("def");
    check_kinds(&a.kinds)?;
    check_paths(&a.paths)?;
    let (exclude, mut include): (Vec<String>, Vec<String>) =
        a.globs.iter().cloned().partition(|g| g.starts_with('!'));
    add_type_globs(&a.types, &mut include);
    let exclude: Vec<String> = exclude.into_iter().map(|g| g[1..].to_owned()).collect();
    let hits = lookup(
        &a.name,
        &a.paths,
        &a.kinds,
        include,
        exclude,
        a.hidden,
        a.no_ignore,
    )?;
    print(&a.name, &hits, a, out);
    let outcome = if hits.is_empty() {
        Outcome::Empty
    } else {
        Outcome::Found
    };
    let files = hits
        .iter()
        .map(|h| h.path.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .len();
    timer.finish(
        Stats {
            files,
            symbols: hits.len(),
            hits: hits.len(),
            ..Stats::default()
        },
        outcome,
    );
    Ok(outcome)
}

/// Finds every definition matching `raw_query` under `paths` (or `.` when empty).
///
/// Accepts plain names (`emit`) and qualified suffixes (`Parser::parse` or `Parser.parse`).
/// Pre-filters files with a fixed whole-word search for the short name before parsing outlines
/// in parallel, so only candidate files are parsed.
pub(crate) fn lookup(
    raw_query: &str,
    paths: &[PathBuf],
    kinds: &[String],
    include: Vec<String>,
    exclude: Vec<String>,
    hidden: bool,
    no_ignore: bool,
) -> Result<Vec<DefHit>> {
    let query = normalize_query(raw_query);
    let short = query.rsplit("::").next().unwrap_or(&query);
    if short.is_empty() {
        return Ok(Vec::new());
    }
    let files = find(&FindOpts {
        patterns: vec![short.to_owned()],
        walk: WalkOpts {
            roots: paths.to_vec(),
            include,
            exclude,
            hidden,
            no_ignore,
            ..Default::default()
        },
        ignore_case: false,
        fixed: true,
        syntax: false,
        word: true,
        line: false,
        invert: false,
        max_per_file: Some(1),
        multiline: false,
    })?;
    let mut hits = extract_defs(&files, &query, kinds);
    hits.sort_by(|a, b| {
        a.path
            .cmp(&b.path)
            .then_with(|| a.sym.start_line.cmp(&b.sym.start_line))
            .then_with(|| a.sym.start_byte.cmp(&b.sym.start_byte))
    });
    Ok(hits)
}

fn normalize_query(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.contains('.') && !trimmed.contains("::") {
        trimmed.replace('.', "::")
    } else {
        trimmed.to_owned()
    }
}

fn extract_defs(files: &[FileHits], query: &str, kinds: &[String]) -> Vec<DefHit> {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    if files.len() < 2 || threads < 2 {
        return files
            .iter()
            .flat_map(|f| defs_in_file(f, query, kinds))
            .collect();
    }
    let chunk = files.len().div_ceil(threads);
    std::thread::scope(|s| {
        let handles: Vec<_> = files
            .chunks(chunk)
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .flat_map(|f| defs_in_file(f, query, kinds))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_else(|e| std::panic::resume_unwind(e)))
            .collect()
    })
}

fn defs_in_file(f: &FileHits, query: &str, kinds: &[String]) -> Vec<DefHit> {
    let Some(lang) = f.lang else {
        return Vec::new();
    };
    let Some(o) = outline(lang, &f.source) else {
        return Vec::new();
    };
    let suffix = format!("::{query}");
    let qualified = query.contains("::");
    let lines: Vec<&str> = f.source.lines().collect();
    o.symbols
        .iter()
        .filter(|s| kinds.is_empty() || kinds.iter().any(|k| k == s.kind))
        .filter(|s| {
            if qualified {
                s.qual == query || s.qual.ends_with(&suffix)
            } else {
                s.name == query
            }
        })
        .map(|s| DefHit {
            path: f.path.clone(),
            addr: addr_of(&f.path, &o, s),
            lang,
            sym: s.clone(),
            is_method: is_method(&o, s),
            text: signature_line(&lines, s),
        })
        .collect()
}

/// Picks the declaration line of `s`: the first line in `s.start_line..=s.end_line` containing
/// its name (skipping leading attributes/decorators like Swift `@concurrent`), falling back to
/// `s.start_line`.
fn signature_line(lines: &[&str], s: &Symbol) -> String {
    let start = s.start_line.saturating_sub(1);
    let end = s.end_line.min(lines.len());
    lines
        .get(start..end)
        .and_then(|slice| slice.iter().find(|l| l.contains(s.name.as_str())))
        .or_else(|| lines.get(start))
        .copied()
        .unwrap_or("")
        .trim()
        .to_owned()
}

fn print(query: &str, hits: &[DefHit], a: &Args, out: &Out) {
    if out.format == Format::Json {
        let rows: Vec<DefRow<'_>> = hits
            .iter()
            .map(|h| DefRow {
                addr: &h.addr,
                path: &h.path,
                lang: h.lang,
                kind: h.sym.kind,
                name: &h.sym.name,
                qual: &h.sym.qual,
                start: h.sym.start_line,
                end: h.sym.end_line,
                text: &h.text,
            })
            .collect();
        outln!(
            "{}",
            json!({
                "schema": crate::SCHEMA,
                "query": query,
                "defs": rows,
            })
        );
        return;
    }
    let mut budget = Budget::new(a.head.map(|n| n as usize));
    let cut = a.cut.map(|n| n as usize);
    for h in hits {
        let line = format!(
            "{}  {} {}-{}  {}",
            out.header(&h.addr),
            h.sym.kind,
            h.sym.start_line,
            h.sym.end_line,
            h.text
        );
        let line = match cut {
            Some(n) => clip(&line, 0, n),
            None => line,
        };
        budget.emit(&line);
    }
    if let Some(footer) = budget.footer() {
        outln!("{footer}");
    }
}

fn check_kinds(kinds: &[String]) -> Result<()> {
    match kinds.iter().find(|k| !KINDS.contains(&k.as_str())) {
        Some(k) => Err(hinted(
            format!("unknown kind `{k}`"),
            format!("valid kinds are {}", KINDS.join(", ")),
        )),
        None => Ok(()),
    }
}

fn check_paths(paths: &[PathBuf]) -> Result<()> {
    match paths.iter().find(|p| !p.exists()) {
        Some(p) => Err(crate::source::not_found(&p.to_string_lossy())),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_finds_bare_and_qualified_symbols_with_kind_filter() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("lib.rs");
        std::fs::write(
            &file,
            "pub struct Parser;\nimpl Parser {\n    pub fn parse(&self) {}\n}\npub fn parse() {}\n",
        )
        .unwrap();
        let paths = vec![dir.path().to_path_buf()];

        let all = lookup("parse", &paths, &[], vec![], vec![], false, false).unwrap();
        assert_eq!(all.len(), 2);
        assert!(
            all.iter()
                .any(|h| h.sym.qual == "Parser::parse" && h.is_method)
        );
        assert!(all.iter().any(|h| h.sym.qual == "parse" && !h.is_method));

        let qualified = lookup("Parser.parse", &paths, &[], vec![], vec![], false, false).unwrap();
        assert_eq!(qualified.len(), 1);
        assert_eq!(qualified[0].sym.qual, "Parser::parse");
        assert!(qualified[0].addr.ends_with("#Parser::parse"));

        let structs = lookup(
            "Parser",
            &paths,
            &["struct".to_owned()],
            vec![],
            vec![],
            false,
            false,
        )
        .unwrap();
        assert_eq!(structs.len(), 1);
        assert_eq!(structs[0].sym.kind, "struct");
    }

    #[test]
    fn signature_line_skips_leading_attributes_to_the_declaration() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("Runtime.swift");
        std::fs::write(
            &file,
            "final class WineRuntime {\n    @concurrent\n    package func launch() {}\n}\n",
        )
        .unwrap();
        let hits = lookup(
            "launch",
            &[dir.path().to_path_buf()],
            &["func".to_owned()],
            vec![],
            vec![],
            false,
            false,
        )
        .unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].text, "package func launch() {}");
    }
}

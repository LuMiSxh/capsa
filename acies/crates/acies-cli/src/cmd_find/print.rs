// SPDX-License-Identifier: MPL-2.0
//! Prints `acies find` results: hit lines, whole blocks, matched parts and JSON.

use super::{Args, FindReport, matched};
use crate::out::{Budget, CUT, Out, clip, hit_text, more_lines};
use acies_search::{FileHits, Hit, Row};
use acies_syntax::Symbol;
use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use capsa_core::render::{Tone, paint};
use std::collections::{BTreeSet, HashMap};

fn sym(f: &FileHits, line: usize) -> Option<&Symbol> {
    f.outline.as_ref()?.enclosing(line)
}

/// The symbol label printed before each hit, in the order of `hits`. A label is left out when
/// every hit under it is on the symbol's first line: it would only repeat the hit's own line.
fn label_before<'a>(f: &'a FileHits, hits: &[&Hit]) -> Vec<Option<&'a Symbol>> {
    let mut out = vec![None; hits.len()];
    let mut i = 0;
    while i < hits.len() {
        let Some(s) = sym(f, hits[i].line) else {
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while j < hits.len() && sym(f, hits[j].line).is_some_and(|t| t.qual == s.qual) {
            j += 1;
        }
        if hits[i..j].iter().any(|h| h.line != s.start_line) {
            out[i] = Some(s);
        }
        i = j;
    }
    out
}

/// One row per hit. With `context` = (before, after), the lines around the hits are printed
/// too, as grep prints them.
pub(super) fn print_lines(
    shown: &[(&FileHits, usize)],
    out: &Out,
    context: Option<(usize, usize)>,
    cut: usize,
    budget: &mut Budget,
) {
    for (f, n) in shown {
        budget.emit(&out.header(&f.path));
        let rows = match context {
            Some((before, after)) => f.context_rows(*n, before, after),
            None => f.hits[..*n].iter().map(Row::Hit).collect(),
        };
        let hits: Vec<&Hit> = rows
            .iter()
            .filter_map(|row| match row {
                Row::Hit(h) => Some(*h),
                _ => None,
            })
            .collect();
        let mut labels = label_before(f, &hits).into_iter();
        for row in rows {
            match row {
                Row::Hit(h) => {
                    if let Some(s) = labels.next().flatten() {
                        budget.emit(&paint(
                            &format!("@{} {}-{}", s.qual, s.start_line, s.end_line),
                            Tone::Dim,
                            out.color,
                        ));
                    }
                    for (i, text) in h.text.split('\n').enumerate() {
                        let col = if i == 0 { h.col } else { 0 };
                        budget.emit(&out.numbered(h.line + i, &hit_text(text, col, cut), false));
                    }
                }
                Row::Context { line, text } => {
                    budget.emit(&out.context_line(line, &hit_text(text, 0, cut)));
                }
                Row::Break => budget.emit("--"),
            }
        }
    }
}

pub(super) fn print_blocks(
    shown: &[(&FileHits, usize)],
    out: &Out,
    max_lines: usize,
    cut: usize,
    budget: &mut Budget,
) {
    for (f, n) in shown {
        let lines: Vec<&str> = f.source.lines().collect();
        let hit_lines: BTreeSet<usize> = f.hits[..*n].iter().map(|h| h.line).collect();
        // First hit on a line wins, as the linear search it replaces did.
        let mut cols = HashMap::new();
        for h in &f.hits {
            cols.entry(h.line).or_insert(h.col);
        }
        let col = |i: usize| cols.get(&i).copied().unwrap_or(0);
        let mut done = BTreeSet::new();
        for &l in &hit_lines {
            let (title, a, b) = match sym(f, l) {
                Some(s) => (
                    format!("== {}#{} {}-{}", f.path, s.qual, s.start_line, s.end_line),
                    s.start_line,
                    s.end_line,
                ),
                // No symbol: the hit with two lines of context.
                None => (
                    format!("== {}:{l}", f.path),
                    l.saturating_sub(2).max(1),
                    (l + 2).min(lines.len()),
                ),
            };
            if !done.insert((a, b)) {
                continue;
            }
            budget.emit(&out.header(&title));
            let end = b.min(a + max_lines.max(1) - 1);
            for i in a..=end {
                let line = lines.get(i - 1).copied().unwrap_or("");
                let line = clip(line, col(i), cut);
                budget.emit(&out.numbered(i, &line, hit_lines.contains(&i)));
            }
            if end < b {
                budget.emit(&more_lines(&f.path, end + 1, b, b - end));
            }
        }
    }
}

/// The matched text alone: one row per match, symbol headers as in `print_lines`.
pub(super) fn print_only(shown: &[(&FileHits, usize)], out: &Out, cut: usize, budget: &mut Budget) {
    for (f, n) in shown {
        budget.emit(&out.header(&f.path));
        let hits: Vec<&Hit> = f.hits[..*n].iter().collect();
        let mut labels = label_before(f, &hits).into_iter();
        for h in &f.hits[..*n] {
            if let Some(s) = labels.next().flatten() {
                budget.emit(&paint(
                    &format!("@{} {}-{}", s.qual, s.start_line, s.end_line),
                    Tone::Dim,
                    out.color,
                ));
            }
            if h.spans.is_empty() {
                // -v has no match text; the line itself is the hit.
                budget.emit(&out.numbered(h.line, &hit_text(&h.text, h.col, cut), false));
            }
            for &(a, b) in &h.spans {
                let Some(t) = h.text.get(a..b) else {
                    continue;
                };
                let first = h.line + h.text.get(..a).unwrap_or_default().matches('\n').count();
                for (i, l) in t.split('\n').enumerate() {
                    budget.emit(&out.numbered(
                        first + i,
                        &clip(l.trim_end_matches('\r'), 0, cut),
                        false,
                    ));
                }
            }
        }
    }
}

/// Prints the report in the format `out` names, within the `--head` budget.
pub(crate) fn print(r: &FindReport, a: &Args, out: &Out) -> Result<Outcome> {
    if r.files.is_empty() {
        print_no_matches(r, out);
        if out.format == Format::Json {
            outln!(
                "{}",
                serde_json::json!({
                    "schema": crate::SCHEMA,
                    "files": [],
                    "total_hits": 0,
                    "truncated": 0,
                })
            );
        }
        return Ok(Outcome::Empty);
    }
    print_files(r, a, out);
    Ok(Outcome::Found)
}

/// The stderr notes for a search with no hits; JSON output stays silent.
fn print_no_matches(r: &FindReport, out: &Out) {
    if out.format != Format::Json && r.skipped_note {
        eprintln!("(no matches; hidden and .gitignored files were skipped: --hidden, -u)");
    }
    if out.format != Format::Json
        && let Some(s) = &r.searched
    {
        eprintln!("(searched {s})");
    }
    if r.newline_hint && out.format != Format::Json {
        eprintln!("hint: \\n matches only across lines; add -U to match across line breaks");
    }
}

/// Prints the files with hits as counts, file names or hit lines, within the `--head` budget.
fn print_files(r: &FindReport, a: &Args, out: &Out) {
    if a.count && out.format == Format::Json {
        let total: usize = r.counts.iter().sum();
        let counts: Vec<_> = r
            .files
            .iter()
            .zip(&r.counts)
            .map(|(f, n)| serde_json::json!({ "path": f.path, "count": n }))
            .collect();
        outln!(
            "{}",
            serde_json::json!({
                "schema": crate::SCHEMA,
                "files": counts,
                "total": total,
                "truncated": 0,
            })
        );
        return;
    }
    let mut budget = Budget::new(a.head.map(|n| n as usize));
    if a.count {
        let total: usize = r.counts.iter().sum();
        for (f, n) in r.files.iter().zip(&r.counts) {
            budget.emit(&format!("{} {}", f.path, n));
        }
        budget.emit(&format!("total {total} in {} files", r.files.len()));
        if let Some(f) = budget.footer() {
            outln!("{f}");
        }
        return;
    }
    if a.files_only && out.format != Format::Json {
        for (f, n) in r.files.iter().zip(&r.counts) {
            budget.emit(&format!("{} {}", f.path, n));
        }
        if let Some(f) = budget.footer() {
            outln!("{f}");
        }
        return;
    }
    let shown: Vec<(&FileHits, usize)> = r.shown.iter().map(|&(i, n)| (&r.files[i], n)).collect();
    let cut = a.cut.map_or(CUT, |n| n as usize);
    match out.format {
        Format::Json => print_json(&shown, r.rest, a.only_matching),
        _ if a.only_matching => print_only(&shown, out, cut, &mut budget),
        _ if a.block => print_blocks(&shown, out, a.max_lines, cut, &mut budget),
        _ => print_lines(&shown, out, r.context, cut, &mut budget),
    }
    if r.rest > 0 && out.format != Format::Json {
        budget.emit(&format!(
            "… {} more hits in {} files (narrow with -g/-e or raise --max-hits)",
            r.rest, r.rest_files
        ));
    }
    if let Some(f) = budget.footer() {
        outln!("{f}");
    }
}

pub(super) fn print_json(shown: &[(&FileHits, usize)], rest: usize, only: bool) {
    let files: Vec<_> = shown
        .iter()
        .map(|(f, n)| {
            let hits: Vec<_> = f.hits[..*n]
                .iter()
                .map(|h| {
                    let symbol = sym(f, h.line).map(|s| &s.qual);
                    if only && !h.spans.is_empty() {
                        let m: Vec<_> = matched(h).collect();
                        serde_json::json!({ "line": h.line, "matches": m, "symbol": symbol })
                    } else {
                        serde_json::json!({ "line": h.line, "text": h.text, "symbol": symbol })
                    }
                })
                .collect();
            serde_json::json!({ "path": f.path, "lang": f.lang, "hits": hits })
        })
        .collect();
    let total: usize = shown.iter().map(|(_, n)| n).sum();
    outln!(
        "{}",
        serde_json::json!({
            "schema": crate::SCHEMA,
            "files": files,
            "total_hits": total + rest,
            "truncated": rest,
        })
    );
}

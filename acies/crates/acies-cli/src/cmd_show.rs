// SPDX-License-Identifier: MPL-2.0
//! `acies show`: prints files, line ranges and symbols, optionally as of a git revision.

use crate::cmd_outline;
use crate::out::{Out, clip, more_lines};
use crate::source::{Span, address, locate, read_text, revision, show_blob};
use crate::usage::{Stats, Timer};
use acies_syntax::{Lang, Outline, Target};
use anyhow::Result;
use capsa_core::exit::Outcome;
use capsa_core::format::Format;
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use std::rc::Rc;

/// Whole files longer than this show their outline and first lines instead of all of them.
const WHOLE_FILE_LINES: usize = 400;
/// Lines of a long whole file shown under the outline.
const WHOLE_FILE_HEAD: usize = 60;

#[derive(clap::Args)]
pub struct Args {
    /// path, path:START-END, path:LINE, path:N- (line N to the end), path:-N (last N lines) or
    /// path#Symbol (a unique suffix of the qualified name is enough). `REV:path` shows the file
    /// as of a git revision (commit, branch or tag): `REV:src/a.rs` counts from the repo root as
    /// git does, `REV:./src/a.rs` from the current directory.
    #[arg(required = true, value_parser = crate::home::<String>)]
    addrs: Vec<String>,
    /// Cap each address at N lines; a whole file over 400 lines otherwise shows its outline and
    /// first 60 lines.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    max_lines: Option<u64>,
    /// Extra lines around symbol and range targets.
    #[arg(long, default_value_t = 0)]
    context: usize,
    /// Stop after N printed lines, headers and footers included; the rest is counted in a footer.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    head: Option<u64>,
    /// Clip each source line to N characters; a clipped line ends with `… (+N chars)`.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u64).range(1..))]
    cut: Option<u64>,
    /// Print every line of a whole file: no outline-and-head policy.
    #[arg(long, conflicts_with = "max_lines")]
    full: bool,
}

/// One address shown whole: the entry `--json` lists.
#[derive(Debug, Serialize)]
pub(crate) struct ShowEntry {
    address: String,
    pub(crate) path: String,
    /// The qualified name of a `path#Sym` address.
    pub(crate) symbol: Option<String>,
    /// 1-based, inclusive.
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) text: String,
}

/// One line of the text output, in print order.
#[derive(Debug)]
enum Row {
    /// A file or symbol header, which print colours.
    Header(String),
    Line(String),
    /// A failed address when several were given; print writes it to stderr.
    Error(String),
}

/// The lines that `--head` dropped, and the cap they were dropped under.
#[derive(Debug, Serialize)]
struct HeadCut {
    head: usize,
    dropped: usize,
}

/// What `show` computed for its addresses: the entries, and the rows that the text output prints.
#[derive(Debug)]
pub(crate) struct ShowReport {
    pub(crate) entries: Vec<ShowEntry>,
    rows: Vec<Row>,
    head_cut: Option<HeadCut>,
    failed: usize,
}

impl ShowReport {
    /// Returns exit 0 when no address failed, 2 when every address failed, and 1 otherwise.
    pub(crate) fn outcome(&self) -> Outcome {
        match (self.entries.len(), self.failed) {
            (_, 0) => Outcome::Found,
            (0, _) => Outcome::Code(2),
            _ => Outcome::Code(1),
        }
    }
}

/// The state of one `show` call: sources read once, the entries and the text rows.
struct Walk<'a> {
    a: &'a Args,
    /// Whether the text rows are laid out; the JSON format takes whole ranges.
    text: bool,
    /// Formats without colour; print colours the header rows.
    plain: Out,
    sources: HashMap<String, Rc<(String, String)>>,
    outlines: HashMap<String, Option<Outline>>,
    entries: Vec<ShowEntry>,
    rows: Vec<Row>,
    printed: usize,
    dropped: usize,
}

/// One address's lines and the part of them that its text rows print.
struct Part<'s> {
    label: &'s str,
    path: &'s str,
    file: &'s str,
    src: &'s str,
    lines: &'s [&'s str],
    start: usize,
    end: usize,
    shown_end: usize,
    long_whole: bool,
}

impl<'a> Walk<'a> {
    fn new(a: &'a Args, text: bool) -> Self {
        Walk {
            a,
            text,
            plain: Out {
                format: Format::Agent,
                color: false,
            },
            sources: HashMap::new(),
            outlines: HashMap::new(),
            entries: Vec::new(),
            rows: Vec::new(),
            printed: 0,
            dropped: 0,
        }
    }

    fn load(&mut self, path: &str) -> Result<()> {
        if self.sources.contains_key(path) {
            return Ok(());
        }
        // The language comes from the path after the colon, so `REV:x.rs` is still Rust.
        let (src, file) = match revision(path) {
            Some((rev, file)) => (show_blob(rev, file, path)?, file),
            None => (read_text(path)?, path),
        };
        self.sources
            .insert(path.to_owned(), Rc::new((src, file.to_owned())));
        Ok(())
    }

    fn show(&mut self, idx: usize, raw: &str) -> Result<()> {
        let addr = address(raw);
        let path = addr.path.clone();
        self.load(&path)?;
        let source = Rc::clone(&self.sources[&path]);
        let (src, file) = (source.0.as_str(), source.1.as_str());
        let lines: Vec<&str> = src.lines().collect();
        let Span { label, start, end } = locate(&addr, file, src, &lines, &mut self.outlines)?;
        let widen = self.widen(&addr.target);
        let start = start.saturating_sub(widen).max(1);
        let end = (end + widen).min(lines.len());
        let long_whole = addr.target == Target::Whole
            && end > WHOLE_FILE_LINES
            && self.a.max_lines.is_none()
            && !self.a.full;
        let symbol = label
            .strip_prefix(path.as_str())
            .and_then(|rest| rest.strip_prefix('#'))
            .map(str::to_owned);
        if self.text {
            let part = Part {
                label: &label,
                path: &path,
                file,
                src,
                lines: &lines,
                start,
                end,
                shown_end: shown_end(self.a.max_lines, start, end, long_whole),
                long_whole,
            };
            self.layout(idx, &part);
        }
        self.entries.push(ShowEntry {
            address: label,
            path,
            symbol,
            start,
            end,
            text: lines.get(start - 1..end).unwrap_or_default().join("\n"),
        });
        Ok(())
    }

    /// Returns the context lines added around a target; `tail` and `from` never widen.
    fn widen(&self, target: &Target) -> usize {
        if matches!(target, Target::Whole | Target::Tail(_) | Target::From(_)) {
            0
        } else {
            self.a.context
        }
    }

    /// Keeps `row` when `--head` has room; a dropped row is counted for the footer.
    fn emit(&mut self, row: Row) -> bool {
        if self.a.head.is_some_and(|n| self.printed >= n as usize) {
            self.dropped += 1;
            false
        } else {
            self.printed += 1;
            self.rows.push(row);
            true
        }
    }

    /// Lays out one address: its header, the outline of a long whole file, its lines and footers.
    fn layout(&mut self, idx: usize, part: &Part<'_>) {
        let later = &self.a.addrs[idx + 1..];
        if !self.emit(Row::Header(format!(
            "== {} {}-{}",
            part.label, part.start, part.end
        ))) {
            self.cut_note(part, part.start, later);
            return;
        }
        if part.long_whole {
            for row in self.outline_rows(part) {
                if !self.emit(row) {
                    self.cut_note(part, part.start, later);
                    return;
                }
            }
        }
        let cut = self.a.cut.map(|n| n as usize);
        for (i, line) in part
            .lines
            .iter()
            .enumerate()
            .take(part.shown_end)
            .skip(part.start - 1)
        {
            let clipped = cut.map(|n| clip(line, 0, n));
            let text = self
                .plain
                .numbered(i + 1, clipped.as_deref().unwrap_or(*line), false);
            if !self.emit(Row::Line(text)) {
                self.cut_note(part, i + 1, later);
                return;
            }
        }
        self.footers(part);
    }

    /// Names the address that continues the output after `--head` cut this one.
    fn cut_note(&self, part: &Part<'_>, first: usize, later: &[String]) {
        let mut rest = vec![format!("{}:{first}-{}", part.path, part.end)];
        rest.extend(later.iter().cloned());
        outln!(
            "… output cut at --head; the rest: acies show {}",
            rest.join(" ")
        );
    }

    /// Returns the outline rows of a long whole file, with `--cut` applied to each symbol.
    fn outline_rows(&mut self, part: &Part<'_>) -> Vec<Row> {
        let cut = self.a.cut.map(|n| n as usize);
        let o = self
            .outlines
            .entry(part.path.to_owned())
            .or_insert_with(|| {
                Lang::from_path(Path::new(part.file))
                    .and_then(|l| acies_syntax::outline(l, part.src))
            });
        let folded = matches!(
            o.as_ref().map(|o| o.lang),
            Some(Lang::Toml | Lang::Json | Lang::Yaml)
        );
        let depth = if folded { 1 } else { usize::MAX };
        let mut lines =
            cmd_outline::render(part.path, o.as_ref(), depth, folded, cut, &self.plain).into_iter();
        let first = lines.next().map(|l| {
            if o.is_some() {
                Row::Header(l)
            } else {
                Row::Line(l)
            }
        });
        first.into_iter().chain(lines.map(Row::Line)).collect()
    }

    /// Names the lines that the line budget left out, after the printed lines.
    fn footers(&mut self, part: &Part<'_>) {
        let (path, shown_end, end) = (part.path, part.shown_end, part.end);
        if shown_end >= end {
            return;
        }
        if part.long_whole {
            self.emit(Row::Line(format!(
                "… {} more lines: acies show {path}:{}-{end}",
                end - shown_end,
                shown_end + 1
            )));
            self.emit(Row::Line(format!("or acies show {path}#Symbol")));
        } else {
            self.emit(Row::Line(more_lines(
                path,
                shown_end + 1,
                end,
                end - shown_end,
            )));
        }
    }

    fn into_report(self, failed: usize) -> ShowReport {
        let head_cut = self
            .a
            .head
            .filter(|_| self.dropped > 0)
            .map(|head| HeadCut {
                head: head as usize,
                dropped: self.dropped,
            });
        ShowReport {
            entries: self.entries,
            rows: self.rows,
            head_cut,
            failed,
        }
    }
}

/// Computes what `show` prints for `a`'s addresses, without printing it.
///
/// `Format::Json` takes every address whole, as the structured output does: the caps only shape
/// the text rows. A single address that fails is an error; several are reported as rows.
pub(crate) fn compute(a: &Args, format: Format) -> Result<ShowReport> {
    let mut walk = Walk::new(a, format != Format::Json);
    let mut failed = 0;
    for (idx, raw) in a.addrs.iter().enumerate() {
        if a.head.is_some_and(|n| walk.printed >= n as usize) {
            break;
        }
        if let Err(e) = walk.show(idx, raw) {
            if a.addrs.len() == 1 {
                return Err(e);
            }
            walk.rows.push(Row::Error(format!("{e:#}")));
            failed += 1;
        }
    }
    Ok(walk.into_report(failed))
}

/// Prints a `ShowReport`: its text rows and footers, or the JSON document of its entries.
pub(crate) fn print(report: &ShowReport, out: &Out) {
    for row in &report.rows {
        match row {
            Row::Header(text) => outln!("{}", out.header(text)),
            Row::Line(text) => outln!("{text}"),
            Row::Error(text) => eprintln!("error: {text}"),
        }
    }
    if let Some(HeadCut { head, dropped }) = report.head_cut {
        outln!(
            "… output cut at --head {head}; {dropped} more lines (rerun with --head {})",
            head + dropped
        );
    }
    if out.format == Format::Json {
        outln!(
            "{}",
            serde_json::json!({ "schema": crate::SCHEMA, "entries": report.entries })
        );
    }
}

/// Returns the last line one address prints: the `--max-lines` cap, the head of a long whole file,
/// or the end of the range.
fn shown_end(max_lines: Option<u64>, start: usize, end: usize, long_whole: bool) -> usize {
    let cap = match max_lines {
        Some(n) => Some(start + n.max(1) as usize - 1),
        None if long_whole => Some(start + WHOLE_FILE_HEAD - 1),
        None => None,
    };
    cap.map_or(end, |c| c.min(end))
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "execute hands over the parsed arguments"
)]
pub fn run(a: Args, out: &Out) -> Result<Outcome> {
    let timer = Timer::start("show");
    let report = compute(&a, out.format)?;
    print(&report, out);
    let outcome = report.outcome();
    timer.finish(
        Stats {
            files: report
                .entries
                .iter()
                .map(|e| e.path.as_str())
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            symbols: report.entries.iter().filter(|e| e.symbol.is_some()).count(),
            bytes: report.entries.iter().map(|e| e.text.len()).sum(),
            truncated: report.head_cut.as_ref().map_or(0, |c| c.dropped),
            ..Stats::default()
        },
        outcome,
    );
    Ok(outcome)
}

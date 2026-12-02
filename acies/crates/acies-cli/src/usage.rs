// SPDX-License-Identifier: MPL-2.0
//! Writes the usage line that `census usage --acies` reads: one object per search command, with
//! counts but never source text or the query itself.

use capsa_core::exit::Outcome;
use capsa_core::log;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// The log rotates at this size, as every capsa log does.
const MAX_BYTES: u64 = 4 << 20;

/// What one command reports: how much it read, found and left out.
#[derive(Debug, Default, Clone, Copy, serde::Serialize)]
pub struct Stats {
    /// Files visited or listed.
    pub files: usize,
    /// Matching lines, for the commands that search.
    pub hits: usize,
    /// Symbols that were shown or attached.
    pub symbols: usize,
    /// Bytes of text printed.
    pub bytes: usize,
    /// Items the output budget cut.
    pub truncated: usize,
}

/// The timer a command starts before it reads anything.
pub struct Timer {
    command: &'static str,
    start: Instant,
}

impl Timer {
    pub fn start(command: &'static str) -> Self {
        Timer {
            command,
            start: Instant::now(),
        }
    }

    /// Writes the line. A log that cannot be written never changes the command's result.
    pub fn finish(self, stats: Stats, outcome: Outcome) {
        let Some(path) = log_path() else {
            return;
        };
        let cwd =
            std::env::current_dir().map_or_else(|_| String::new(), |d| d.display().to_string());
        let fields = Line {
            command: self.command,
            cwd,
            duration_ms: duration_ms(self.start.elapsed()),
            files: stats.files,
            hits: stats.hits,
            symbols: stats.symbols,
            bytes: stats.bytes,
            truncated: stats.truncated,
            exit: outcome.code(),
        };
        let _ = log::append(&path, MAX_BYTES, log::Level::Info, "usage", &fields);
    }
}

/// The fields of one line, in the envelope `capsa_core::log` writes.
#[derive(serde::Serialize)]
struct Line<'a> {
    command: &'a str,
    cwd: String,
    duration_ms: u64,
    files: usize,
    hits: usize,
    symbols: usize,
    bytes: usize,
    truncated: usize,
    exit: u8,
}

fn duration_ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

fn log_path() -> Option<PathBuf> {
    capsa_core::paths::log_file("acies", "usage.jsonl")
}

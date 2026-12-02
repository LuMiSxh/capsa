// SPDX-License-Identifier: MPL-2.0
//! Reads the programs and flags of a stage.

pub(super) fn base(w: &str) -> &str {
    w.rsplit('/').next().unwrap_or(w)
}

/// Drops env assignments and wrappers so the first word is the real program.
pub(super) fn program(stage: &[String]) -> &[String] {
    let mut s = stage;
    while let Some(w) = s.first() {
        let assign = w.contains('=') && !w.starts_with('-') && !w.starts_with('/');
        if assign || matches!(base(w), "sudo" | "time" | "env" | "command" | "nohup") {
            s = &s[1..];
        } else {
            break;
        }
    }
    s
}

pub(super) fn has_short_flag(args: &[String], c: char) -> bool {
    args.iter()
        .take_while(|a| a.starts_with('-'))
        .any(|a| !a.starts_with("--") && a.contains(c))
}

/// Whether a stage writes a file: a `>` or `>>` redirect to a path, or a `tee` operand.
pub(super) fn writes_file(p: &[String]) -> bool {
    if base(&p[0]) == "tee" {
        return p[1..]
            .iter()
            .any(|a| !a.starts_with('-') && a != "/dev/null");
    }
    redirects(p)
}

/// Whether a stage redirects its output to a real file (`>` or `>>`).
fn redirects(p: &[String]) -> bool {
    let mut words = p[1..].iter();
    while let Some(w) = words.next() {
        let Some(rest) = w
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .strip_prefix('>')
        else {
            continue;
        };
        let target = rest.trim_start_matches(['>', '|']);
        let target = if target.is_empty() {
            words.next().map_or("", String::as_str)
        } else {
            target
        };
        if !target.is_empty() && !target.starts_with('&') && target != "/dev/null" {
            return true;
        }
    }
    false
}

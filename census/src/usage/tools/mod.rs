// SPDX-License-Identifier: MPL-2.0
//! Classifies shell commands and built-in tool calls into adoption categories.

mod classify;
mod codex;
mod pipelines;
mod shape;
#[cfg(test)]
mod tests;

use serde_json::Value;

pub(crate) use classify::classify_shaped;
pub(crate) use codex::codex_commands;

/// The categories of one tool call.
#[derive(Default)]
pub(crate) struct Hits {
    pub categories: Vec<&'static str>,
}

impl Hits {
    fn named(category: &'static str) -> Self {
        Hits {
            categories: vec![category],
        }
    }

    fn shaped(categories: Vec<&'static str>) -> Self {
        Hits { categories }
    }
}

/// Categories of one Claude tool call (`input` is the raw tool input JSON).
pub(crate) fn claude_tool(name: &str, input: &str) -> Hits {
    match name {
        "Read" => Hits::named("read"),
        "Grep" | "Glob" => Hits::named("search"),
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => Hits::named("edit-builtin"),
        "Bash" => serde_json::from_str::<Value>(input)
            .ok()
            .and_then(|v| {
                let c = v.get("command")?.as_str()?;
                Some(Hits::shaped(classify_shaped(c)))
            })
            .unwrap_or_default(),
        _ => Hits::default(),
    }
}

/// Categories of one Codex tool call (`input` is its arguments or custom input).
pub(crate) fn codex_tool(name: &str, input: &str) -> Hits {
    if name == "apply_patch" {
        return Hits::named("edit-builtin");
    }
    let mut hits = Hits::default();
    for c in codex_commands(input) {
        for category in classify_shaped(&c) {
            if !hits.categories.contains(&category) {
                hits.categories.push(category);
            }
        }
    }
    hits
}

/// The activity a category belongs to; shares are computed within a group.
pub fn group(category: &str) -> &'static str {
    match category {
        "acies:find" | "acies:outline" | "acies:show" | "acies:files" | "acies:map"
        | "acies:follow" | "acies:other" | "search" | "read" => "explore",
        "edit-sed" | "edit-python" | "edit-builtin" | "edit-shell" => "edit",
        "build-filtered" | "build-unfiltered" => "build",
        "diff" => "diff",
        _ => "other",
    }
}

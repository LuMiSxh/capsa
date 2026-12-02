// SPDX-License-Identifier: MPL-2.0
//! Owns reading the roots a report selects and resolving the role of each subagent.

use super::opencode;
use super::prices;
use super::read;
use super::{FileStats, UsageOpts, default_root};
use crate::transcript;
use std::collections::HashMap;
use std::time::{Duration, SystemTime};

/// Reads the transcripts `o` selects and resolves the role of each subagent.
pub(super) fn read_files(o: &UsageOpts) -> Vec<FileStats> {
    let claude = o
        .claude_root
        .clone()
        .or_else(|| default_root("CLAUDE_CONFIG_DIR", ".claude", "projects"));
    let codex = o
        .codex_root
        .clone()
        .or_else(|| default_root("CODEX_HOME", ".codex", "sessions"));
    let opencode = o
        .opencode_root
        .clone()
        .unwrap_or_else(capsa_core::opencode::data_dir);
    let cutoff = o
        .days
        .map(|d| SystemTime::now() - Duration::from_secs(d * 86_400));
    let mut jobs = Vec::new();
    for (root, agent) in [(claude, "claude"), (codex, "codex")] {
        let Some(root) = root.filter(|r| r.is_dir()) else {
            continue;
        };
        let files = transcript::list_files(std::slice::from_ref(&root));
        jobs.extend(files.into_iter().map(|(path, _)| read::Job {
            agent,
            root: root.clone(),
            path,
        }));
    }
    let mut files = read::read_all(&jobs, cutoff);
    if opencode.is_dir() {
        files.extend(opencode::read(&opencode, cutoff));
    }
    if let Some(q) = &o.project {
        let q = q.to_lowercase();
        files.retain(|f| f.cwd.to_lowercase().contains(&q));
    }
    if let Some(provider) = &o.provider {
        for f in &mut files {
            f.requests
                .retain(|q| prices::billed_by(&q.model, &o.provider_prefixes) == provider.as_str());
        }
        files.retain(|f| !f.requests.is_empty());
    }
    // A session takes its project and model from its first file, so the main transcript goes first.
    files.sort_by(|a, b| {
        a.session
            .cmp(&b.session)
            .then(a.is_subagent.cmp(&b.is_subagent))
    });
    // Subagents without an `agentType` take the type of the parent's Agent call.
    let spawned: HashMap<String, String> = files
        .iter()
        .flat_map(|f| f.spawns.iter().map(|s| (s.id.clone(), s.role.clone())))
        .collect();
    for f in files.iter_mut().filter(|f| f.role.is_empty()) {
        f.role = f
            .spawn_id
            .as_ref()
            .and_then(|id| spawned.get(id))
            .cloned()
            .unwrap_or_else(|| "subagent".into());
    }
    files
}

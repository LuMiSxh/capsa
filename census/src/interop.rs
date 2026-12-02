// SPDX-License-Identifier: MPL-2.0
//! Reads the release bulletins of the capsa tools, which the status line shows as segments.

/// Returns the interop segments for the status line from the bulletins that are current at `now`.
pub fn segments(now: u64) -> Vec<String> {
    let _ = now;
    #[cfg(feature = "cmd-update")]
    {
        update_segment(capsa_core::update::release_status)
            .into_iter()
            .collect()
    }
    #[cfg(not(feature = "cmd-update"))]
    {
        Vec::new()
    }
}

/// The capsa tools whose release bulletins the status line checks for an update.
#[cfg(feature = "cmd-update")]
const RELEASE_TOOLS: [&str; 3] = ["acies", "census", "pons"];

/// Names the tools that `latest` finds a newer release for, such as `update acies,pons`, or `None`
/// when no tool has one.
#[cfg(feature = "cmd-update")]
fn update_segment(latest: impl Fn(&str) -> Option<String>) -> Option<String> {
    let tools: Vec<&str> = RELEASE_TOOLS
        .into_iter()
        .filter(|tool| latest(tool).is_some())
        .collect();
    (!tools.is_empty()).then(|| format!("update {}", tools.join(",")))
}

#[cfg(all(test, feature = "cmd-update"))]
mod tests {
    use super::update_segment;

    #[test]
    fn update_segment_names_the_tools_with_a_newer_release_or_says_none() {
        let cases: [(&[&str], Option<&str>); 2] =
            [(&[], None), (&["pons", "acies"], Some("update acies,pons"))];
        for (newer, expected) in cases {
            let latest = |tool: &str| newer.contains(&tool).then(|| "0.24.0".to_owned());
            assert_eq!(update_segment(latest).as_deref(), expected);
        }
    }
}

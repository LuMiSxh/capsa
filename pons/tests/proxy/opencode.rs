// SPDX-License-Identifier: MPL-2.0

use serde_json::{Value, json};

use super::harness::Harness;
use super::initialize::initialize;

fn is_child_notification(m: &Value) -> bool {
    m["method"] == "opencode/session/child_update"
}

fn card_updates<'a>(seen: &'a [Value], id: &str) -> Vec<&'a Value> {
    seen.iter()
        .filter(|m| m["params"]["update"]["toolCallId"] == id)
        .collect()
}

fn card_text(m: &Value) -> Option<&str> {
    m["params"]["update"]["content"]
        .as_array()?
        .last()?
        .get("content")?
        .get("text")?
        .as_str()
}

#[tokio::test]
async fn opencode_child_sessions_fold_into_a_card_and_a_finished_entry() {
    let mut h = Harness::start(&["--harness", "opencode"]);
    let caps = initialize(&mut h, 1, json!({})).await;
    assert_eq!(
        caps,
        json!({"_meta": {"opencode/child-session-updates": true}})
    );

    h.prompt(2, "opencode").await;
    let seen = h.recv_until(|m| m["id"] == 2).await;
    assert!(
        !seen.iter().any(is_child_notification),
        "OpenCode child notifications never reach the client: {seen:?}"
    );

    let card = card_updates(&seen, "pons-subagent-ses_child");
    assert_eq!(card[0]["params"]["update"]["sessionUpdate"], "tool_call");
    assert_eq!(card[0]["params"]["update"]["status"], "in_progress");
    let done = card
        .iter()
        .find(|m| m["params"]["update"]["status"] == "completed")
        .expect("the card completes");
    assert!(
        card_text(done).is_some_and(|text| text.contains("found it")),
        "{done}"
    );

    let entry = seen
        .iter()
        .find(|m| m["params"]["update"]["toolCallId"] == "pons-finished-pons-subagent-ses_child")
        .expect("the finished entry is sent before the prompt response");
    assert_eq!(
        entry["params"]["update"]["content"][0]["content"]["text"],
        "1 tool call\nfound it"
    );
}

#[tokio::test]
async fn projected_opencode_children_fold_when_the_agent_ignores_the_capability() {
    let mut h = Harness::start(&["--harness", "opencode"]);
    initialize(&mut h, 1, json!({})).await;

    h.prompt(2, "opencode-projected").await;
    let seen = h.recv_until(|m| m["id"] == 2).await;
    assert!(
        !seen
            .iter()
            .any(|m| { m["params"]["update"]["_meta"]["opencode/child-session"].is_object() }),
        "the projected child update is folded, not forwarded flat: {seen:?}"
    );
    let card = card_updates(&seen, "pons-subagent-ses_child");
    assert!(!card.is_empty(), "{seen:?}");
    assert!(
        card.iter()
            .filter_map(|m| card_text(m))
            .any(|text| text.contains("found it")),
        "{seen:?}"
    );
}

#[tokio::test]
async fn a_client_that_understands_opencode_children_gets_them_raw() {
    let mut h = Harness::start(&["--harness", "opencode"]);
    let native = json!({"_meta": {"opencode/child-session-updates": true}});
    assert_eq!(initialize(&mut h, 1, native.clone()).await, native);

    h.prompt(2, "opencode").await;
    let seen = h.recv_until(|m| m["id"] == 2).await;
    assert!(
        seen.iter().any(is_child_notification),
        "the native client receives OpenCode's child notifications: {seen:?}"
    );
    assert!(
        card_updates(&seen, "pons-subagent-ses_child").is_empty(),
        "pons adds no card when the client renders the children: {seen:?}"
    );
}

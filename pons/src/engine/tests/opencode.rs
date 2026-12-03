// SPDX-License-Identifier: MPL-2.0

use super::*;

fn opencode_engine() -> Engine {
    Engine::new(Config {
        harness: Harness::OpenCode,
        notices: NoticeMode::Always,
        ..test_config()
    })
}

fn child_status(child: &str, parent: &str, depth: u64, title: &str, status: &str) -> Vec<u8> {
    line(
        json!({"jsonrpc": "2.0", "method": "opencode/session/child_update",
        "params": {"rootSessionId": "s", "childSessionId": child, "parentSessionId": parent,
            "depth": depth, "title": title, "type": "status", "status": status}}),
    )
}

fn child_update(child: &str, parent: &str, depth: u64, title: &str, update: Value) -> Vec<u8> {
    line(
        json!({"jsonrpc": "2.0", "method": "opencode/session/child_update",
        "params": {"rootSessionId": "s", "childSessionId": child, "parentSessionId": parent,
            "depth": depth, "title": title, "type": "update", "update": update}}),
    )
}

fn card(id: &str) -> String {
    format!("pons-subagent-{id}")
}

#[test]
fn initialize_asks_opencode_for_child_session_updates() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    let out = e.on_client(&initialize_with(json!({})), t0);
    let sent = to_agent(&out);
    assert_eq!(
        sent["params"]["clientCapabilities"]["_meta"]["opencode/child-session-updates"],
        true
    );
    assert!(
        sent["params"]["clientCapabilities"]["_meta"]
            .get("subagent-transcript")
            .is_none()
    );
    assert!(has_note(&out, "opencode/child-session-updates"));
    assert!(e.forwards_text);
}

#[test]
fn steps_aside_when_the_client_understands_opencode_children() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    let out = e.on_client(
        &initialize_with(json!({"_meta": {"opencode/child-session-updates": true}})),
        t0,
    );
    assert!(has_note(&out, "stepping aside"));
    let raw = child_status("ses_child", "s", 1, "Explore code", "created");
    assert_untouched(&e.on_agent(&raw, t0), &raw);
}

#[test]
fn folds_opencode_child_status_and_updates_into_one_card() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);

    let out = e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    let created = updates_for(&out, &card("ses_child"));
    assert_eq!(created[0]["params"]["update"]["sessionUpdate"], "tool_call");
    assert_eq!(created[0]["params"]["update"]["status"], "in_progress");
    assert!(
        created[0]["params"]["update"]["title"]
            .as_str()
            .is_some_and(|t| t.contains("Explore code"))
    );
    assert!(has_note(&out, "launched, card kept open"));

    let out = e.on_agent(
        &child_update(
            "ses_child",
            "s",
            1,
            "Explore code",
            json!({"sessionUpdate": "tool_call", "toolCallId": "ses_child:call_1",
                "title": "Explore code: read", "kind": "read", "status": "pending"}),
        ),
        t0 + ms(100),
    );
    assert_eq!(card_texts(&out, &card("ses_child")), ["running: read"]);

    let out = e.on_agent(
        &child_update(
            "ses_child",
            "s",
            1,
            "Explore code",
            json!({"sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": "found it"}}),
        ),
        t0 + ms(500),
    );
    let text = card_texts(&out, &card("ses_child"));
    assert_eq!(text, ["running: read\nagent: found it"]);

    let out = e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "completed"),
        t0 + ms(600),
    );
    assert!(has_note(&out, "finished (child completed)"));
    let done = updates_for(&out, &card("ses_child"));
    assert_eq!(
        done.last().unwrap()["params"]["update"]["status"],
        "completed"
    );

    // The finished entry waits for a safe boundary (the prompt response here).
    let out = e.on_agent(&response(1), t0 + secs(1));
    let entry = entries(&out);
    assert_eq!(
        entry[0]["params"]["update"]["toolCallId"],
        "pons-finished-pons-subagent-ses_child"
    );
    assert_eq!(
        entry[0]["params"]["update"]["content"][0]["content"]["text"],
        "1 tool call\nfound it"
    );
    assert!(running(&e) == 0);
}

#[test]
fn a_running_opencode_child_holds_the_cancel_filter() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );

    let out = e.on_client(&cancel(), t0 + ms(10));
    assert!(has_note(&out, "cancel deferred"));
    let answers = responses(&out);
    assert_eq!(answers[0]["result"]["stopReason"], "cancelled");

    let out = e.on_client(&prompt(2), t0 + ms(100));
    assert!(has_note(&out, "dropped the held session/cancel"));
    assert!(
        agent_msgs(&out)
            .iter()
            .all(|msg| msg["method"] != "session/cancel")
    );
}

#[test]
fn opencode_child_messages_are_steered_like_claude() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_agent(
        &line(json!({"jsonrpc": "2.0", "id": 0,
            "result": {"_meta": {"steering": {"supported": true}}}})),
        t0,
    );
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );

    let out = e.on_client(&cancel(), t0 + ms(10));
    assert!(has_note(&out, "cancel deferred"));
    let out = e.on_client(&text_prompt(2, "steer me"), t0 + ms(100));
    assert!(has_note(&out, "dropped the held session/cancel"));
    let steer = steer_request(&out).expect("the message is steered into the running turn");
    assert_eq!(steer["params"]["sessionId"], "s");
    let steer_id = steer["id"].clone();
    assert!(
        agent_msgs(&out)
            .iter()
            .all(|msg| msg["id"] != 2 && msg["method"] != "session/prompt"),
        "the new prompt is not forwarded"
    );

    let out = e.on_agent(
        &line(json!({"jsonrpc": "2.0", "id": steer_id,
            "result": {"outcome": "injected"}})),
        t0 + ms(200),
    );
    assert!(has_note(&out, "steering result: injected"));
    let out = e.on_agent(&response(1), t0 + secs(1));
    assert!(
        responses(&out).iter().any(|response| response["id"] == 2),
        "the new prompt is answered when the old turn ends: {out:?}"
    );
}

#[test]
fn nested_children_keep_the_card_open_until_they_finish() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    e.on_agent(
        &child_status("ses_grandchild", "ses_child", 2, "Deeper", "created"),
        t0,
    );
    let out = e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "completed"),
        t0 + ms(100),
    );
    assert!(has_note(&out, "stays open for its nested children"));
    assert_eq!(running(&e), 1);

    let out = e.on_agent(
        &child_status("ses_grandchild", "ses_child", 2, "Deeper", "completed"),
        t0 + ms(200),
    );
    assert!(has_note(&out, "finished (child completed)"));
    assert_eq!(running(&e), 0);
}

#[test]
fn a_real_stop_leaves_opencode_children_running() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    e.on_client(&cancel(), t0 + ms(10));
    let out = e.tick(t0 + ms(500));
    assert!(has_note(&out, "outlive a cancelled turn"));
    let cancels: Vec<String> = agent_msgs(&out)
        .iter()
        .filter(|msg| msg["method"] == "session/cancel")
        .filter_map(|msg| msg["params"]["sessionId"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(cancels, ["s"], "only the root turn is cancelled");
    assert!(!failed_or_finished(&out));
    assert_eq!(running(&e), 1, "the child card keeps running");

    let out = e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "completed"),
        t0 + secs(1),
    );
    assert!(has_note(&out, "finished (child completed)"));
    assert_eq!(running(&e), 0);
}

#[test]
fn projected_opencode_children_are_folded_without_the_capability() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);

    let raw = update(json!({"_meta": {"opencode/child-session":
        {"id": "ses_child", "parentID": "s", "depth": 1, "title": "Explore code"}},
        "sessionUpdate": "tool_call", "toolCallId": "ses_child:call_1",
        "title": "Explore code: read", "kind": "read", "status": "pending"}));
    let out = e.on_agent(&raw, t0);
    assert!(
        sent_to_client(&out)
            .iter()
            .all(|(_, synthesized)| *synthesized)
    );
    assert_eq!(
        card_texts(&out, &card("ses_child")).last().unwrap(),
        "running: read"
    );
}

#[test]
fn no_subagent_text_drops_opencode_child_text_but_keeps_tools() {
    let t0 = Instant::now();
    let mut e = Engine::new(Config {
        harness: Harness::OpenCode,
        subagent_text: false,
        ..test_config()
    });
    let out = e.on_client(&initialize_with(json!({})), t0);
    assert_eq!(
        to_agent(&out)["params"]["clientCapabilities"]["_meta"]["opencode/child-session-updates"],
        true
    );
    assert!(!e.forwards_text);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    let out = e.on_agent(
        &child_update(
            "ses_child",
            "s",
            1,
            "Explore code",
            json!({"sessionUpdate": "agent_message_chunk",
                "content": {"type": "text", "text": "secret"}}),
        ),
        t0 + ms(100),
    );
    assert!(card_texts(&out, &card("ses_child")).is_empty());
    let out = e.on_agent(
        &child_update(
            "ses_child",
            "s",
            1,
            "Explore code",
            json!({"sessionUpdate": "tool_call", "toolCallId": "ses_child:call_1",
                "title": "Explore code: read", "kind": "read", "status": "pending"}),
        ),
        t0 + ms(200),
    );
    assert_eq!(card_texts(&out, &card("ses_child")), ["running: read"]);
}

#[test]
fn nested_opencode_children_fold_into_the_top_level_card() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    let out = e.on_agent(
        &child_status("ses_grandchild", "ses_child", 2, "Deeper", "created"),
        t0,
    );
    assert!(
        updates_for(&out, &card("ses_grandchild")).is_empty(),
        "a nested child gets no card of its own"
    );
    let out = e.on_agent(
        &child_update(
            "ses_grandchild",
            "ses_child",
            2,
            "Deeper",
            json!({"sessionUpdate": "tool_call", "toolCallId": "ses_grandchild:call_1",
                "title": "Deeper: read", "kind": "read", "status": "pending"}),
        ),
        t0 + ms(100),
    );
    assert_eq!(
        card_texts(&out, &card("ses_child")),
        ["running: Deeper: read"]
    );
}

#[test]
fn opencode_card_titles_are_ascii() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    let out = e.on_agent(
        &child_status(
            "ses_child",
            "s",
            1,
            "Examine \u{2013} na\u{ef}ve",
            "created",
        ),
        t0,
    );
    for line in client_lines(&out) {
        assert!(line.to_string().is_ascii(), "{line}");
    }
    let created = updates_for(&out, &card("ses_child"));
    assert!(
        created[0]["params"]["update"]["title"]
            .as_str()
            .is_some_and(|title| title.contains("Examine - naive")),
        "{out:?}"
    );
}

#[test]
fn closing_a_session_forgets_opencode_children() {
    let t0 = Instant::now();
    let mut e = opencode_engine();
    e.on_client(&initialize_with(json!({})), t0);
    e.on_client(&prompt(1), t0);
    e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "created"),
        t0,
    );
    assert!(!e.opencode_children.is_empty());

    let out = e.on_client(
        &line(json!({"jsonrpc": "2.0", "id": 9, "method": "session/close",
            "params": {"sessionId": "s"}})),
        t0,
    );
    assert!(has_note(&out, "closed by the client"));
    assert!(e.opencode_children.is_empty());

    let out = e.on_agent(
        &child_status("ses_child", "s", 1, "Explore code", "completed"),
        t0 + ms(100),
    );
    assert!(sent_to_client(&out).is_empty(), "{out:?}");
}

#[test]
fn a_malformed_opencode_child_update_is_dropped_not_forwarded() {
    let t0 = Instant::now();
    let raw = line(json!({"jsonrpc": "2.0",
        "method": "opencode/session/child_update", "params": {}}));
    let out = opencode_engine().on_agent(&raw, t0);
    assert!(has_note(&out, "malformed OpenCode child update dropped"));
    assert!(sent_to_client(&out).is_empty(), "{out:?}");
}

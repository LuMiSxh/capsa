// SPDX-License-Identifier: MPL-2.0

use super::*;

#[test]
fn usage_tools_reports_percentiles_of_sorted_result_sizes() {
    let home = Scratch::new("cli-tools-percentiles");
    let sizes = [5000, 100, 400, 200, 300];
    let mut calls = vec![];
    let mut results = vec![];
    for (i, n) in sizes.iter().enumerate() {
        calls.push(
            json!({"type": "tool_use", "id": format!("t{i}"), "name": "Bash",
            "input": {"command": format!("cat f{i}")}}),
        );
        results.push(
            json!({"type": "tool_result", "tool_use_id": format!("t{i}"),
            "content": "x".repeat(*n)}),
        );
    }
    home.write(
        "claude/projects/app/s1.jsonl",
        &jsonl(&[
            json!({"type": "assistant", "timestamp": "2026-10-14T08:00:10.000Z",
                "message": {"id": "m1", "model": "claude-opus-5-5",
                    "usage": {"input_tokens": 10, "output_tokens": 1},
                    "content": calls}}),
            json!({"type": "user", "message": {"role": "user", "content": results}}),
        ]),
    );
    let out = census(home.path(), home.path(), &["usage", "--tools"], "", &[]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let output = text(&out.stdout);
    assert!(
        output.contains("explore/read, 5, 0, 5, 100%, 6k, 100%, 300, 5k, 5k"),
        "{output}"
    );

    let out = census(
        home.path(),
        home.path(),
        &["--json", "usage", "--tools"],
        "",
        &[],
    );
    let doc: Value = serde_json::from_slice(&out.stdout).expect("census prints JSON");
    let read = doc["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["category"] == "read")
        .expect("the read row");
    assert_eq!(
        (
            read["result_p50"].as_u64(),
            read["result_p90"].as_u64(),
            read["result_max"].as_u64(),
        ),
        (Some(300), Some(5000), Some(5000))
    );
}

#[test]
fn usage_reads_opencode_legacy_json_storage() {
    let home = Scratch::new("cli-usage-opencode");
    home.write(
        "opencode/storage/session/p1/s1.json",
        r#"{"id":"s1","directory":"/work/app","time":{"created":10,"updated":20}}"#,
    );
    home.write(
        "opencode/storage/message/s1/u1.json",
        r#"{"id":"u1","role":"user","time":{"created":11}}"#,
    );
    home.write(
        "opencode/storage/message/s1/a1.json",
        r#"{"id":"a1","role":"assistant","time":{"created":12},
            "modelID":"claude-sonnet-5-5",
            "tokens":{"input":100,"output":10,"reasoning":0,
                "cache":{"read":50,"write":5}}}"#,
    );
    let dir = home.path().join("opencode");
    let dir = dir.to_str().expect("utf-8 path");
    let out = census(
        home.path(),
        home.path(),
        &["--json", "usage", "--opencode-dir", dir],
        "",
        &[],
    );
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let doc: Value = serde_json::from_slice(&out.stdout).expect("census prints JSON");
    assert_eq!(doc["sessions"][0]["agent"], "opencode");
    assert_eq!(doc["sessions"][0]["id"], "s1");
    assert_eq!(doc["sessions"][0]["tokens"]["input"], 100);
    assert_eq!(doc["sessions"][0]["tokens"]["cache_read"], 50);
    assert_eq!(doc["sessions"][0]["tokens"]["cache_write_5m"], 5);
    assert_eq!(doc["sessions"][0]["prompts"], 1);
}

#[test]
fn usage_provider_refuses_a_name_the_price_table_and_the_config_do_not_know() {
    let home = Scratch::new("cli-unknown-provider");
    let out = census(
        home.path(),
        home.path(),
        &["usage", "--provider", "ollama"],
        "",
        &[],
    );
    assert_eq!(out.status.code(), Some(2));
    let err = text(&out.stderr);
    assert!(err.contains("unknown provider `ollama`"), "{err}");
    assert!(
        err.contains("hint: known providers: anthropic, deepseek, openai"),
        "{err}"
    );
}

#[test]
fn usage_provider_views_name_configured_prefixes_and_the_unpriced_models() {
    let home = Scratch::new("cli-provider-views");
    home.write(
        "claude/projects/app/s1.jsonl",
        &jsonl(&[
            json!({"type": "assistant", "timestamp": "2026-10-14T08:00:10.000Z",
                "message": {"id": "m1", "model": "deepseek-flash",
                    "usage": {"input_tokens": 1000, "output_tokens": 0}}}),
            json!({"type": "assistant", "timestamp": "2026-10-14T08:01:10.000Z",
                "message": {"id": "m2", "model": "deepseek-v5",
                    "usage": {"input_tokens": 2000, "output_tokens": 0}}}),
            json!({"type": "assistant", "timestamp": "2026-10-14T08:02:10.000Z",
                "message": {"id": "m3", "model": "kimi-k2",
                    "usage": {"input_tokens": 3000, "output_tokens": 0}}}),
        ]),
    );
    home.write(
        CONFIG_FILE,
        "[provider_prefixes]\n\"kimi-\" = \"moonshot\"\n",
    );
    let run = |args: &[&str]| census(home.path(), home.path(), args, "", &[]);

    let out = run(&["--json", "usage", "--providers"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let doc: Value = serde_json::from_slice(&out.stdout).expect("census prints JSON");
    assert_eq!(
        doc,
        json!([
            {"provider": "deepseek", "requests": 2, "weighted": 3000.0,
             "cost_usd": 0.0003, "unpriced": 1, "billing": "api"},
            {"provider": "moonshot", "requests": 1, "weighted": 3000.0,
             "cost_usd": 0.0, "unpriced": 1, "billing": "api"},
        ])
    );

    let out = run(&["--json", "usage", "--unknown"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let doc: Value = serde_json::from_slice(&out.stdout).expect("census prints JSON");
    assert_eq!(
        doc,
        json!([
            {"model": "kimi-k2", "provider": "moonshot", "requests": 1, "weighted": 3000.0},
            {"model": "deepseek-v5", "provider": "deepseek", "requests": 1, "weighted": 2000.0},
        ])
    );

    let out = run(&["--json", "usage", "--provider", "moonshot"]);
    assert_eq!(out.status.code(), Some(0), "{}", text(&out.stderr));
    let doc: Value = serde_json::from_slice(&out.stdout).expect("census prints JSON");
    assert_eq!(doc["total"]["requests"], 1);
    assert_eq!(doc["models"][0]["model"], "kimi-k2");
}

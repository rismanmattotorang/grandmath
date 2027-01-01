//! The tools for agents the learner already has.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

mod common;

use serde_json::{Value, json};

#[test]
fn an_outside_agent_can_look_and_not_touch() {
    let messages = [
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        json!({ "jsonrpc": "2.0", "id": "x", "method": "tools/call", "params": { "name": "search_library", "arguments": { "query": "double", "limit": 1 } } }),
        json!({ "jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": { "name": "propose_edit", "arguments": {} } }),
        json!({ "jsonrpc": "2.0", "id": 5, "method": "resources/list" }),
    ];
    let input: String = messages
        .iter()
        .map(|message| format!("{message}\n"))
        .chain(["nonsense\n".to_owned()])
        .collect();
    let mut output = Vec::new();
    gm_ai::mcp::serve(&common::desk(), input.as_bytes(), &mut output).unwrap();
    let answers: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(answers.len(), 6);
    assert_eq!(answers[0]["result"]["protocolVersion"], "2025-06-18");
    let tools = answers[1]["result"]["tools"].as_array().unwrap();
    assert!(
        tools
            .iter()
            .all(|tool| tool["inputSchema"]["type"] == "object"
                && !tool["name"].as_str().unwrap().starts_with("propose"))
    );
    assert_eq!(answers[2]["id"], "x");
    assert!(
        answers[2]["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("double")
    );
    assert_eq!(answers[3]["result"]["isError"], true);
    assert_eq!(answers[4]["error"]["code"], -32601);
    assert_eq!(answers[5]["error"]["code"], -32700);
}

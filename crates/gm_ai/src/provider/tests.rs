use serde_json::json;

use super::*;
use crate::{Effort, Item, Stop, ToolCall, ToolResult, ToolSpec};

fn request<'a>(items: &'a [Item], tools: &'a [ToolSpec], answer: &'a Value) -> Request<'a> {
    Request {
        model: "m",
        effort: Effort::Medium,
        instructions: "be brief",
        tools,
        items,
        answer,
        max_output: 500,
    }
}

/// A reply goes back exactly as it came, with the results of its tools after it.
#[test]
fn every_provider_gets_its_own_reply_back_unchanged() {
    let key = Secret::new("sk-test").unwrap();
    let settings = Settings::default();
    let tools = [ToolSpec {
        name: "look".into(),
        description: "d".into(),
        input: json!({ "type": "object" }),
    }];
    let schema = json!({ "type": "object" });
    let cases = [
        (
            ProviderId::Claude,
            json!({
                "content": [
                    { "type": "thinking", "thinking": "", "signature": "abc" },
                    { "type": "tool_use", "id": "t1", "name": "look", "input": { "a": 1 } },
                ],
                "stop_reason": "tool_use",
                "usage": { "input_tokens": 5, "cache_read_input_tokens": 3, "output_tokens": 7 },
            }),
            "/messages/1/content/0/signature",
            "/messages/2/content/0/tool_use_id",
        ),
        (
            ProviderId::OpenAi,
            json!({
                "status": "completed",
                "output": [
                    { "type": "reasoning", "encrypted_content": "abc" },
                    { "type": "function_call", "call_id": "t1", "name": "look", "arguments": "{\"a\":1}" },
                ],
                "usage": { "input_tokens": 8, "input_tokens_details": { "cached_tokens": 3 }, "output_tokens": 7 },
            }),
            "/input/1/encrypted_content",
            "/input/3/call_id",
        ),
        (
            ProviderId::OpenRouter,
            json!({
                "provider": "Somebody",
                "choices": [{ "finish_reason": "tool_calls", "message": {
                    "role": "assistant", "content": null, "reasoning_details": "abc",
                    "tool_calls": [{ "id": "t1", "type": "function", "function": { "name": "look", "arguments": "{\"a\":1}" } }],
                } }],
                "usage": { "prompt_tokens": 8, "prompt_tokens_details": { "cached_tokens": 3 }, "completion_tokens": 7, "cost": 0.0001 },
            }),
            "/messages/2/reasoning_details",
            "/messages/3/tool_call_id",
        ),
    ];
    for (provider, body, hidden, answered) in cases {
        let reply = provider.read(&body.to_string()).unwrap();
        assert_eq!(reply.stop, Stop::WantsTools, "{provider:?}");
        assert_eq!(
            reply.calls,
            [ToolCall {
                id: "t1".into(),
                name: "look".into(),
                input: Ok(json!({ "a": 1 }))
            }]
        );
        assert_eq!(
            (
                reply.usage.input,
                reply.usage.cache_read,
                reply.usage.output
            ),
            (5, 3, 7)
        );
        let items = [
            Item::User("q".into()),
            Item::Reply(reply.raw),
            Item::Results(vec![ToolResult {
                id: "t1".into(),
                text: "r".into(),
                is_error: false,
            }]),
        ];
        let call = provider.call(&request(&items, &tools, &schema), &key, &settings);
        assert_eq!(
            call.body.pointer(hidden),
            Some(&json!("abc")),
            "{provider:?} {}",
            call.body
        );
        assert_eq!(
            call.body.pointer(answered),
            Some(&json!("t1")),
            "{provider:?} {}",
            call.body
        );
        assert!(!format!("{call:?}").contains("sk-test"));
    }
}

#[test]
fn requests_ask_for_privacy_and_strictness() {
    let key = Secret::new("sk-test").unwrap();
    let schema = json!({ "type": "object" });
    let items = [Item::User("q".into())];
    let call = |provider: ProviderId, settings: &Settings| {
        provider
            .call(&request(&items, &[], &schema), &key, settings)
            .body
    };
    let mut settings = Settings::default();
    let claude = call(ProviderId::Claude, &settings);
    assert_eq!(claude["output_config"]["effort"], "medium");
    assert!(claude.get("tool_choice").is_none() && claude.get("temperature").is_none());
    let openai = call(ProviderId::OpenAi, &settings);
    assert_eq!(openai["store"], false);
    assert_eq!(openai["include"], json!(["reasoning.encrypted_content"]));
    let router = call(ProviderId::OpenRouter, &settings);
    assert_eq!(
        router["provider"],
        json!({ "require_parameters": true, "data_collection": "deny" })
    );
    settings.openrouter_allow_data_collection = true;
    assert_eq!(
        call(ProviderId::OpenRouter, &settings)["provider"]["data_collection"],
        "allow"
    );
}

#[test]
fn endings_are_told_apart() {
    let claude = |stop: &str| {
        let body = json!({ "content": [], "stop_reason": stop, "stop_details": { "explanation": "why" }, "usage": {} });
        ProviderId::Claude.read(&body.to_string()).unwrap().stop
    };
    assert_eq!(claude("refusal"), Stop::Refused("why".into()));
    assert_eq!(claude("max_tokens"), Stop::CutOff);
    assert_eq!(claude("schema_enforcement_failed"), Stop::SchemaFailed);
    assert_eq!(
        claude("something_new"),
        Stop::Unknown("something_new".into())
    );

    let openai = |body: Value| ProviderId::OpenAi.read(&body.to_string()).unwrap().stop;
    let refusal =
        json!([{ "type": "message", "content": [{ "type": "refusal", "refusal": "no" }] }]);
    assert_eq!(
        openai(json!({ "status": "completed", "output": refusal })),
        Stop::Refused("no".into())
    );
    assert_eq!(
        openai(
            json!({ "status": "incomplete", "incomplete_details": { "reason": "max_output_tokens" }, "output": [] })
        ),
        Stop::CutOff
    );

    let router = |reason: &str| {
        let body =
            json!({ "choices": [{ "finish_reason": reason, "message": { "content": "x" } }] });
        ProviderId::OpenRouter.read(&body.to_string()).unwrap().stop
    };
    assert_eq!(router("length"), Stop::CutOff);
    assert!(matches!(router("content_filter"), Stop::Refused(_)));
    assert_eq!(router("stop"), Stop::Answered);
    assert!(ProviderId::Claude.read("<html>").is_err());
    assert!(ProviderId::OpenAi.read("{}").is_err());
}

#[test]
fn every_notice_says_where_the_text_goes() {
    for provider in ProviderId::ALL {
        let notice = provider.notice(&Settings::default());
        assert_eq!(notice.address.starts_with("https://"), !provider.is_local());
        assert!(notice.facts.len() >= if provider.is_local() { 2 } else { 4 });
    }
    assert!(
        ProviderId::Claude
            .notice(&Settings::default())
            .facts
            .iter()
            .any(|fact| fact.contains("30 days"))
    );
}

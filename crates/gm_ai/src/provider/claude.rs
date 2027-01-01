//! The Messages API of Claude.

use serde_json::{Value, json};

use super::{number, text};
use crate::{HttpCall, Item, Reply, Request, Secret, Stop, ToolCall, Usage};

pub(super) const URL: &str = "https://api.anthropic.com/v1/messages";
const VERSION: &str = "2026-10-21";

pub(super) fn call(request: &Request<'_>, key: &Secret) -> HttpCall {
    let messages: Vec<Value> = request
        .items
        .iter()
        .map(|item| match item {
            Item::User(text) => json!({ "role": "user", "content": text }),
            Item::Reply(content) => json!({ "role": "assistant", "content": content }),
            // All results of one turn go back in one message.
            Item::Results(results) => {
                json!({ "role": "user", "content": results.iter().map(|result| json!({
                "type": "tool_result",
                "tool_use_id": result.id,
                "is_error": result.is_error,
                "content": result.text,
            })).collect::<Vec<_>>() })
            }
        })
        .collect();
    let mut body = json!({
        "model": request.model,
        "max_tokens": request.max_output,
        "system": request.instructions,
        "messages": messages,
        "output_config": {
            "effort": request.effort.name(),
            "format": { "type": "json_schema", "schema": request.answer },
        },
        // Lets the provider reuse its work on the part of the exchange that stays the same.
        "cache_control": { "type": "ephemeral" },
    });
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({
                    "name": tool.name,
                    "description": tool.description,
                    "input_schema": tool.input,
                    "strict": true,
                })
            })
            .collect();
    }
    HttpCall {
        url: URL,
        headers: vec![
            ("x-api-key", key.reveal().to_owned()),
            ("anthropic-version", VERSION.to_owned()),
        ],
        body,
    }
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let content = body.get("content")?.as_array()?;
    let blocks = |kind: &'static str| content.iter().filter(move |block| block["type"] == kind);
    let stop = match body.get("stop_reason")?.as_str()? {
        "end_turn" | "stop_sequence" => Stop::Answered,
        "tool_use" => Stop::WantsTools,
        "max_tokens" | "model_context_window_exceeded" => Stop::CutOff,
        "refusal" => Stop::Refused(text(body, "/stop_details/explanation")),
        "schema_enforcement_failed" => Stop::SchemaFailed,
        other => Stop::Unknown(other.to_owned()),
    };
    Some(Reply {
        // The answer is in the last block of text.
        text: blocks("text")
            .next_back()
            .map(|block| text(block, "/text"))
            .unwrap_or_default(),
        calls: blocks("tool_use")
            .map(|block| ToolCall {
                id: text(block, "/id"),
                name: text(block, "/name"),
                input: Ok(block["input"].clone()),
            })
            .collect(),
        stop,
        usage: Usage {
            input: number(body, "/usage/input_tokens"),
            cache_read: number(body, "/usage/cache_read_input_tokens"),
            cache_write: number(body, "/usage/cache_creation_input_tokens"),
            output: number(body, "/usage/output_tokens"),
            cost_micros: None,
        },
        raw: Value::Array(content.clone()),
        served_by: None,
    })
}

//! The Responses API of OpenAI, used without letting it store the exchange.

use serde_json::{Value, json};

use super::{arguments, number, text};
use crate::{HttpCall, Item, Reply, Request, Secret, Stop, ToolCall, Usage};

pub(super) const URL: &str = "https://api.openai.com/v1/responses";

pub(super) fn call(request: &Request<'_>, key: &Secret) -> HttpCall {
    let mut input = Vec::new();
    for item in request.items {
        match item {
            Item::User(text) => input.push(json!({ "role": "user", "content": text })),
            Item::Reply(Value::Array(parts)) => input.extend(parts.iter().cloned()),
            Item::Reply(other) => input.push(other.clone()),
            Item::Results(results) => input.extend(results.iter().map(|result| {
                json!({ "type": "function_call_output", "call_id": result.id, "output": result.text })
            })),
        }
    }
    let tools: Vec<Value> = request
        .tools
        .iter()
        .map(|tool| {
            json!({
                "type": "function",
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.input,
                "strict": true,
            })
        })
        .collect();
    HttpCall {
        url: URL,
        headers: vec![("authorization", format!("Bearer {}", key.reveal()))],
        body: json!({
            "model": request.model,
            "instructions": request.instructions,
            "input": input,
            "tools": tools,
            "text": { "format": { "type": "json_schema", "name": "answer", "schema": request.answer, "strict": true } },
            "reasoning": { "effort": request.effort.name() },
            "max_output_tokens": request.max_output,
            "store": false,
            // Without storage the model's reasoning has to travel with the exchange.
            "include": ["reasoning.encrypted_content"],
        }),
    }
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let output = body.get("output")?.as_array()?;
    let parts = || {
        output
            .iter()
            .filter(|item| item["type"] == "message")
            .filter_map(|item| item["content"].as_array())
            .flatten()
    };
    let calls: Vec<ToolCall> = output
        .iter()
        .filter(|item| item["type"] == "function_call")
        .map(|item| ToolCall {
            id: text(item, "/call_id"),
            name: text(item, "/name"),
            input: arguments(&text(item, "/arguments")),
        })
        .collect();
    let refusal = parts()
        .find(|part| part["type"] == "refusal")
        .map(|part| text(part, "/refusal"));
    let stop = match (
        body.get("status")?.as_str()?,
        text(body, "/incomplete_details/reason").as_str(),
    ) {
        ("incomplete", "content_filter") => {
            Stop::Refused("the provider's filter stopped the reply".into())
        }
        ("incomplete", "max_output_tokens") => Stop::CutOff,
        ("completed", _) => match refusal {
            Some(why) => Stop::Refused(why),
            None if calls.is_empty() => Stop::Answered,
            None => Stop::WantsTools,
        },
        (status, reason) => Stop::Unknown(format!("{status} {reason}")),
    };
    let cached = number(body, "/usage/input_tokens_details/cached_tokens");
    Some(Reply {
        text: parts()
            .filter(|part| part["type"] == "output_text")
            .map(|part| text(part, "/text"))
            .collect(),
        calls,
        stop,
        usage: Usage {
            input: number(body, "/usage/input_tokens").saturating_sub(cached),
            cache_read: cached,
            cache_write: 0,
            output: number(body, "/usage/output_tokens"),
            cost_micros: None,
        },
        raw: Value::Array(output.clone()),
        served_by: None,
    })
}

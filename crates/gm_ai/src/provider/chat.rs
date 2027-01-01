//! The form of OpenAI's chat API, which several providers and the local engines take.

use serde_json::{Value, json};

use super::{arguments, number, text};
use crate::{Item, Reply, Request, Stop, ToolCall, Usage};

pub(super) fn messages(request: &Request<'_>) -> Vec<Value> {
    let mut messages = vec![json!({ "role": "system", "content": request.instructions })];
    for item in request.items {
        match item {
            Item::User(text) => messages.push(json!({ "role": "user", "content": text })),
            Item::Reply(message) => messages.push(message.clone()),
            Item::Results(results) => messages.extend(results.iter().map(|result| {
                json!({ "role": "tool", "tool_call_id": result.id, "content": result.text })
            })),
        }
    }
    messages
}

pub(super) fn tools(request: &Request<'_>) -> Vec<Value> {
    let function = |tool: &crate::ToolSpec| {
        json!({ "type": "function", "function": {
            "name": tool.name,
            "description": tool.description,
            "parameters": tool.input,
            "strict": true,
        } })
    };
    request.tools.iter().map(function).collect()
}

/// How the answer has to look, for providers that can enforce a schema.
pub(super) fn answer(request: &Request<'_>) -> Value {
    json!({
        "type": "json_schema",
        "json_schema": { "name": "answer", "strict": true, "schema": request.answer },
    })
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let choice = body.pointer("/choices/0")?;
    let message = choice.get("message")?;
    let calls: Vec<ToolCall> = message
        .get("tool_calls")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|call| ToolCall {
            id: text(call, "/id"),
            name: text(call, "/function/name"),
            input: arguments(&text(call, "/function/arguments")),
        })
        .collect();
    let refusal = text(message, "/refusal");
    let stop = match choice.get("finish_reason")?.as_str()? {
        "stop" if !refusal.is_empty() => Stop::Refused(refusal),
        "stop" | "tool_calls" if !calls.is_empty() => Stop::WantsTools,
        "stop" => Stop::Answered,
        "length" => Stop::CutOff,
        "content_filter" => Stop::Refused("the provider's filter stopped the reply".into()),
        other => Stop::Unknown(other.to_owned()),
    };
    let cached = number(body, "/usage/prompt_tokens_details/cached_tokens");
    Some(Reply {
        text: text(message, "/content"),
        calls,
        stop,
        usage: Usage {
            input: number(body, "/usage/prompt_tokens").saturating_sub(cached),
            cache_read: cached,
            cache_write: 0,
            output: number(body, "/usage/completion_tokens"),
            cost_micros: None,
        },
        raw: message.clone(),
        served_by: None,
    })
}

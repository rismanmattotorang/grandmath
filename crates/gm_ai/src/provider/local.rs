//! A model on this computer. The request has the form that `gm_local` and `llama-server` take.

use serde_json::{Value, json};

use super::chat;
use crate::{Effort, HttpCall, Reply, Request, Stop};

/// Not an address. Whatever sends to the network refuses it (`GM-LOC-2`).
pub(super) const URL: &str = "local:";

/// Tokens a model may think before it answers.
fn thought(effort: Effort) -> u64 {
    match effort {
        Effort::Low => 0,
        Effort::Medium => 1_024,
        Effort::High => 4_096,
    }
}

pub(super) fn call(request: &Request<'_>) -> HttpCall {
    let mut body = json!({
        "model": request.model,
        "messages": chat::messages(request),
        "max_tokens": request.max_output,
        "thinking_budget_tokens": thought(request.effort).min(request.max_output / 2),
        "response_format": chat::answer(request),
    });
    if !request.tools.is_empty() {
        body["tools"] = chat::tools(request).into();
    }
    HttpCall {
        url: URL,
        headers: Vec::new(),
        body,
    }
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let mut reply = chat::read(body)?;
    // It costs electricity, which GrandMath does not count.
    reply.usage.cost_micros = Some(0);
    reply.stop = match reply.stop {
        Stop::Unknown(why) if why == "loop" => Stop::Looped,
        Stop::Unknown(why) if why == "form" => Stop::SchemaFailed,
        stop => stop,
    };
    Some(reply)
}

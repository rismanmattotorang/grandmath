//! OpenRouter, which passes requests on to many hosts.

use serde_json::{Value, json};

use super::{arguments, number, text};
use crate::{HttpCall, Item, Reply, Request, Secret, Stop, ToolCall, Usage};

pub(super) const URL: &str = "https://openrouter.ai/api/v1/chat/completions";

pub(super) fn call(request: &Request<'_>, key: &Secret, allow_data_collection: bool) -> HttpCall {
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
    let mut body = json!({
        "model": request.model,
        "messages": messages,
        "max_tokens": request.max_output,
        "reasoning": { "effort": request.effort.name() },
        "response_format": {
            "type": "json_schema",
            "json_schema": { "name": "answer", "strict": true, "schema": request.answer },
        },
        "provider": {
            // Otherwise a request may reach a host that ignores the tools or the schema.
            "require_parameters": true,
            "data_collection": if allow_data_collection { "allow" } else { "deny" },
        },
    });
    if !request.tools.is_empty() {
        body["tools"] = request
            .tools
            .iter()
            .map(|tool| {
                json!({ "type": "function", "function": {
                "name": tool.name,
                "description": tool.description,
                "parameters": tool.input,
                "strict": true,
            } })
            })
            .collect();
    }
    HttpCall {
        url: URL,
        headers: vec![("authorization", format!("Bearer {}", key.reveal()))],
        body,
    }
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
            cost_micros: body
                .pointer("/usage/cost")
                .and_then(|cost| micros(&cost.to_string())),
        },
        raw: message.clone(),
        served_by: body
            .get("provider")
            .and_then(Value::as_str)
            .map(str::to_owned),
    })
}

/// Dollars written as a decimal number, in millionths, rounded up. Done on the digits, since
/// this crate does without floating point.
fn micros(dollars: &str) -> Option<u64> {
    let (number, exponent) = match dollars.split_once(['e', 'E']) {
        Some((number, exponent)) => (number, exponent.parse::<i32>().ok()?),
        None => (dollars, 0),
    };
    let (whole, fraction) = number.split_once('.').unwrap_or((number, ""));
    let digits: u128 = format!("{whole}{fraction}").parse().ok()?;
    let shift = 6 + exponent - i32::try_from(fraction.len()).ok()?;
    let power = 10_u128.checked_pow(shift.unsigned_abs())?;
    let value = if shift >= 0 {
        digits.checked_mul(power)?
    } else {
        digits.div_ceil(power)
    };
    u64::try_from(value).ok()
}

#[cfg(test)]
mod tests {
    use super::micros;

    #[test]
    fn dollars_become_millionths() {
        assert_eq!(micros("0.00014"), Some(140));
        assert_eq!(micros("1.2e-5"), Some(12));
        assert_eq!(micros("1.25e-7"), Some(1));
        assert_eq!(micros("2"), Some(2_000_000));
        assert_eq!(micros("null"), None);
    }
}

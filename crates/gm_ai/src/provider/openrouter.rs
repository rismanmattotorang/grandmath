//! OpenRouter, which passes requests on to many hosts.

use serde_json::{Value, json};

use super::chat;
use crate::{HttpCall, Reply, Request, Secret};

pub(super) const URL: &str = "https://openrouter.ai/api/v1/chat/completions";

pub(super) fn call(request: &Request<'_>, key: &Secret, allow_data_collection: bool) -> HttpCall {
    let mut body = json!({
        "model": request.model,
        "messages": chat::messages(request),
        "max_tokens": request.max_output,
        "reasoning": { "effort": request.effort.name() },
        "response_format": chat::answer(request),
        "provider": {
            // Otherwise a request may reach a host that ignores the tools or the schema.
            "require_parameters": true,
            "data_collection": if allow_data_collection { "allow" } else { "deny" },
        },
    });
    if !request.tools.is_empty() {
        body["tools"] = chat::tools(request).into();
    }
    HttpCall {
        url: URL,
        headers: vec![("authorization", format!("Bearer {}", key.reveal()))],
        body,
    }
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let mut reply = chat::read(body)?;
    reply.usage.cost_micros = body
        .pointer("/usage/cost")
        .and_then(|cost| micros(&cost.to_string()));
    reply.served_by = body
        .get("provider")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Some(reply)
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

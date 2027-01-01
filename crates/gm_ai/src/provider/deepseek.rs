//! DeepSeek. Its API keeps the input of a tool to a schema and not an answer, so the answer is
//! given with a tool too.

use serde_json::{Value, json};

use super::chat;
use crate::{HttpCall, Reply, Request, Secret, Stop};

/// Strict tools are only there under this address.
pub(super) const URL: &str = "https://api.deepseek.com/beta/chat/completions";
const ANSWER: &str = "give_answer";

pub(super) fn call(request: &Request<'_>, key: &Secret) -> HttpCall {
    let mut messages = chat::messages(request);
    if let Some(first) = messages.first_mut() {
        first["content"] = format!(
            "{}\n\nWhen you are done, give your answer by calling `{ANSWER}`, never as text.",
            request.instructions
        )
        .into();
    }
    answer_the_answers(&mut messages);
    let mut tools = chat::tools(request);
    tools.push(json!({ "type": "function", "function": {
        "name": ANSWER,
        "description": "Gives the final answer. Call it once, and nothing after it.",
        "parameters": request.answer,
        "strict": true,
    } }));
    HttpCall {
        url: URL,
        headers: vec![("authorization", format!("Bearer {}", key.reveal()))],
        body: json!({
            "model": request.model,
            "messages": messages,
            "tools": tools,
            "max_tokens": request.max_output,
            "thinking": { "type": "enabled" },
            "reasoning_effort": request.effort.name(),
        }),
    }
}

/// Each call has to be answered before the exchange goes on, also those of [`ANSWER`]: what
/// GrandMath says about an answer becomes the result of that call.
fn answer_the_answers(messages: &mut Vec<Value>) {
    let mut open: Vec<Value> = Vec::new();
    let mut written = Vec::with_capacity(messages.len());
    for mut message in messages.drain(..) {
        if message["role"] == "tool" {
            open.retain(|id| *id != message["tool_call_id"]);
        } else if let Some((last, rest)) = open.split_last() {
            for id in rest {
                written.push(json!({ "role": "tool", "tool_call_id": id, "content": "Not run." }));
            }
            message =
                json!({ "role": "tool", "tool_call_id": last, "content": message["content"] });
            open.clear();
        }
        let calls = message["tool_calls"].as_array().into_iter().flatten();
        open.extend(calls.map(|call| call["id"].clone()));
        written.push(message);
    }
    *messages = written;
}

pub(super) fn read(body: &Value) -> Option<Reply> {
    let mut reply = chat::read(body)?;
    if let Some(answer) = reply.calls.iter().find(|call| call.name == ANSWER) {
        reply.text = match &answer.input {
            Ok(input) => input.to_string(),
            Err(text) => text.clone(),
        };
        reply.calls.clear();
        reply.stop = Stop::Answered;
    }
    Some(reply)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Item;

    #[test]
    fn what_is_said_about_an_answer_is_the_result_of_its_call() {
        let calls = |ids: &[&str]| -> Vec<Value> {
            ids.iter()
                .map(|id| json!({ "id": id, "function": { "name": ANSWER, "arguments": "{}" } }))
                .collect()
        };
        let items = [
            Item::User("q".into()),
            Item::Reply(json!({ "role": "assistant", "tool_calls": calls(&["a", "b"]) })),
            Item::User("not yet".into()),
        ];
        let call = call(
            &Request {
                model: "m",
                effort: crate::Effort::Low,
                instructions: "i",
                tools: &[],
                items: &items,
                answer: &json!({ "type": "object" }),
                max_output: 1,
            },
            &Secret::new("k").unwrap(),
        );
        let messages = call.body["messages"].as_array().unwrap();
        let roles: Vec<_> = messages
            .iter()
            .map(|it| it["role"].as_str().unwrap())
            .collect();
        assert_eq!(roles, ["system", "user", "assistant", "tool", "tool"]);
        assert_eq!(messages[4]["content"], "not yet");
    }
}

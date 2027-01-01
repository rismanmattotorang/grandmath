//! Writes an exchange the way the model was trained to read it.
//!
//! The request has the form of the OpenAI chat API, which `llama-server` also takes. Marks
//! such as `<|im_start|>` are written by this file only. The same letters in a question, a
//! repository or a tool's result stay letters, so no text can pretend to be an instruction.

use serde_json::Value;
use smiley_core::template::Template;
use smiley_core::tokenizer::Tokenizer;

/// A prompt, piece by piece.
struct Prompt<'a> {
    tokenizer: &'a Tokenizer,
    tokens: Vec<u32>,
}

impl Prompt<'_> {
    fn mark(&mut self, text: &str) {
        self.tokenizer.encode_into(text, &mut self.tokens);
    }

    fn text(&mut self, text: &str) {
        self.tokenizer.encode_plain(text, &mut self.tokens);
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PromptError {
    #[error("the request has no messages")]
    NoMessages,
    #[error("this kind of model cannot hold a conversation with GrandMath yet")]
    Template,
}

fn content(message: &Value) -> &str {
    message["content"].as_str().unwrap_or_default()
}

/// The tokens of a request, up to where the model's reply begins.
pub fn write(
    tokenizer: &Tokenizer,
    template: Template,
    request: &Value,
    thinking: bool,
) -> Result<Vec<u32>, PromptError> {
    if template == Template::Llama3 {
        return Err(PromptError::Template);
    }
    let messages = request["messages"]
        .as_array()
        .filter(|messages| !messages.is_empty())
        .ok_or(PromptError::NoMessages)?;
    let mut prompt = Prompt {
        tokenizer,
        tokens: Vec::new(),
    };
    let (system, rest) = match messages.split_first() {
        Some((first, rest)) if first["role"] == "system" => (content(first), rest),
        _ => ("", messages.as_slice()),
    };
    prompt.mark("<|im_start|>system\n");
    prompt.text(system);
    if let Some(tools) = request["tools"].as_array().filter(|it| !it.is_empty()) {
        prompt.text(
            "\n\n# Tools\n\nYou may call one or more functions to assist with the user query.\n\n\
             You are provided with function signatures within <tools></tools> XML tags:\n<tools>",
        );
        for tool in tools {
            prompt.text(&format!("\n{tool}"));
        }
        prompt.text(
            "\n</tools>\n\nFor each function call, return a json object with function name and \
             arguments within ",
        );
        prompt.mark("<tool_call></tool_call>");
        prompt.text(" XML tags:\n");
        prompt.mark("<tool_call>");
        prompt.text("\n{\"name\": <function-name>, \"arguments\": <args-json-object>}\n");
        prompt.mark("</tool_call>");
    }
    if let Some(schema) = request.pointer("/response_format/json_schema/schema") {
        prompt.text("\n\n# Answer\n\nYour answer is one JSON object of this form:\n");
        prompt.text(&outline(schema, schema, 0));
    }
    prompt.mark("<|im_end|>\n");

    let mut after_tool = false;
    for message in rest {
        let role = message["role"].as_str().unwrap_or_default();
        if after_tool && role != "tool" {
            prompt.mark("<|im_end|>\n");
        }
        match role {
            "assistant" => {
                prompt.mark("<|im_start|>assistant\n");
                prompt.text(content(message));
                for call in message["tool_calls"].as_array().into_iter().flatten() {
                    let name = &call["function"]["name"];
                    let arguments = call["function"]["arguments"].as_str().unwrap_or("{}");
                    prompt.mark("<tool_call>");
                    prompt.text(&format!(
                        "\n{{\"name\": {name}, \"arguments\": {arguments}}}\n"
                    ));
                    prompt.mark("</tool_call>");
                }
                prompt.mark("<|im_end|>\n");
            }
            "tool" => {
                if !after_tool {
                    prompt.mark("<|im_start|>user");
                }
                prompt.mark("\n<tool_response>\n");
                prompt.text(content(message));
                prompt.mark("\n</tool_response>");
            }
            _ => {
                prompt.mark("<|im_start|>user\n");
                prompt.text(content(message));
                prompt.mark("<|im_end|>\n");
            }
        }
        after_tool = role == "tool";
    }
    if after_tool {
        prompt.mark("<|im_end|>\n");
    }
    prompt.mark("<|im_start|>assistant\n");
    // Opened here for every model that thinks: the guide ends the thought, never begins one.
    prompt.mark(if thinking {
        "<think>\n"
    } else {
        template.assistant_open(false)
    });
    Ok(prompt.tokens)
}

/// A schema in a short form that a small model reads more easily than JSON schema, and that
/// takes a third of the tokens.
fn outline(schema: &Value, root: &Value, depth: usize) -> String {
    // A form that contains itself is described once.
    const DEEPEST: usize = 6;
    if let Some(target) = schema["$ref"]
        .as_str()
        .and_then(|reference| root.pointer(reference.strip_prefix('#')?))
    {
        return if depth > DEEPEST {
            "…".into()
        } else {
            outline(target, root, depth)
        };
    }
    let join = |choices: &[Value]| {
        let choices: Vec<String> = choices
            .iter()
            .map(|choice| outline(choice, root, depth + 1))
            .collect();
        choices.join(" | ")
    };
    if let Some(choices) = schema["anyOf"].as_array() {
        return join(choices);
    }
    if let Some(value) = schema.get("const") {
        return value.to_string();
    }
    if let Some(values) = schema["enum"].as_array() {
        let values: Vec<String> = values.iter().map(Value::to_string).collect();
        return values.join(" | ");
    }
    match &schema["type"] {
        Value::Array(kinds) => {
            let names: Vec<&str> = kinds.iter().filter_map(Value::as_str).collect();
            names.join(" | ")
        }
        Value::String(kind) if kind == "array" => {
            format!("[{}, ...]", outline(&schema["items"], root, depth + 1))
        }
        Value::String(kind) if kind == "object" => {
            let indent = "  ".repeat(depth + 1);
            let mut text = "{".to_owned();
            let fields = schema["properties"].as_object();
            for (name, field) in fields.into_iter().flatten() {
                let form = outline(field, root, depth + 1);
                text.push_str(&format!("\n{indent}\"{name}\": {form}"));
                if let Some(about) = field["description"].as_str() {
                    text.push_str(&format!("  // {}", about.replace('\n', " ")));
                }
            }
            text.push_str(&format!("\n{}}}", "  ".repeat(depth)));
            text
        }
        Value::String(kind) => kind.clone(),
        _ => "value".into(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_schema_is_outlined_with_what_its_fields_mean() {
        let schema = json!({
            "type": "object",
            "properties": {
                "names": { "type": "array", "items": { "type": "string" }, "description": "At most\nfive." },
                "next": { "anyOf": [{ "$ref": "#" }, { "type": "null" }] },
            },
        });
        let text = outline(&schema, &schema, 0);
        assert!(text.starts_with("{\n  \"names\": [string, ...]  // At most five.\n"));
        assert!(text.contains("…") && text.ends_with("| null\n}"), "{text}");
    }
}

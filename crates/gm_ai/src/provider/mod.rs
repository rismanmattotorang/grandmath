//! The providers. Each is two pure functions, from a request to JSON and from JSON to
//! a reply, so that all of it can be tested without a key.

mod chat;
mod claude;
mod deepseek;
mod local;
mod openai;
mod openrouter;

use serde_json::Value;

use crate::{HttpCall, ProviderId, Reply, Request, Secret, Settings};

/// What the learner reads before the first request to a provider (`GM-AI-2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub provider: ProviderId,
    pub address: &'static str,
    /// One fact per entry.
    pub facts: Vec<String>,
}

impl ProviderId {
    pub fn notice(self, settings: &Settings) -> Notice {
        let (address, own) = match self {
            Self::Local => {
                return Notice {
                    provider: self,
                    address: "this computer",
                    facts: vec![
                        "Everything stays on this computer. No question, file or note is sent anywhere.".into(),
                        "Only the model itself is downloaded, once, from Hugging Face.".into(),
                    ],
                };
            }
            Self::Claude => (
                claude::URL,
                "Anthropic keeps requests to claude-opus-5-6 for 30 days. It does not offer this model without that.",
            ),
            Self::OpenAi => (
                openai::URL,
                "GrandMath asks OpenAI not to store the exchange. OpenAI may still keep it for up to 30 days to look for abuse.",
            ),
            Self::DeepSeek => (
                deepseek::URL,
                "DeepSeek stores what it gets in China. Its privacy policy allows training on it, and lets you object by mail.",
            ),
            Self::OpenRouter if settings.openrouter_allow_data_collection => (
                openrouter::URL,
                "OpenRouter passes your request on to another company, which may keep it or train on it, as you allowed in the settings.",
            ),
            Self::OpenRouter => (
                openrouter::URL,
                "OpenRouter passes your request on to another company. GrandMath allows only those that say they do not collect data.",
            ),
        };
        Notice {
            provider: self,
            address,
            facts: vec![
                "Your question is sent, with the Lean or Rust code it is about and the parts of the library the assistant looks up.".into(),
                "In an exercise, your attempt is sent too. Your other notes and your learning record are not.".into(),
                own.into(),
                format!("{} charges your account for each request. Nothing is sent until you ask for something.", self.label()),
            ],
        }
    }

    pub(crate) fn call(self, request: &Request<'_>, key: &Secret, settings: &Settings) -> HttpCall {
        match self {
            Self::Local => local::call(request),
            Self::Claude => claude::call(request, key),
            Self::OpenAi => openai::call(request, key),
            Self::DeepSeek => deepseek::call(request, key),
            Self::OpenRouter => {
                openrouter::call(request, key, settings.openrouter_allow_data_collection)
            }
        }
    }

    pub(crate) fn read(self, body: &str) -> Result<Reply, String> {
        let body: Value = serde_json::from_str(body)
            .map_err(|error| format!("the reply is not JSON: {error}"))?;
        match self {
            Self::Local => local::read(&body),
            Self::Claude => claude::read(&body),
            Self::OpenAi => openai::read(&body),
            Self::DeepSeek => deepseek::read(&body),
            Self::OpenRouter => openrouter::read(&body),
        }
        .ok_or_else(|| "the reply does not have the expected form".to_owned())
    }

    /// The provider's own words about a failed request.
    pub(crate) fn error(body: &str) -> String {
        let parsed: Option<Value> = serde_json::from_str(body).ok();
        parsed
            .as_ref()
            .and_then(|body| body.pointer("/error/message")?.as_str())
            .map_or_else(
                || body.chars().take(300).collect(),
                |message| message.chars().take(600).collect(),
            )
    }
}

fn text(value: &Value, pointer: &str) -> String {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

fn number(value: &Value, pointer: &str) -> u64 {
    value.pointer(pointer).and_then(Value::as_u64).unwrap_or(0)
}

/// Arguments that arrive as JSON inside a string.
fn arguments(text: &str) -> Result<Value, String> {
    serde_json::from_str(if text.trim().is_empty() { "{}" } else { text })
        .map_err(|_| text.to_owned())
}

#[cfg(test)]
mod tests;

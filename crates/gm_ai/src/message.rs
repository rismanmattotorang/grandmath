//! What is said between GrandMath and a model, without the details of a provider.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One entry of an exchange. Entries are only ever added (`SPECS.md`, section 8.5).
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    User(String),
    /// The model's reply as the provider sent it, which must go back unchanged.
    Reply(Value),
    Results(Vec<ToolResult>),
}

/// A tool as the model sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input: Value,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    /// The input, or the text that could not be read as JSON.
    pub input: Result<Value, String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolResult {
    pub id: String,
    pub text: String,
    pub is_error: bool,
}

/// One request. Instructions and tools stay the same throughout an exchange, which lets a
/// provider reuse its work on them.
#[derive(Debug)]
pub struct Request<'a> {
    pub model: &'a str,
    pub effort: crate::Effort,
    pub instructions: &'a str,
    pub tools: &'a [ToolSpec],
    pub items: &'a [Item],
    /// The JSON schema of the final answer.
    pub answer: &'a Value,
    pub max_output: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reply {
    pub text: String,
    pub calls: Vec<ToolCall>,
    pub stop: Stop,
    pub usage: Usage,
    pub raw: Value,
    /// Who answered, where a provider passes requests on to others.
    pub served_by: Option<String>,
}

/// Why a reply ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    Answered,
    WantsTools,
    CutOff,
    Refused(String),
    /// The provider could not make the answer fit the schema.
    SchemaFailed,
    /// The model said the same thing again and again, and was stopped.
    Looped,
    Unknown(String),
}

/// Tokens, and money in millionths of a dollar where the provider or a price list gives it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    /// Input that was not read from a cache.
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub cost_micros: Option<u64>,
}

impl Usage {
    /// The sum. The cost is unknown as soon as one part of it is.
    #[must_use]
    pub fn plus(self, other: Self) -> Self {
        Self {
            input: self.input + other.input,
            cache_read: self.cache_read + other.cache_read,
            cache_write: self.cache_write + other.cache_write,
            output: self.output + other.output,
            cost_micros: self.cost_micros.zip(other.cost_micros).map(|(a, b)| a + b),
        }
    }

    /// Nothing used yet, which costs nothing.
    pub fn none() -> Self {
        Self {
            cost_micros: Some(0),
            ..Self::default()
        }
    }
}

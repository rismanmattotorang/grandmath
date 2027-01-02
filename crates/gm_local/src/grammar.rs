//! Answers that always fit their schema.
//!
//! A JSON schema becomes a grammar over bytes. While the model writes, [`State`] knows which
//! bytes may come next, so a token that would break the form is never taken. A small model
//! then cannot forget a bracket, invent a field or name a tool that does not exist.
//!
//! The schemas are those of `gm_ai`: objects with fixed fields, arrays, strings, integers,
//! booleans, choices and references. Anything else is refused when the grammar is made, and
//! not while the model writes.

use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

/// Which bytes a terminal accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Bytes([u128; 2]);

impl Bytes {
    const NONE: Self = Self([0; 2]);

    fn with(mut self, range: std::ops::RangeInclusive<u8>) -> Self {
        for byte in range {
            self.0[usize::from(byte >> 7)] |= 1 << (byte & 127);
        }
        self
    }

    fn without(mut self, byte: u8) -> Self {
        self.0[usize::from(byte >> 7)] &= !(1 << (byte & 127));
        self
    }

    fn has(self, byte: u8) -> bool {
        self.0[usize::from(byte >> 7)] >> (byte & 127) & 1 == 1
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Symbol {
    Byte(Bytes),
    Rule(u32),
}

type Sequence = Vec<Symbol>;

/// What a text may look like.
#[derive(Debug, Default)]
pub struct Grammar {
    /// Each rule is a choice between sequences. Rule 0 is the whole text.
    rules: Vec<Vec<Sequence>>,
}

/// A tool as the grammar needs it.
pub struct Tool<'a> {
    pub name: &'a str,
    pub input: &'a Value,
}

/// How a call of a tool is written by the models that GrandMath offers.
pub const CALL_OPENS: &str = "<tool_call>\n";
pub const CALL_CLOSES: &str = "\n</tool_call>";

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("this schema cannot be enforced: {0}")]
pub struct Unsupported(String);

impl Grammar {
    /// An answer in the form of `answer`, or a call of one of the tools.
    pub fn of_reply(answer: &Value, tools: &[Tool<'_>]) -> Result<Self, Unsupported> {
        let mut maker = Maker::new();
        let mut choices = vec![vec![maker.schema(answer, answer)?]];
        for tool in tools {
            let name = Value::from(tool.name);
            let mut call = text(&format!("{CALL_OPENS}{{\"name\": {name}, \"arguments\": "));
            call.push(maker.schema(tool.input, tool.input)?);
            call.extend(text(&format!("}}{CALL_CLOSES}")));
            choices.push(call);
        }
        maker.grammar.rules[0] = choices;
        Ok(maker.grammar)
    }

    pub fn start(self: &Arc<Self>) -> State {
        let mut state = State {
            grammar: self.clone(),
            stacks: Vec::new(),
            may_end: false,
        };
        let root = Arc::new(Stack {
            top: Symbol::Rule(0),
            below: None,
        });
        state.open(Some(root));
        state
    }
}

fn text(text: &str) -> Sequence {
    text.bytes()
        .map(|byte| Symbol::Byte(Bytes::NONE.with(byte..=byte)))
        .collect()
}

struct Maker {
    grammar: Grammar,
    references: HashMap<(usize, String), u32>,
    space: u32,
    string: u32,
    integer: u32,
}

impl Maker {
    fn new() -> Self {
        let mut maker = Self {
            grammar: Grammar {
                rules: vec![Vec::new()],
            },
            references: HashMap::new(),
            space: 0,
            string: 0,
            integer: 0,
        };
        // One space is how the models write JSON. More would let them fill an answer with it.
        maker.space = maker.rule(vec![text(" "), Vec::new()]);
        maker.string = maker.string_rule();
        let digits = maker.rule(Vec::new());
        let digit = Symbol::Byte(Bytes::NONE.with(b'0'..=b'9'));
        maker.grammar.rules[digits as usize] = vec![vec![digit, Symbol::Rule(digits)], Vec::new()];
        let first = Symbol::Byte(Bytes::NONE.with(b'1'..=b'9'));
        let positive = vec![first, Symbol::Rule(digits)];
        let mut negative = text("-");
        negative.extend(&positive);
        maker.integer = maker.rule(vec![text("0"), positive, negative]);
        maker
    }

    fn rule(&mut self, choices: Vec<Sequence>) -> u32 {
        self.grammar.rules.push(choices);
        u32::try_from(self.grammar.rules.len() - 1).unwrap_or(u32::MAX)
    }

    /// A JSON string of whole UTF-8 characters.
    fn string_rule(&mut self) -> u32 {
        let rest = self.rule(Vec::new());
        let set = |range| Symbol::Byte(Bytes::NONE.with(range));
        let plain = Bytes::NONE
            .with(0x20..=0x7f)
            .without(b'"')
            .without(b'\\')
            .without(0x7f);
        let tail = set(0x80..=0xbf);
        let hex = Symbol::Byte(
            Bytes::NONE
                .with(b'0'..=b'9')
                .with(b'a'..=b'f')
                .with(b'A'..=b'F'),
        );
        let hex_not_d = Symbol::Byte(
            Bytes::NONE
                .with(b'0'..=b'9')
                .with(b'a'..=b'f')
                .with(b'A'..=b'F')
                .without(b'd')
                .without(b'D'),
        );
        let escaped = b"\"\\/bfnrt"
            .iter()
            .fold(Bytes::NONE, |set, &byte| set.with(byte..=byte));
        let go_on = Symbol::Rule(rest);
        let backslash = text("\\")[0];
        let u = text("u")[0];
        self.grammar.rules[rest as usize] = vec![
            text("\""),
            vec![Symbol::Byte(plain), go_on],
            vec![backslash, Symbol::Byte(escaped), go_on],
            // Halves of a pair (\uD800 to \uDFFF) alone are not a character.
            vec![backslash, u, hex_not_d, hex, hex, hex, go_on],
            vec![set(0xc2..=0xdf), tail, go_on],
            vec![set(0xe0..=0xe0), set(0xa0..=0xbf), tail, go_on],
            vec![set(0xe1..=0xec), tail, tail, go_on],
            vec![set(0xed..=0xed), set(0x80..=0x9f), tail, go_on],
            vec![set(0xee..=0xef), tail, tail, go_on],
            vec![set(0xf0..=0xf0), set(0x90..=0xbf), tail, tail, go_on],
            vec![set(0xf1..=0xf3), tail, tail, tail, go_on],
            vec![set(0xf4..=0xf4), set(0x80..=0x8f), tail, tail, go_on],
        ];
        let mut string = text("\"");
        string.push(go_on);
        self.rule(vec![string])
    }

    fn schema(&mut self, schema: &Value, root: &Value) -> Result<Symbol, Unsupported> {
        let refuse = |why: &str| Err(Unsupported(why.to_owned()));
        if let Some(reference) = schema.get("$ref").and_then(Value::as_str) {
            let key = (std::ptr::from_ref(root) as usize, reference.to_owned());
            if let Some(&rule) = self.references.get(&key) {
                return Ok(Symbol::Rule(rule));
            }
            let target = reference
                .strip_prefix('#')
                .and_then(|pointer| root.pointer(pointer))
                .ok_or_else(|| Unsupported(format!("{reference} leads nowhere")))?;
            let rule = self.rule(Vec::new());
            self.references.insert(key, rule);
            let target = self.schema(target, root)?;
            self.grammar.rules[rule as usize] = vec![vec![target]];
            return Ok(Symbol::Rule(rule));
        }
        if let Some(choices) = schema.get("anyOf").and_then(Value::as_array) {
            let mut made = Vec::with_capacity(choices.len());
            for choice in choices {
                made.push(vec![self.schema(choice, root)?]);
            }
            return Ok(Symbol::Rule(self.rule(made)));
        }
        if let Some(value) = schema.get("const") {
            return Ok(Symbol::Rule(self.rule(vec![text(&value.to_string())])));
        }
        if let Some(values) = schema.get("enum").and_then(Value::as_array) {
            let values = values.iter().map(|value| text(&value.to_string()));
            let values = values.collect();
            return Ok(Symbol::Rule(self.rule(values)));
        }
        match schema.get("type") {
            Some(Value::String(kind)) => self.kind(kind, schema, root),
            Some(Value::Array(kinds)) => {
                let mut made = Vec::with_capacity(kinds.len());
                for kind in kinds {
                    let kind = kind.as_str().unwrap_or_default();
                    made.push(vec![self.kind(kind, schema, root)?]);
                }
                Ok(Symbol::Rule(self.rule(made)))
            }
            _ => refuse("a part has no type"),
        }
    }

    fn kind(&mut self, kind: &str, schema: &Value, root: &Value) -> Result<Symbol, Unsupported> {
        let space = Symbol::Rule(self.space);
        let rule = match kind {
            "string" => self.string,
            "integer" => self.integer,
            "boolean" => self.rule(vec![text("true"), text("false")]),
            "null" => self.rule(vec![text("null")]),
            "array" => {
                let items = schema
                    .get("items")
                    .ok_or_else(|| Unsupported("a list does not say of what".into()))?;
                let item = self.schema(items, root)?;
                let more = self.rule(Vec::new());
                let mut next = text(",");
                next.extend([space, item, Symbol::Rule(more)]);
                self.grammar.rules[more as usize] = vec![text("]"), next];
                let mut full = text("[");
                full.extend([item, Symbol::Rule(more)]);
                self.rule(vec![text("[]"), full])
            }
            "object" => {
                let mut sequence = text("{");
                let fields = schema.get("properties").and_then(Value::as_object);
                for (index, (name, field)) in fields.into_iter().flatten().enumerate() {
                    if index > 0 {
                        sequence.extend(text(","));
                        sequence.push(space);
                    }
                    sequence.extend(text(&format!("{}:", Value::from(name.as_str()))));
                    sequence.push(space);
                    sequence.push(self.schema(field, root)?);
                }
                sequence.extend(text("}"));
                self.rule(vec![sequence])
            }
            other => return Err(Unsupported(format!("the type {other:?}"))),
        };
        Ok(Symbol::Rule(rule))
    }
}

#[derive(Debug, PartialEq, Eq, Hash)]
struct Stack {
    top: Symbol,
    below: Option<Arc<Stack>>,
}

/// Where a text stands. Every stack is one way to read what was written so far; its top is
/// always a set of bytes.
#[derive(Clone, Debug)]
pub struct State {
    grammar: Arc<Grammar>,
    stacks: Vec<Arc<Stack>>,
    may_end: bool,
}

impl State {
    /// Replaces a rule at the top by its choices until only bytes are on top.
    fn open(&mut self, stack: Option<Arc<Stack>>) {
        let mut waiting = vec![stack];
        while let Some(stack) = waiting.pop() {
            let Some(stack) = stack else {
                self.may_end = true;
                continue;
            };
            match stack.top {
                Symbol::Byte(_) => {
                    if !self.stacks.contains(&stack) {
                        self.stacks.push(stack);
                    }
                }
                Symbol::Rule(rule) => {
                    for choice in &self.grammar.rules[rule as usize] {
                        let whole = choice.iter().rev().fold(stack.below.clone(), |below, top| {
                            Some(Arc::new(Stack { top: *top, below }))
                        });
                        waiting.push(whole);
                    }
                }
            }
        }
    }

    /// Takes a byte. False when it does not fit; the state is of no use then.
    fn push(&mut self, byte: u8) -> bool {
        self.may_end = false;
        for stack in std::mem::take(&mut self.stacks) {
            if matches!(stack.top, Symbol::Byte(bytes) if bytes.has(byte)) {
                self.open(stack.below.clone());
            }
        }
        self.may_end || !self.stacks.is_empty()
    }

    /// The state after some more bytes, or nothing when they do not fit.
    #[must_use]
    pub fn after(&self, bytes: &[u8]) -> Option<Self> {
        let (&first, _) = bytes.split_first()?;
        if !self.accepts(first) {
            return None;
        }
        let mut state = self.clone();
        bytes.iter().all(|&byte| state.push(byte)).then_some(state)
    }

    /// Whether this byte may come next.
    pub fn accepts(&self, byte: u8) -> bool {
        self.stacks
            .iter()
            .any(|stack| matches!(stack.top, Symbol::Byte(bytes) if bytes.has(byte)))
    }

    /// Whether the text may end here.
    pub fn may_end(&self) -> bool {
        self.may_end
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn answer() -> Value {
        json!({
            "type": "object",
            "properties": {
                "level": { "enum": ["idea", "step"] },
                "lines": { "type": "array", "items": { "$ref": "#/$defs/Line" } },
                "unable": { "type": ["string", "null"] },
            },
            "$defs": { "Line": {
                "type": "object",
                "properties": {
                    "below": { "anyOf": [{ "$ref": "#/$defs/Line" }, { "type": "null" }] },
                    "count": { "type": "integer" },
                },
            } },
        })
    }

    fn fits(text: &str) -> bool {
        let search = json!({ "type": "object", "properties": { "words": { "type": "string" } } });
        let tools = [Tool {
            name: "search_library",
            input: &search,
        }];
        let grammar = Arc::new(Grammar::of_reply(&answer(), &tools).unwrap());
        let end = grammar.start().after(text.as_bytes());
        end.is_some_and(|state| state.may_end())
    }

    #[test]
    fn accepts_answers_and_calls_of_the_right_form() {
        for text in [
            r#"{"level": "idea", "lines": [], "unable": null}"#,
            r#"{"level":"step","lines":[{"below":{"below":null,"count":-12},"count":0}],"unable":"∀ ε, \"so\" \\ \u00e9 𝔸"}"#,
            "<tool_call>\n{\"name\": \"search_library\", \"arguments\": {\"words\": \"gcd\"}}\n</tool_call>",
        ] {
            assert!(fits(text), "{text}");
        }
    }

    #[test]
    fn refuses_everything_else() {
        for text in [
            "",
            "Sure! {",
            r#"{"level": "answer", "lines": [], "unable": null}"#,
            r#"{"level": "idea", "lines": []}"#,
            r#"{"level": "idea", "lines": [], "unable": null} "#,
            r#"{"level": "idea", "lines": [{"below": null, "count": 012}], "unable": null}"#,
            "{\"level\": \"idea\", \"lines\": [], \"unable\": \"two\nlines\"}",
            r#"{"level": "idea", "lines": [], "unable": "\ud83d"}"#,
            "<tool_call>\n{\"name\": \"shell\", \"arguments\": {}}\n</tool_call>",
        ] {
            assert!(!fits(text), "{text}");
        }
    }

    #[test]
    fn what_cannot_be_enforced_is_refused_at_once() {
        for schema in [
            json!({}),
            json!({ "type": "number" }),
            json!({ "$ref": "#/$defs/No" }),
        ] {
            assert!(Grammar::of_reply(&schema, &[]).is_err());
        }
    }

    #[test]
    fn a_character_that_is_cut_in_two_is_still_a_way_on() {
        let grammar = Arc::new(Grammar::of_reply(&json!({ "type": "string" }), &[]).unwrap());
        let half = grammar.start().after(b"\"\xe2\x88").unwrap();
        assert!(!half.accepts(b'"') && half.after(b"\x80\"").unwrap().may_end());
    }
}

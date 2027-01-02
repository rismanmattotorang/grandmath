//! A14, ask anything: an open question in a conversation.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::explain::{SaidSentence, resolve};
use super::finish::{NEAR, looked_up};
use super::{Sentence, unable};
use crate::desk::Desk;
use crate::library::{Declaration, Library, hints};
use crate::shown::data;
use crate::{Brief, Ending, Judgement, Task, Tools};

/// A question that was answered before in the same conversation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Turn {
    pub question: String,
    pub answer: String,
}

/// An open question, with what it may refer to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Question<'a> {
    pub words: &'a str,
    /// The conversation so far, the oldest first.
    pub earlier: &'a [Turn],
    /// The declaration at the learner's cursor, by its full name.
    pub at_cursor: Option<&'a str>,
    /// The learner is solving an exercise, so the answer must not do it for them
    /// (`GM-AGT-32`).
    pub in_exercise: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Reply {
    pub sentences: Vec<Sentence>,
    /// Lean code that shows what was said.
    pub example: Option<Example>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Example {
    pub code: String,
    pub checked: Checked,
}

/// What Lean made of an example. That it compiles does not mean that it proves anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Checked {
    Compiles,
    /// It compiles, and something in it has no proof.
    Unfinished,
    Wrong,
    /// Lean is not available here.
    Not,
}

impl Reply {
    /// The words alone, as the next question of the conversation gets them.
    pub fn words(&self) -> String {
        let sentences = self.sentences.iter().map(|it| it.text.as_str());
        let mut text = sentences.collect::<Vec<&str>>().join(" ");
        if let Some(example) = &self.example {
            text.push('\n');
            text.push_str(&example.code);
        }
        text
    }
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    sentences: Vec<SaidSentence>,
    /// A complete Lean file, only if the learner asks to see code. Otherwise null.
    example: Option<String>,
}

const ASK: &str = "\
Answer the learner's question. It is part of a conversation: what was said before is given, and the question may refer to it.
The first sentence answers the question. Then say why, with a small example where it helps. Use at most 10 sentences, and fewer for a small question.
Some declarations of the open library are looked up for you already, by words alone, so most of them may have nothing to do with the question. Use the tools when you need others.
A sentence about this library names the declarations or lines it rests on in `links`, as full names. A sentence from general knowledge has `general` set to true and no links.
If the learner asks whether something is true, say what is known and from where. Only Lean can settle it, and the learner can let it: with Test a guess.
Set `example` to null unless the learner asks to see code. If they do, it is a complete Lean 4 file that compiles by itself: it imports the `module` of every declaration that it takes from this library, or defines what it needs.";

/// Added while the learner solves an exercise.
const EXERCISE: &str = "
The learner is solving an exercise. Explain ideas, definitions and declarations. Do not write its proof or the next step of it, also when asked: say that its lesson has hints. Set `example` to null.";

/// How much of a conversation goes into the next question.
const TURNS: usize = 6;
const LONGEST_TURN: usize = 1_500;
/// How often an example may come back from Lean before the answer is shown without one that
/// compiles.
const EXAMPLES: usize = 2;

/// Answers an open question (A14).
pub async fn ask(task: &mut Task, desk: &Desk, question: &Question<'_>) -> Result<Reply, Ending> {
    let library = desk.library.clone();
    let mut asked = String::new();
    let from = question.earlier.len().saturating_sub(TURNS);
    for turn in &question.earlier[from..] {
        let answer: String = turn.answer.chars().take(LONGEST_TURN).collect();
        asked += &data("asked before", &turn.question);
        asked += &data("answered before", &answer);
    }
    let here = question
        .at_cursor
        .and_then(|name| library.declaration(name));
    if let Some(declaration) = &here {
        asked += &data(
            "the declaration at the learner's cursor, which the question may be about",
            &json!(declaration).to_string(),
        );
    }
    let mut near = near(library.as_ref(), question);
    near.retain(|found| here.as_ref().is_none_or(|here| here.name != found.name));
    asked += &looked_up(&near);
    asked += &data("the learner's question", question.words);
    let brief = Brief {
        instructions: if question.in_exercise {
            [ASK, EXERCISE].concat()
        } else {
            ASK.into()
        },
        question: asked,
    };
    let tools = Tools::reading(desk).with_topics(desk);
    let mut returned = 0;
    task.converse(brief, &tools, async |answer: Answer, _| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let sentences = resolve(answer.sentences, library.as_ref());
        if sentences.is_empty() {
            return Ok(Judgement::back("empty", "The answer has no sentences."));
        }
        // Code does not rest on the model's word.
        let code = answer.example.filter(|_| !question.in_exercise);
        let code = code.map(|code| unfenced(&code));
        let example = match code.filter(|code| !code.is_empty()) {
            None => None,
            Some(code) => {
                let (checked, why) = check(desk, &code).await;
                if checked == Checked::Wrong && returned < EXAMPLES {
                    returned += 1;
                    let hints = hints(library.as_ref(), &why);
                    return Ok(Judgement::back(
                        "example",
                        format!("Lean does not accept the example:\n{why}\n{hints}Correct it, or set `example` to null."),
                    ));
                }
                Some(Example { code, checked })
            }
        };
        Ok(Judgement::Accept(Reply { sentences, example }))
    })
    .await
}

/// What the question names, and what a search finds for it. A short follow-up such as "why?"
/// says little, so the question before it is searched too.
fn near(library: &dyn Library, question: &Question<'_>) -> Vec<Declaration> {
    let mut near: Vec<Declaration> = question
        .words
        .split_whitespace()
        .map(|word| word.trim_matches(|letter: char| !letter.is_alphanumeric() && letter != '_'))
        .filter(|word| word.contains(['.', '_']))
        .filter_map(|word| library.declaration(word))
        .collect();
    let before = question.earlier.last().map(|turn| turn.question.as_str());
    for (words, most) in
        std::iter::once((question.words, NEAR)).chain(before.map(|it| (it, NEAR / 2)))
    {
        near.extend(library.search(words, most));
    }
    let mut seen = std::collections::BTreeSet::new();
    near.retain(|found| seen.insert(found.name.clone()));
    near.truncate(NEAR);
    near
}

async fn check(desk: &Desk, code: &str) -> (Checked, String) {
    let Some(lean) = &desk.lean else {
        return (Checked::Not, String::new());
    };
    match lean.compile(code).await {
        Err(_) => (Checked::Not, String::new()),
        Ok(report) if report.compiles() => {
            let unfinished = report
                .messages
                .iter()
                .any(|message| message.text.contains("sorry"));
            let checked = if unfinished {
                Checked::Unfinished
            } else {
                Checked::Compiles
            };
            (checked, String::new())
        }
        Ok(report) => {
            let said = report.errors().take(4);
            let said: Vec<String> = said
                .map(|error| format!("line {}: {}", error.position.line, error.text))
                .collect();
            (Checked::Wrong, said.join("\n"))
        }
    }
}

/// Code without the marks that models put around it.
fn unfenced(code: &str) -> String {
    let code = code.trim();
    let inner = code.strip_prefix("```").and_then(|rest| {
        let (_, rest) = rest.split_once('\n')?;
        rest.trim_end().strip_suffix("```")
    });
    inner.unwrap_or(code).trim().to_owned()
}

//! A1, explain, and A10, read a claim.

use gm_scene::Status;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::unable;
use crate::desk::Desk;
use crate::library::{Declaration, Library, not_here};
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, Task, Tools};

/// What to explain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// A declaration of the open library, by its full name.
    Declaration(String),
    /// A goal as Lean prints it.
    Goal(String),
    /// A message of Lean, with the code around it.
    Error { message: String, code: String },
}

/// Who the explanation is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[default]
    New,
    Familiar,
    Expert,
}

impl Level {
    fn words(self) -> &'static str {
        match self {
            Self::New => {
                "someone who last met mathematics at school: start from a small example with numbers, and explain each symbol"
            }
            Self::Familiar => "someone with a first university course in mathematics",
            Self::Expert => "a mathematician who is new to Lean",
        }
    }
}

/// A sentence and what it rests on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Sentence {
    pub text: String,
    /// True when it is not about this library but from what the model knows.
    pub general: bool,
    pub links: Vec<Link>,
}

/// A source the model named. Without a place it did not resolve, and the sentence must be
/// shown as unsupported (`GM-AGT-15`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Link {
    pub name: String,
    pub place: Option<Place>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Place {
    pub path: String,
    pub line: usize,
}

impl Sentence {
    /// Whether the learner can look up what this sentence says.
    pub fn is_supported(&self) -> bool {
        self.general || self.links.iter().any(|link| link.place.is_some())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Explanation {
    pub sentences: Vec<Sentence>,
}

#[derive(Deserialize, JsonSchema)]
pub(super) struct SaidSentence {
    text: String,
    /// True for general knowledge, false for statements about this library.
    general: bool,
    /// Full declaration names, or `path:line`. Needed unless `general` is true.
    links: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    sentences: Vec<SaidSentence>,
}

const EXPLAIN: &str = "\
Explain one thing to the learner. First look up what you need with the tools.
Give the explanation as a list of sentences. A sentence about this library names the declarations or lines it rests on in `links`. A sentence from general knowledge has `general` set to true.
Say first what it means, then why it matters, then how it is put together. Use at most 12 sentences.
Do not claim that the library's statement is true because it is there. A status of `claimed` means that nobody checked it on this computer.";

/// Explains a declaration, a goal or an error (A1).
pub async fn explain(
    task: &mut Task,
    desk: &Desk,
    subject: &Subject,
    level: Level,
    question: Option<&str>,
) -> Result<Explanation, Ending> {
    let about = match subject {
        Subject::Declaration(name) => {
            let declaration = desk
                .library
                .declaration(name)
                .ok_or_else(|| Ending::failed(not_here(desk.library.as_ref(), name)))?;
            data("declaration", &json!(declaration).to_string())
        }
        Subject::Goal(goal) => data("goal in Lean", goal),
        Subject::Error { message, code } => {
            data("message from Lean", message) + &data("code", code)
        }
    };
    let brief = Brief {
        instructions: EXPLAIN.into(),
        question: format!(
            "Explain this for {}.\n{about}\n{}",
            level.words(),
            question
                .map(|question| data("the learner's question", question))
                .unwrap_or_default()
        ),
    };
    let library = desk.library.clone();
    task.converse(brief, &Tools::reading(desk), async |answer: Answer, _| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let sentences = resolve(answer.sentences, library.as_ref());
        if sentences.is_empty() {
            return Ok(Judgement::back(
                "empty",
                "The explanation has no sentences.",
            ));
        }
        Ok(Judgement::Accept(Explanation { sentences }))
    })
    .await
}

pub(super) fn resolve(sentences: Vec<SaidSentence>, library: &dyn Library) -> Vec<Sentence> {
    sentences
        .into_iter()
        .filter(|sentence| !sentence.text.trim().is_empty())
        .map(|sentence| Sentence {
            text: plain(&sentence.text),
            general: sentence.general,
            links: sentence
                .links
                .into_iter()
                .map(|name| link(name, library))
                .collect(),
        })
        .collect()
}

fn link(name: String, library: &dyn Library) -> Link {
    // They also copy the statement that stands behind a name, as in `double: def double …`.
    let name = name
        .split_once(": ")
        .map_or(name.as_str(), |(name, _)| name)
        .trim()
        .to_owned();
    let name = without_module(&name, library).unwrap_or(name);
    let place = match library.declaration(&name) {
        Some(Declaration { path, line, .. }) => Some(Place { path, line }),
        None => name.rsplit_once(':').and_then(|(path, line)| {
            let line = line.parse().ok()?;
            library.source(path, line, line)?;
            Some(Place {
                path: path.to_owned(),
                line,
            })
        }),
    };
    Link { name, place }
}

/// Smaller models write the file in front of the name: `Twice.double` for `double` in
/// `Twice.lean`. Right only if the name is really in that file.
fn without_module(name: &str, library: &dyn Library) -> Option<String> {
    if library.declaration(name).is_some() {
        return None;
    }
    name.match_indices('.').find_map(|(dot, _)| {
        let (module, rest) = (&name[..dot], &name[dot + 1..]);
        let file = format!("{}.lean", module.replace('.', "/"));
        let found = library.declaration(rest)?;
        std::path::Path::new(&found.path)
            .ends_with(file)
            .then(|| rest.to_owned())
    })
}

/// A check that someone else made (`GM-RH-2`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutsideCheck {
    pub by: String,
    /// The commit that was checked.
    pub revision: String,
    pub link: String,
}

/// What ordinary code found out about a claim.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ClaimFacts {
    pub declaration: Declaration,
    /// From Lean. Missing when the repository has not been built here.
    pub axioms: Option<Vec<String>>,
    pub checked_by_others: Vec<OutsideCheck>,
    /// The commit that is open here.
    pub revision: Option<String>,
}

/// A claim laid out in four separate parts (`GM-AGT-17`). None of them is a verdict.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Claim {
    /// What the Lean statement says.
    pub statement: Vec<Sentence>,
    /// What each hypothesis and definition in it means.
    pub parts: Vec<Sentence>,
    /// What the repository's own text says about it.
    pub repository_says: Vec<Sentence>,
    pub facts: ClaimFacts,
}

impl Claim {
    /// Whether any outside check was made on the commit that is open here.
    pub fn checked_elsewhere_at_this_revision(&self) -> bool {
        self.facts
            .checked_by_others
            .iter()
            .any(|check| Some(&check.revision) == self.facts.revision.as_ref())
    }

    pub fn status(&self) -> Status {
        self.facts.declaration.status
    }
}

#[derive(Deserialize, JsonSchema)]
struct ClaimAnswer {
    unable: Option<String>,
    /// The Lean statement in words, and nothing that it does not say.
    statement: Vec<SaidSentence>,
    /// One sentence for each hypothesis and each definition that the statement uses.
    parts: Vec<SaidSentence>,
    /// What the repository's comments say about it. Empty if they say nothing.
    repository_says: Vec<SaidSentence>,
}

const CLAIM: &str = "\
Lay out exactly what a repository claims to prove. Look up every definition that the statement uses, and theirs, until only common notions are left.
Keep apart what the Lean statement says and what the repository's text says about it. If they differ, say so in `parts`.
Do not say whether the claim is true, important, or likely. That is not yours to judge here.
Every sentence names in `links` the declaration or the `path:line` it rests on.";

/// Lays out what a repository claims (A10).
pub async fn read_claim(task: &mut Task, desk: &Desk, facts: ClaimFacts) -> Result<Claim, Ending> {
    let brief = Brief {
        instructions: CLAIM.into(),
        question: format!(
            "Lay out this claim.\n{}",
            data("what is known about the claim", &json!(facts).to_string())
        ),
    };
    let library = desk.library.clone();
    task.converse(
        brief,
        &Tools::reading(desk),
        async |answer: ClaimAnswer, _| {
            if let Some(end) = unable(&answer.unable) {
                return Ok(end);
            }
            let library = library.as_ref();
            let claim = Claim {
                statement: resolve(answer.statement, library),
                parts: resolve(answer.parts, library),
                repository_says: resolve(answer.repository_says, library),
                facts: facts.clone(),
            };
            let unsupported = claim
                .statement
                .iter()
                .chain(&claim.parts)
                .chain(&claim.repository_says)
                .find(|sentence| sentence.general || !sentence.is_supported());
            if claim.statement.is_empty() {
                return Ok(Judgement::back("empty", "`statement` is empty."));
            }
            Ok(match unsupported {
                Some(sentence) => Judgement::back(
                    "unsupported",
                    format!(
                        "This sentence names no declaration or line that exists: {}",
                        sentence.text
                    ),
                ),
                None => Judgement::Accept(claim),
            })
        },
    )
    .await
}

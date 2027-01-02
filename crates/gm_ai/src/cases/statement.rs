//! A8, write it in Lean, and the first half of A11, specify a Rust function.
//!
//! A statement that compiles can still say something else. So the draft is read back by a
//! request that sees only the Lean, and it counts only once the learner confirms it.

use gm_verify::text::{Signature, command_word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::finish::errors;
use super::guess::file;
use super::{lean, unable};
use crate::desk::{Checker, Desk};
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, Task, Tools, quick};

const NAME: &str = "gm_claim";

/// A drafted statement, with what helps the learner judge it (`GM-AGT-29`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Draft {
    /// The binders and the claim, without a name.
    pub statement: String,
    /// The whole file, with a `sorry` for the proof.
    pub file: String,
    pub reading: Reading,
    /// The statement at small values.
    pub instances: Vec<Instance>,
    /// What ordinary checks noticed (`GM-AGT-30`). Empty means "no problem found", which is
    /// not "correct".
    pub warnings: Vec<String>,
}

/// The Lean in words, written without seeing what the learner asked for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Reading {
    /// The statement in words, exactly as strong as the Lean.
    pub says: String,
    /// Each hypothesis in words.
    pub hypotheses: Vec<String>,
    /// What a reader could misunderstand, such as division by zero being zero.
    pub careful: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Instance {
    pub arguments: String,
    /// What the statement says there, as Lean prints it.
    pub says: String,
    /// Whether it holds, where Lean can calculate it.
    pub holds: Option<bool>,
}

/// The learner's word that a statement says what they meant. It is not a status
/// (`GM-AGT-31`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Confirmation {
    pub statement: String,
    hash: String,
}

impl Confirmation {
    /// Call this only when the learner has confirmed.
    pub fn of(draft: &Draft) -> Self {
        Self {
            statement: draft.statement.clone(),
            hash: hash(&draft.file),
        }
    }

    /// Whether it still covers a file. Any change to the text ends it.
    pub fn covers(&self, draft: &Draft) -> bool {
        self.hash == hash(&draft.file)
    }
}

fn hash(text: &str) -> String {
    blake3::hash(text.as_bytes()).to_hex().to_string()
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    /// Binders, a colon and the claim, such as `(a b : Nat) (h : 0 < b) : a % b < b`. No
    /// name, no `:=`.
    statement: String,
    /// Up to 4 lists of explicit arguments to try it with, such as `3 2`. Small values only.
    examples: Vec<String>,
}

const DRAFT: &str = "\
Write a mathematical claim as a Lean 4 statement. Say exactly what the learner said, not something easier, stronger or more general. Use the definitions of the file and the library; look them up instead of guessing.
You only state it. Nobody asks for a proof, and it need not be a theorem of the library.
Every condition the learner gave must appear. If a condition is needed that they did not give, do not add it silently: say in `unable` what is unclear.
Put what is given in brackets in front of a colon, as in `(a b : Nat) (h : a ≤ b) : a ≤ b + 1`, or write it all as one formula, as in `∀ a b : Nat, a ≤ b → a ≤ b + 1`.
Your answer is compiled with a `sorry` for you, and the errors come back.";

const READ: &str = "\
Say in words what a Lean statement says. You see only the Lean. Do not guess what was meant and do not repair it: if it says something odd, say the odd thing.";

/// Drafts a statement from the learner's words (A8). `prelude` holds the imports and
/// definitions it may use.
pub async fn draft_statement(
    task: &mut Task,
    desk: &Desk,
    prelude: &str,
    words: &str,
) -> Result<Draft, Ending> {
    draft(task, desk, prelude, &data("the learner's claim", words)).await
}

/// A Rust function and its translation by Aeneas.
#[derive(Clone, Copy, Debug)]
pub struct RustFunction<'a> {
    pub rust: &'a str,
    /// The generated Lean file.
    pub lean: &'a str,
    /// The name of the function in it.
    pub name: &'a str,
}

/// Drafts what a Rust function should satisfy (A11). After the learner confirms, `finish`
/// proves it. The proof is about the translated function (`GM-R2L-3`).
pub async fn draft_specification(
    task: &mut Task,
    desk: &Desk,
    function: RustFunction<'_>,
    words: &str,
) -> Result<Draft, Ending> {
    let question = format!(
        "{}{}The claim is about the Lean function `{}`, which Aeneas translated from this Rust. It can fail or overflow, so the statement must say what its result is, and under which conditions it has one.\n",
        data("what the learner wants to hold", words),
        data("the Rust function", function.rust),
        function.name
    );
    draft(task, desk, function.lean, &question).await
}

async fn draft(
    task: &mut Task,
    desk: &Desk,
    prelude: &str,
    question: &str,
) -> Result<Draft, Ending> {
    let lean = lean(desk)?;
    let brief = Brief {
        instructions: DRAFT.into(),
        question: format!(
            "Write this claim in Lean.\n{question}{}",
            data("the file it will stand in", prelude)
        ),
    };
    let tools = Tools::reading(desk).with_lean(desk);
    let (signature, text, examples) = task
        .converse(brief, &tools, async |answer: Answer, _| {
            if let Some(end) = unable(&answer.unable) {
                return Ok(end);
            }
            let signature = match Signature::parse(&answer.statement) {
                Ok(signature) => signature,
                Err(why) => {
                    return Ok(Judgement::back(
                        why.clone(),
                        format!("This is not a statement: {why}."),
                    ));
                }
            };
            let text = file(prelude, &signature.theorem(NAME));
            let report = lean
                .compile(&text)
                .await
                .map_err(|error| Ending::failed(error.to_string()))?;
            if !report.compiles() {
                let errors = errors(&report);
                return Ok(Judgement::back(
                    errors.lines().next().unwrap_or_default(),
                    format!("It does not compile:\n{errors}"),
                ));
            }
            Ok(Judgement::Accept((signature, text, answer.examples)))
        })
        .await?;

    let mut warnings = warnings(lean.as_ref(), prelude, &signature).await;
    let instances = instances(lean.as_ref(), prelude, &text, &examples).await;
    if let Some(instance) = instances
        .iter()
        .find(|instance| instance.holds == Some(false))
    {
        warnings.push(format!(
            "It is false for {}: {}.",
            instance.arguments, instance.says
        ));
    }
    task.fresh_start();
    // A request of its own: it must not know what the learner asked for.
    let brief = Brief {
        instructions: READ.into(),
        question: format!("What does `{NAME}` say?\n{}", data("the file", &text)),
    };
    let reading = task
        .converse(
            brief,
            &Tools::reading(desk),
            async |answer: ReadAnswer, _| {
                Ok(unable(&answer.unable).unwrap_or_else(|| {
                    let tidy = |texts: Vec<String>| texts.iter().map(|text| plain(text)).collect();
                    Judgement::Accept(Reading {
                        says: plain(&answer.reading.says),
                        hypotheses: tidy(answer.reading.hypotheses),
                        careful: tidy(answer.reading.careful),
                    })
                }))
            },
        )
        .await?;
    let statement = format!("{} : {}", signature.binders, signature.claim)
        .trim_start()
        .to_owned();
    Ok(Draft {
        statement,
        file: text,
        reading,
        instances,
        warnings,
    })
}

#[derive(Deserialize, JsonSchema)]
struct ReadAnswer {
    unable: Option<String>,
    reading: Reading,
}

/// Looks for signs that a statement is not what was meant (`GM-AGT-30`).
async fn warnings(lean: &dyn Checker, prelude: &str, signature: &Signature) -> Vec<String> {
    const PROVE: &str = "first | contradiction | trivial | decide | omega | (simp_all; done)";
    let proves = async |binders: &str, claim: &str, proof: &str| {
        let text = file(
            prelude,
            &format!("theorem gm_probe {binders} : {claim} := by\n  {proof}\n"),
        );
        lean.compile(&text)
            .await
            .is_ok_and(|report| report.compiles())
    };
    let mut warnings = Vec::new();
    if !signature.binders.is_empty() && proves(&signature.binders, "False", PROVE).await {
        warnings.push(
            "The conditions contradict each other, so the statement says nothing.".to_owned(),
        );
    } else if proves(&signature.binders, &signature.claim, PROVE).await {
        warnings.push(
            "Lean proves this at once. Check that it is not weaker than you meant.".to_owned(),
        );
    } else if proves("", &format!("¬ ({})", signature.closed()), &quick::refute()).await {
        warnings.push("This is false as written.".to_owned());
    }
    warnings
}

async fn instances(
    lean: &dyn Checker,
    prelude: &str,
    text: &str,
    examples: &[String],
) -> Vec<Instance> {
    let mut found = Vec::new();
    for arguments in examples.iter().map(|arguments| arguments.trim()).take(4) {
        let odd = arguments.is_empty()
            || arguments.contains(['\n', '#', ':'])
            || command_word(arguments).is_some();
        if odd || Signature::parse(&format!(": P {arguments}")).is_err() {
            continue;
        }
        let asked = format!("{text}\n#check ({NAME} {arguments})\n");
        let Ok(report) = lean.compile(&asked).await else {
            continue;
        };
        let says = report.messages.iter().rev().find_map(|message| {
            message
                .text
                .strip_prefix(NAME)
                .and_then(|said| said.split_once(" : "))
                .map(|(_, says)| says.trim().to_owned())
        });
        let Some(says) = says.filter(|_| report.compiles()) else {
            continue;
        };
        let holds = async |claim: String| {
            let text = file(
                prelude,
                &format!("example : {claim} := by\n  first | decide | omega | (simp; done)\n"),
            );
            lean.compile(&text)
                .await
                .is_ok_and(|report| report.compiles())
        };
        let holds = if holds(format!("({says})")).await {
            Some(true)
        } else if holds(format!("¬ ({says})")).await {
            Some(false)
        } else {
            None
        };
        found.push(Instance {
            arguments: arguments.to_owned(),
            says,
            holds,
        });
    }
    found
}

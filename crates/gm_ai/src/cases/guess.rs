//! A9, test a guess. Three answers only (`GM-AGT-27`).

use gm_verify::Verdict;
use gm_verify::text::{Hole, Signature, holes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::finish::{NEAR, goals, judge, looked_up};
use super::{by_code, lean};
use crate::desk::{Checker, Desk};
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, State, Task, Tools, quick};

/// What is known about a guess. Lean's kernel backs the first two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "answer")]
pub enum Guess {
    False {
        proof: String,
        idea: String,
        verdict: Verdict,
    },
    Proved {
        proof: String,
        idea: String,
        verdict: Verdict,
    },
    /// Nobody knows yet. A failed proof does not make a statement false.
    NotSettled { tried: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Side {
    /// You prove the statement.
    True,
    /// You prove its negation, usually with a counterexample.
    False,
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    side: Side,
    /// The tactic proof of the side you chose, from the left margin.
    proof: String,
    /// The counterexample or the idea of the proof, in one or two sentences.
    idea: String,
}

const GUESS: &str = "\
Find out whether a statement is true. First look for a counterexample: small numbers, zero, one, empty and equal cases, and edge cases of Lean's definitions, such as natural number subtraction and division by zero.
Then answer with a proof of one side. Side `false` proves the file's theorem `gm_guess_false`, side `true` proves `gm_guess`. Check it with `check_lean` first.
If you can settle neither side, say in `unable` what you tried. Do not say that it is true or false without a proof.
These are not accepted: `sorry`, `native_decide`, new axioms.";

/// Settles a statement in one direction or the other, or says that it is not settled (A9).
/// `prelude` holds the imports and definitions that the statement needs.
pub async fn test_guess(
    task: &mut Task,
    desk: &Desk,
    prelude: &str,
    statement: &Signature,
) -> Result<Guess, Ending> {
    let lean = lean(desk)?;
    let holds = file(prelude, &statement.theorem("gm_guess"));
    let fails = file(
        prelude,
        &Signature {
            binders: String::new(),
            claim: format!("¬ ({})", statement.closed()),
        }
        .theorem("gm_guess_false"),
    );
    let report = lean
        .compile(&holds)
        .await
        .map_err(|error| Ending::failed(error.to_string()))?;
    if !report.compiles() {
        return Err(Ending::failed(format!(
            "Lean does not accept this statement:\n{}",
            super::finish::errors(&report)
        )));
    }
    if let Some(guess) = at_once(lean.as_ref(), &holds, &fails).await? {
        return Ok(guess);
    }
    let hole = last_hole(&holds)?;
    let goal = goals(lean.as_ref(), &holds, &hole).await?;
    let near = desk.library.for_goal(&goal, NEAR);
    if task.settings().tactics_first {
        task.note("Trying the usual tactics first.");
        if let Some(proof) = by_code::proof(lean.as_ref(), &holds, &hole, &goal, &near).await {
            let file = hole.fill(&holds, &proof);
            let proved = judge(lean.as_ref(), &holds, &file, |verdict| Guess::Proved {
                proof: proof.clone(),
                idea: "Lean's own tactics settle it.".into(),
                verdict,
            });
            if let Judgement::Accept(proved) = proved.await? {
                return Ok(proved);
            }
        }
    }

    let brief = Brief {
        instructions: GUESS.into(),
        question: format!(
            "Is this statement true?\n{}{}{}",
            data("to prove it", &holds),
            data("to refute it", &fails),
            looked_up(&near)
        ),
    };
    let tools = Tools::reading(desk).with_lean(desk);
    let result = task
        .converse(brief, &tools, async |answer: Answer, _| {
            if let Some(why) = answer
                .unable
                .as_deref()
                .filter(|why| !why.trim().is_empty())
            {
                return Ok(Judgement::Accept(Guess::NotSettled { tried: plain(why) }));
            }
            let (proof, idea) = (answer.proof.trim().to_owned(), plain(&answer.idea));
            let original = if answer.side == Side::True {
                &holds
            } else {
                &fails
            };
            judge(
                lean.as_ref(),
                original,
                &filled(original, &proof),
                |verdict| match answer.side {
                    Side::True => Guess::Proved {
                        proof: proof.clone(),
                        idea,
                        verdict,
                    },
                    Side::False => Guess::False {
                        proof: proof.clone(),
                        idea,
                        verdict,
                    },
                },
            )
            .await
        })
        .await;
    match result {
        Err(Ending {
            state: State::Partial | State::Limit,
            why,
        }) => Ok(Guess::NotSettled { tried: why }),
        other => other,
    }
}

/// Easy statements need no model.
async fn at_once(lean: &dyn Checker, holds: &str, fails: &str) -> Result<Option<Guess>, Ending> {
    for (original, proof, is_true) in [
        (fails, quick::refute(), false),
        (holds, quick::PROVE.to_owned(), true),
    ] {
        let Ok(verdict) = lean.gate(original, &filled(original, &proof)).await else {
            continue;
        };
        if verdict.accepted {
            let found = if is_true {
                None
            } else {
                counterexample(lean, original).await
            };
            let (proof, idea, verdict) = found.unwrap_or_else(|| {
                let idea = "Lean settles this by calculation.".to_owned();
                (proof, idea, verdict)
            });
            return Ok(Some(if is_true {
                Guess::Proved {
                    proof,
                    idea,
                    verdict,
                }
            } else {
                Guess::False {
                    proof,
                    idea,
                    verdict,
                }
            }));
        }
    }
    Ok(None)
}

/// The case that refutes the statement. It is worth more to the learner than a proof that
/// tries them all.
async fn counterexample(lean: &dyn Checker, fails: &str) -> Option<(String, String, Verdict)> {
    let hole = last_hole(fails).ok()?;
    let (cases, ways): (Vec<String>, Vec<String>) = quick::at_small_numbers().unzip();
    let proof = by_code::first(lean, fails, &hole, &ways).await?;
    let case = cases[ways.iter().position(|way| *way == proof)?].replace(' ', " and ");
    let verdict = lean.gate(fails, &hole.fill(fails, &proof)).await.ok()?;
    let idea = format!("It fails at {case}. Lean settles this by calculation.");
    verdict.accepted.then_some((proof, idea, verdict))
}

/// The last `sorry` is the one of the theorem that was added.
fn last_hole(file: &str) -> Result<Hole, Ending> {
    let last = holes(file).pop();
    last.ok_or_else(|| Ending::failed("There is no `sorry` to fill."))
}

pub(super) fn file(prelude: &str, theorem: &str) -> String {
    format!("{}\n\n{theorem}", prelude.trim_end())
        .trim_start()
        .to_owned()
}

fn filled(original: &str, proof: &str) -> String {
    last_hole(original).map_or_else(|_| original.to_owned(), |hole| hole.fill(original, proof))
}

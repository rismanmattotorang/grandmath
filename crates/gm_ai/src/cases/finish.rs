//! A2, find a lemma, and A4, finish a proof.

use gm_verify::text::{Hole, holes, words};
use gm_verify::{Report, Severity, Verdict, VerifyError};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{by_code, lean, unable};
use crate::desk::{Checker, Desk};
use crate::library::{Declaration, hints};
use crate::memory::Remembered;
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, Task, Tools};

/// What to look for (A2).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Find<'a> {
    /// The learner's words.
    pub words: &'a str,
    /// A file and the number of the `sorry` in it that the lemma should help with.
    pub goal: Option<(&'a str, usize)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FoundLemma {
    pub declaration: Declaration,
    pub why: String,
    /// Whether Lean could apply it to the goal. Missing when there is no goal or no Lean.
    pub applies: Option<bool>,
}

#[derive(Deserialize, JsonSchema)]
struct FindAnswer {
    unable: Option<String>,
    /// At most 5, the best first.
    lemmas: Vec<Candidate>,
}

#[derive(Deserialize, JsonSchema)]
struct Candidate {
    /// The full name.
    name: String,
    /// One sentence on why it fits.
    why: String,
}

const FIND: &str = "\
Find declarations in the open library that answer the learner's question. A first search was made for you. If one of its results says what was asked, answer with it at once. Otherwise search again with other words: the name Lean would give it, the mathematical term, and the symbols. Read the statements before you choose.
Name only declarations that a tool result showed you. If nothing fits, say so in `unable`.";

/// Finds declarations for a question or a goal (A2).
pub async fn find(
    task: &mut Task,
    desk: &Desk,
    request: &Find<'_>,
) -> Result<Vec<FoundLemma>, Ending> {
    let mut question = data("the learner's question", request.words);
    let mut near = desk.library.search(request.words, NEAR);
    let mut place = None;
    if let Some((source, number)) = request.goal {
        let hole = nth_hole(source, number)?;
        if let Some(lean) = &desk.lean {
            let goal = goals(lean.as_ref(), source, &hole).await?;
            question += &data("the goal it should help with", &goal);
            near.truncate(NEAR / 2);
            for found in desk.library.for_goal(&goal, NEAR) {
                if !near.iter().any(|known| known.name == found.name) {
                    near.push(found);
                }
            }
            place = Some((lean.clone(), source, hole));
        }
    }
    question += &looked_up(&near);
    let brief = Brief {
        instructions: FIND.into(),
        question,
    };
    let library = desk.library.clone();
    task.converse(brief, &Tools::reading(desk), async |answer: FindAnswer, _| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let mut found = Vec::new();
        for candidate in answer.lemmas.iter().take(5) {
            // A name that is not in the index was made up.
            let Some(declaration) = library.declaration(&candidate.name) else { continue };
            let applies = match &place {
                Some((lean, source, hole)) => {
                    let attempt = format!("(apply {} <;> sorry)", declaration.name);
                    let attempt = if in_tactics(source, hole) { attempt } else { format!("by {attempt}") };
                    lean.compile(&hole.fill(source, &attempt)).await.ok().map(|report| report.compiles())
                }
                None => None,
            };
            found.push(FoundLemma { declaration, why: plain(&candidate.why), applies });
        }
        if found.is_empty() {
            return Ok(Judgement::back("unknown names", "None of these names is in the library. Use the tools to find names that exist."));
        }
        // Lean's word counts more than the model's order.
        found.sort_by_key(|lemma| lemma.applies != Some(true));
        Ok(Judgement::Accept(found))
    })
    .await
}

/// A proof that passed the gate (A4). It is a proposal: the learner's file is unchanged.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Finished {
    /// What goes in place of the `sorry`.
    pub proof: String,
    /// The whole file with it.
    pub file: String,
    /// The idea in one or two sentences.
    pub idea: String,
    /// Whether code found it, and no model was asked.
    pub by_code: bool,
    pub verdict: Verdict,
}

#[derive(Deserialize, JsonSchema)]
struct FinishAnswer {
    unable: Option<String>,
    /// What goes in place of the `sorry`. Start at the left margin; further lines are
    /// indented for you.
    proof: String,
    /// The idea of the proof in one or two sentences for the learner.
    idea: String,
}

fn remember(task: &mut Task, goal: &str, proof: &str) {
    if let Some(Err(error)) = task.memory().map(|memory| memory.remember(goal, proof)) {
        // The proof is there all the same.
        task.note(format!("It could not be remembered: {error}"));
    }
}

/// Proofs of goals like this one. Only for a model on this computer: they come from other
/// work of the learner, which was never agreed to be sent anywhere.
fn remembered(task: &Task, known: &[Remembered]) -> String {
    if !task.is_local() || known.is_empty() {
        return String::new();
    }
    let all: Vec<String> = known
        .iter()
        .map(|known| format!("{}\nproof:\n{}", known.goal, known.proof))
        .collect();
    data(
        "goals like this one that were proved before",
        &all.join("\n\n"),
    )
}

/// How many declarations code looks up before a model is asked (`GM-LOC-11`).
pub(super) const NEAR: usize = 10;

/// What a search found, one declaration to a line, for a model that reads slowly.
pub(super) fn looked_up(found: &[Declaration]) -> String {
    /// Longer statements are there to be read with the tools.
    const LONGEST: usize = 240;
    if found.is_empty() {
        return String::new();
    }
    let lines: Vec<String> = found
        .iter()
        .map(|found| {
            let statement: Vec<&str> = found.statement.split_whitespace().collect();
            let statement: String = statement.join(" ").chars().take(LONGEST).collect();
            format!("{}: {statement}", found.name)
        })
        .collect();
    data("looked up for you in the library", &lines.join("\n"))
}

const FINISH: &str = "\
Write the proof that is missing at one `sorry`. Your answer replaces that word and nothing else. You cannot change the statement, the definitions or the imports.
Try short proofs first. Use `try_proof` to see the errors and open goals. Some lemmas that may help are looked up for you already; use the library tools to find others. Prefer steps a learner can follow to one opaque command when both work.
This is Lean 4 without Mathlib, unless the file imports it. Names start with a capital in front of the dot and are small after it, as in `Nat.add_comm`. Useful forms:
- take a hypothesis apart: `obtain ⟨k, hk⟩ := h`, and give a witness: `exact ⟨k + 1, by omega⟩`
- cases: `cases h with | inl h1 => … | inr h2 => …`, and `by_cases h : p`
- induction: `induction n with | zero => simp [f] | succ n ih => simp only [f, ih]; omega`
- `omega` settles linear arithmetic over `Nat` and `Int` with `+`, `-`, `≤`, `=`, `∣` and `%` by numbers, and no product of variables
- `simp [f]` unfolds `f`, `rw [h]` rewrites with an equation, `exact e` gives a term, `calc` writes a chain
These are not accepted: `sorry`, `admit`, `apply?` and other searching commands, `native_decide`, new axioms, and code that changes how Lean works.
If the goal looks false, say so in `unable` with the reason.";

/// Writes the proof at the `number`th `sorry` of a file, counted from 0 (A4).
pub async fn finish(
    task: &mut Task,
    desk: &Desk,
    source: &str,
    number: usize,
    wish: Option<&str>,
) -> Result<Finished, Ending> {
    // Who asks for a certain kind of proof does not want whatever a tactic finds.
    finish_with(task, desk, source, number, wish, wish.is_none()).await
}

/// As [`finish`], where `any` says that a proof found by code is as good as another.
pub(super) async fn finish_with(
    task: &mut Task,
    desk: &Desk,
    source: &str,
    number: usize,
    wish: Option<&str>,
    any: bool,
) -> Result<Finished, Ending> {
    let lean = lean(desk)?;
    let hole = nth_hole(source, number)?;
    let goal = goals(lean.as_ref(), source, &hole).await?;
    let near = desk.library.for_goal(&goal, NEAR);
    let known = task
        .memory()
        .map(|memory| memory.like(&goal, 2))
        .unwrap_or_default();
    if let Some(same) = known.first().filter(|known| known.goal == goal)
        && any
    {
        // The definitions may have changed since, so the gate decides again.
        let file = hole.fill(source, &same.proof);
        let again = judge(lean.as_ref(), source, &file, |verdict| Finished {
            proof: same.proof.clone(),
            file: file.clone(),
            idea: "You have proved this before, and the same proof still holds.".into(),
            by_code: true,
            verdict,
        });
        if let Judgement::Accept(found) = again.await? {
            return Ok(found);
        }
    }
    if any && task.settings().tactics_first {
        task.note("Trying the usual tactics first.");
        if let Some(proof) = by_code::proof(lean.as_ref(), source, &hole, &goal, &near).await {
            let file = hole.fill(source, &proof);
            let found = judge(lean.as_ref(), source, &file, |verdict| Finished {
                proof: proof.clone(),
                file: file.clone(),
                idea: "Lean's own tactics settle it. Ask for an explanation to see why it holds."
                    .into(),
                by_code: true,
                verdict,
            })
            .await?;
            if let Judgement::Accept(found) = found {
                remember(task, &goal, &proof);
                return Ok(found);
            }
        }
    }
    let place = if in_tactics(source, &hole) {
        "inside a tactic block"
    } else {
        "where a term is expected, so start with `by` if you use tactics"
    };
    let brief = Brief {
        instructions: FINISH.into(),
        question: format!(
            "Prove what is missing at the `sorry` on line {} of this file. It stands {place}.\n{}{}{}{}",
            hole.line,
            data("the file", source),
            data("the goal there", &goal),
            looked_up(&near) + &remembered(task, &known),
            wish.map(|wish| data("the learner's wish", wish))
                .unwrap_or_default()
        ),
    };
    let tools = Tools::reading(desk)
        .with_lean(desk)
        .with_hole(desk, source, &hole);
    task.converse(brief, &tools, async |answer: FinishAnswer, task| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let proof = fitted(source, &hole, &answer.proof);
        let file = hole.fill(source, &proof);
        let judged = judge(lean.as_ref(), source, &file, |verdict| Finished {
            proof: proof.clone(),
            file: file.clone(),
            idea: plain(&answer.idea),
            by_code: false,
            verdict,
        })
        .await?;
        Ok(match judged {
            Judgement::Accept(found) => {
                remember(task, &goal, &proof);
                Judgement::Accept(found)
            }
            Judgement::SendBack { class, feedback } => {
                let hints = hints(desk.library.as_ref(), &feedback);
                Judgement::back(class, feedback + &hints)
            }
            other => other,
        })
    })
    .await
}

/// Lets the gate decide, and turns a refusal into feedback for the model.
pub(super) async fn judge<T>(
    lean: &dyn Checker,
    original: &str,
    candidate: &str,
    accept: impl FnOnce(Verdict) -> T,
) -> Result<Judgement<T>, Ending> {
    match lean.gate(original, candidate).await {
        Ok(verdict) if verdict.accepted => Ok(Judgement::Accept(accept(verdict))),
        Ok(verdict) => {
            let reasons: Vec<String> = verdict.problems.iter().map(ToString::to_string).collect();
            Ok(Judgement::back(
                reasons.join("; "),
                format!("The proof check refused it: {}.", reasons.join("; ")),
            ))
        }
        Err(VerifyError::CandidateBroken(report)) => {
            let errors = errors(&report);
            Ok(Judgement::back(
                errors.lines().next().unwrap_or_default(),
                format!("It does not compile:\n{errors}"),
            ))
        }
        Err(VerifyError::Limit(what)) => Ok(Judgement::back(
            "limit",
            format!("Checking it took more {what} than allowed. Find a cheaper proof."),
        )),
        Err(error) => Err(Ending::failed(error.to_string())),
    }
}

pub(super) fn errors(report: &Report) -> String {
    report
        .errors()
        .take(5)
        .map(|message| {
            format!(
                "line {}, column {}: {}\n",
                message.position.line, message.position.column, message.text
            )
        })
        .collect()
}

pub(super) fn nth_hole(source: &str, number: usize) -> Result<Hole, Ending> {
    holes(source)
        .into_iter()
        .nth(number)
        .ok_or_else(|| Ending::failed("There is no `sorry` at this place."))
}

/// The goals at a `sorry`, as Lean prints them. Fails when the file has errors of its own,
/// before anything is sent.
pub async fn goals(lean: &dyn Checker, source: &str, hole: &Hole) -> Result<String, Ending> {
    let probe = if in_tactics(source, hole) {
        "(trace_state; sorry)"
    } else {
        "(by trace_state; sorry)"
    };
    let report = lean
        .compile(&hole.fill(source, probe))
        .await
        .map_err(|error| Ending::failed(error.to_string()))?;
    if !report.compiles() {
        return Err(Ending::failed(format!(
            "The file has errors of its own. Fix them first:\n{}",
            errors(&report)
        )));
    }
    let goals: Vec<&str> = report
        .messages
        .iter()
        .filter(|message| {
            message.severity == Severity::Information && message.position.line == hole.line
        })
        .map(|message| message.text.as_str())
        .collect();
    Ok(goals.join("\n"))
}

/// Whether a `sorry` stands where tactics are expected. It does unless the last of `by`,
/// `:=`, `=>` and the like before it starts a term.
pub(super) fn in_tactics(source: &str, hole: &Hole) -> bool {
    let code = gm_verify::text::code_only(&source[..hole.span.start]);
    let code = code.trim_end();
    if code.ends_with(":=")
        || code.ends_with("from")
        || code.ends_with("exact")
        || code.ends_with([',', '(', '⟨'])
    {
        return false;
    }
    if code.ends_with("=>") || code.ends_with('·') || code.ends_with(';') {
        // The arm of a `match` is a term in a term and a tactic in a tactic block.
        return words(code).iter().any(|(_, word)| word == "by");
    }
    true
}

/// Models like to start with `by` where one is already there.
fn fitted(source: &str, hole: &Hole, proof: &str) -> String {
    let proof = proof.trim();
    match proof.strip_prefix("by") {
        Some(rest) if in_tactics(source, hole) && rest.starts_with(char::is_whitespace) => {
            dedent(rest)
        }
        _ => proof.to_owned(),
    }
}

fn dedent(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    // A first tactic on the line of `by` says nothing about the indentation of the rest.
    let rest = if text.starts_with(['\n', '\r']) {
        &lines[..]
    } else {
        lines.get(1..).unwrap_or_default()
    };
    let indent = rest
        .iter()
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| {
            if line.len() - line.trim_start().len() >= indent {
                &line[indent..]
            } else {
                line.trim_start()
            }
        })
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n")
        .trim_start()
        .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_by_is_dropped() {
        let source = "theorem t : True := by\n  sorry\n";
        let hole = holes(source).remove(0);
        assert!(in_tactics(source, &hole));
        assert_eq!(
            fitted(source, &hole, "by\n  constructor\n  · simp"),
            "constructor\n· simp"
        );
        assert_eq!(fitted(source, &hole, "by_cases h : p"), "by_cases h : p");
        let source = "theorem t : True := sorry\n";
        let hole = holes(source).remove(0);
        assert!(!in_tactics(source, &hole));
        assert_eq!(fitted(source, &hole, "by trivial"), "by trivial");
    }
}

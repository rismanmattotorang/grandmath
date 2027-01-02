//! A12, a long proof. Code keeps a map of lemmas, asks for one piece at a time, and keeps
//! every piece that the gate accepted (`GM-AGT-28`).

use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use gm_verify::Verdict;
use gm_verify::text::{Signature, holes, is_name_character, words};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::finish::{errors, finish_with, goals, judge, nth_hole};
use super::{lean, unable};
use crate::desk::{Checker, Desk};
use crate::library::scan;
use crate::settings::write_whole;
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, State, Task, Tools, quick};

const SKETCHES: u32 = 4;
const MOST_LEMMAS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", tag = "state")]
pub enum LemmaState {
    Open,
    /// The gate accepted this proof.
    Proved {
        proof: String,
    },
    Abandoned {
        why: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lemma {
    pub name: String,
    /// Binders, a colon and the claim.
    pub statement: String,
    pub idea: String,
    /// Names of lemmas before it that it builds on, for the map.
    pub needs: Vec<String>,
    #[serde(flatten)]
    pub state: LemmaState,
}

/// The map of a long proof. It is saved after every step, so nothing is lost when the app
/// closes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub version: u32,
    /// The learner's file when the work began.
    pub source: String,
    /// Which `sorry` of it, counted from 0.
    pub hole: usize,
    /// How the goal follows from the lemmas.
    pub main: Option<String>,
    pub lemmas: Vec<Lemma>,
    pub sketches: u32,
    /// Output tokens allowed for the whole work, and used so far.
    pub allowed: u64,
    pub used: u64,
}

/// Where the work stands after a turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Progress {
    /// A tenth of the allowance is used. The learner decides whether to go on.
    Paused,
    Finished {
        file: String,
        verdict: Verdict,
    },
}

impl Blueprint {
    pub fn new(source: &str, hole: usize, allowed: u64) -> Self {
        Self {
            version: 1,
            source: source.into(),
            hole,
            main: None,
            lemmas: Vec::new(),
            sketches: 0,
            allowed,
            used: 0,
        }
    }

    /// The output tokens for the next turn. Give the task a limit of this size.
    pub fn next_share(&self) -> u64 {
        self.allowed
            .div_ceil(10)
            .min(self.allowed.saturating_sub(self.used))
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let blueprint: Self = serde_json::from_slice(&std::fs::read(path)?)?;
        if blueprint.version != 1 {
            return Err(io::Error::other(
                "this map was written by another version of GrandMath",
            ));
        }
        Ok(blueprint)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        write_whole(path, &serde_json::to_vec_pretty(self)?)
    }

    fn proved(&self) -> impl Iterator<Item = (&Lemma, &str)> {
        self.lemmas.iter().filter_map(|lemma| match &lemma.state {
            LemmaState::Proved { proof } => Some((lemma, proof.as_str())),
            _ => None,
        })
    }

    /// The file with the given lemmas in front of the goal's declaration. A lemma without a
    /// proof keeps its `sorry`.
    fn with_lemmas<'a>(
        &self,
        lemmas: impl Iterator<Item = (&'a Lemma, Option<&'a str>)>,
    ) -> Result<String, Ending> {
        let hole = nth_hole(&self.source, self.hole)?;
        let at = declaration_start(&self.source, hole.line);
        let mut text = String::new();
        for (lemma, proof) in lemmas {
            let statement = Signature::parse(&lemma.statement).map_err(Ending::failed)?;
            let theorem = statement.theorem(&lemma.name);
            text += &match (proof, holes(&theorem).first()) {
                (Some(proof), Some(hole)) => hole.fill(&theorem, proof),
                _ => theorem,
            };
            text += "\n";
        }
        Ok(format!(
            "{}{text}{}",
            &self.source[..at],
            &self.source[at..]
        ))
    }

    /// The number of the goal's `sorry` in a file with `open` unproved lemmas before it.
    fn goal_number(&self, open: usize) -> usize {
        self.hole + open
    }

    /// The number of `sorry`s before the place where lemmas go in.
    fn holes_before(&self) -> Result<usize, Ending> {
        let hole = nth_hole(&self.source, self.hole)?;
        let at = declaration_start(&self.source, hole.line);
        Ok(holes(&self.source)
            .iter()
            .filter(|hole| hole.span.start < at)
            .count())
    }
}

/// Where the declaration around a line starts, with its comment and attributes.
fn declaration_start(source: &str, line: usize) -> usize {
    let first = scan("", source)
        .iter()
        .map(|found| found.line)
        .filter(|&start| start <= line)
        .max()
        .unwrap_or(1);
    let lines: Vec<&str> = source.split('\n').collect();
    let mut start = first - 1;
    while start > 0 && lines[start - 1].trim_start().starts_with("@[") {
        start -= 1;
    }
    if start > 0
        && lines[start - 1].trim_end().ends_with("-/")
        && let Some(open) = (0..start).rev().find(|&index| lines[index].contains("/-"))
    {
        start = open;
    }
    lines[..start].iter().map(|line| line.len() + 1).sum()
}

#[derive(Deserialize, JsonSchema)]
struct Sketch {
    unable: Option<String>,
    /// New lemmas, in an order in which each uses only earlier ones. Empty for a direct
    /// proof.
    lemmas: Vec<SketchLemma>,
    /// The proof of the goal from the lemmas, in place of its `sorry`.
    main: String,
}

#[derive(Deserialize, JsonSchema)]
struct SketchLemma {
    /// A short new name without dots.
    name: String,
    /// Binders, a colon and the claim. No `:=`.
    statement: String,
    /// Why it should be true, in one or two sentences.
    idea: String,
    /// Names of other lemmas it builds on.
    needs: Vec<String>,
}

const SKETCH: &str = "\
Split a hard goal into lemmas. Each lemma must be clearly easier than the goal and true as stated, with all its conditions. Then prove the goal from them; that proof may not contain `sorry`.
Lemmas that are already proved are in the file and can be used. Lemmas that were abandoned did not work: take another way.
Look for lemmas the library already has before you state your own. Use at most 12 lemmas. If the goal is easy, prove it directly without any.";

/// Works on a long proof until it is finished or this turn's share is used (A12). `save` is
/// called after every step.
pub async fn work_on(
    task: &mut Task,
    desk: &Desk,
    blueprint: &mut Blueprint,
    save: &mut dyn FnMut(&Blueprint) -> io::Result<()>,
) -> Result<Progress, Ending> {
    let checker = lean(desk)?;
    let used_before = blueprint.used;
    if blueprint.next_share() == 0 {
        return Err(Ending::new(
            State::Limit,
            "The allowance for this proof is used up.",
        ));
    }
    let mut keep = |blueprint: &mut Blueprint, task: &Task| {
        blueprint.used = used_before + task.usage().output;
        save(blueprint).map_err(|error| {
            Ending::failed(format!("The map of the proof could not be saved: {error}"))
        })
    };
    loop {
        let step = if blueprint.main.is_none() {
            sketch(task, desk, checker.as_ref(), blueprint).await
        } else if let Some(index) = blueprint
            .lemmas
            .iter()
            .position(|lemma| lemma.state == LemmaState::Open)
        {
            prove(task, desk, blueprint, index).await
        } else {
            keep(blueprint, task)?;
            return assemble(checker.as_ref(), blueprint).await;
        };
        keep(blueprint, task)?;
        match step {
            Ok(()) => task.fresh_start(),
            Err(ending) if ending.state == State::Limit && task.is_out_of_tokens() => {
                return Ok(Progress::Paused);
            }
            Err(ending) => return Err(ending),
        }
    }
}

async fn sketch(
    task: &mut Task,
    desk: &Desk,
    lean: &dyn Checker,
    blueprint: &mut Blueprint,
) -> Result<(), Ending> {
    if blueprint.sketches >= SKETCHES {
        return Err(Ending::partial(format!(
            "{SKETCHES} ways to split this goal did not work. {} lemmas were proved and are kept.",
            blueprint.proved().count()
        )));
    }
    let source = blueprint.with_lemmas(
        blueprint
            .proved()
            .map(|(lemma, proof)| (lemma, Some(proof))),
    )?;
    let number = blueprint.goal_number(0);
    let goal = goals(lean, &source, &nth_hole(&source, number)?).await?;
    let abandoned: Vec<&Lemma> = blueprint
        .lemmas
        .iter()
        .filter(|lemma| matches!(lemma.state, LemmaState::Abandoned { .. }))
        .collect();
    let brief = Brief {
        instructions: SKETCH.into(),
        question: format!(
            "Split the goal at the `sorry` on line {}.\n{}{}{}",
            nth_hole(&source, number)?.line,
            data("the file", &source),
            data("the goal", &goal),
            data("abandoned lemmas", &json!(abandoned).to_string())
        ),
    };
    let tools = Tools::reading(desk).with_lean(desk);
    let map = &*blueprint;
    let (main, new) = task
        .converse(brief, &tools, async |answer: Sketch, _| {
            if let Some(end) = unable(&answer.unable) {
                return Ok(end);
            }
            let new = match new_lemmas(answer.lemmas, map) {
                Ok(new) => new,
                Err(why) => return Ok(Judgement::back(why.clone(), why)),
            };
            if words(&answer.main)
                .iter()
                .any(|(_, word)| matches!(word.as_str(), "sorry" | "admit"))
            {
                return Ok(Judgement::back(
                    "unfinished sketch",
                    "The proof of the goal from the lemmas contains `sorry`.",
                ));
            }
            let proved = map.proved().map(|(lemma, proof)| (lemma, Some(proof)));
            let text = map.with_lemmas(proved.chain(new.iter().map(|lemma| (lemma, None))))?;
            let hole = nth_hole(&text, map.goal_number(new.len()))?;
            let report = lean
                .compile(&hole.fill(&text, &answer.main))
                .await
                .map_err(|error| Ending::failed(error.to_string()))?;
            if !report.compiles() {
                let errors = errors(&report);
                return Ok(Judgement::back(
                    errors.lines().next().unwrap_or_default(),
                    format!("The goal does not follow yet:\n{errors}"),
                ));
            }
            if let Some(lemma) = quickly_false(lean, map, &new).await? {
                return Ok(Judgement::back(
                    "false lemma",
                    format!("Lean can show that the lemma {lemma} is false."),
                ));
            }
            Ok(Judgement::Accept((answer.main, new)))
        })
        .await?;
    blueprint.sketches += 1;
    blueprint.main = Some(main);
    blueprint.lemmas.extend(new);
    Ok(())
}

fn new_lemmas(said: Vec<SketchLemma>, blueprint: &Blueprint) -> Result<Vec<Lemma>, String> {
    if said.len() > MOST_LEMMAS {
        return Err(format!("Use at most {MOST_LEMMAS} lemmas."));
    }
    let mut taken: BTreeSet<String> = blueprint
        .lemmas
        .iter()
        .map(|lemma| lemma.name.clone())
        .collect();
    taken.extend(words(&blueprint.source).into_iter().map(|(_, word)| word));
    let mut new = Vec::new();
    for lemma in said {
        let good = lemma.name.chars().next().is_some_and(char::is_alphabetic)
            && lemma
                .name
                .chars()
                .all(|character| is_name_character(character) && character != '.');
        if !good || !taken.insert(lemma.name.clone()) {
            return Err(format!("`{}` is not a new name.", lemma.name));
        }
        Signature::parse(&lemma.statement)
            .map_err(|why| format!("The lemma {} is not a statement: {why}.", lemma.name))?;
        new.push(Lemma {
            name: lemma.name,
            statement: lemma.statement,
            idea: plain(&lemma.idea),
            needs: lemma.needs,
            state: LemmaState::Open,
        });
    }
    Ok(new)
}

/// The first new lemma that Lean can refute by calculation.
async fn quickly_false(
    lean: &dyn Checker,
    blueprint: &Blueprint,
    new: &[Lemma],
) -> Result<Option<String>, Ending> {
    for lemma in new {
        let statement = Signature::parse(&lemma.statement).map_err(Ending::failed)?;
        let refuted = Lemma {
            name: format!("{}_refuted", lemma.name),
            statement: format!(": ¬ ({})", statement.closed()),
            idea: String::new(),
            needs: Vec::new(),
            state: LemmaState::Open,
        };
        let text =
            blueprint.with_lemmas(std::iter::once((&refuted, Some(quick::refute().as_str()))))?;
        if lean
            .compile(&text)
            .await
            .is_ok_and(|report| report.compiles())
        {
            return Ok(Some(lemma.name.clone()));
        }
    }
    Ok(None)
}

async fn prove(
    task: &mut Task,
    desk: &Desk,
    blueprint: &mut Blueprint,
    index: usize,
) -> Result<(), Ending> {
    let lemma = blueprint.lemmas[index].clone();
    task.note(format!("Working on the lemma {}.", lemma.name));
    // Only lemmas that are proved are in view, so a proof cannot rest on an open one.
    let proved = blueprint
        .proved()
        .map(|(lemma, proof)| (lemma, Some(proof)));
    let source = blueprint.with_lemmas(proved.chain(std::iter::once((&lemma, None))))?;
    let number = blueprint.holes_before()?;
    let state = match finish_with(task, desk, &source, number, Some(&lemma.idea), true).await {
        Ok(finished) => LemmaState::Proved {
            proof: finished.proof,
        },
        Err(Ending {
            state: State::Partial | State::Limit,
            why,
        }) if !task.is_out_of_tokens() => {
            // The plan rests on this lemma, so another plan is needed.
            blueprint.main = None;
            for other in &mut blueprint.lemmas {
                if other.state == LemmaState::Open {
                    other.state = LemmaState::Abandoned {
                        why: "the plan it belonged to did not work".into(),
                    };
                }
            }
            LemmaState::Abandoned { why }
        }
        Err(ending) => return Err(ending),
    };
    blueprint.lemmas[index].state = state;
    Ok(())
}

/// Puts everything together and lets the gate judge the whole.
async fn assemble(lean: &dyn Checker, blueprint: &mut Blueprint) -> Result<Progress, Ending> {
    let main = blueprint.main.clone().unwrap_or_default();
    let text = blueprint.with_lemmas(
        blueprint
            .proved()
            .map(|(lemma, proof)| (lemma, Some(proof))),
    )?;
    let file = nth_hole(&text, blueprint.goal_number(0))?.fill(&text, &main);
    match judge(lean, &blueprint.source, &file, |verdict| verdict).await? {
        Judgement::Accept(verdict) => Ok(Progress::Finished { file, verdict }),
        Judgement::SendBack { feedback, .. } => {
            blueprint.main = None;
            Err(Ending::partial(format!(
                "The pieces were proved, but not the whole. {feedback}"
            )))
        }
        Judgement::GiveUp(why) => Err(Ending::partial(why)),
    }
}

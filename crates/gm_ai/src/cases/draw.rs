//! A3, draw. The model writes a storyboard, an [`Author`](crate::storyboard::Author) computes the scene.

use std::collections::BTreeSet;
use std::time::Duration;

use gm_scene::{Origin, Scene, Status};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::unable;
use crate::desk::Desk;
use crate::shown::{data, plain};
use crate::storyboard::{Storyboard, TemplateInfo};
use crate::{Brief, Ending, Judgement, State, Task, Tools};

/// Layout repairs before the best scene so far is taken (`GM-AGT-22`).
const REPAIRS: u32 = 3;

/// How many templates a model on this computer reads about. It takes minutes to read all of
/// them on a processor, and then mixes them up (`GM-LOC-11`).
const SHORTLIST: usize = 4;
/// What is left of the task's time when the learner gets a simpler picture instead.
const TO_FALL_BACK: Duration = Duration::from_secs(5);

/// A scene for the learner to accept or not.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Drawing {
    pub scene: Scene,
    /// Missing when the fallback is shown.
    pub storyboard: Option<Storyboard>,
    /// Steps that differ from the version before, counted from 1.
    pub changed_steps: Vec<usize>,
    /// What is still not right, in words.
    pub remarks: Vec<String>,
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    storyboard: Option<Storyboard>,
}

const DRAW: &str = "\
Plan a short animated explanation as a storyboard for one of the templates. You choose what to show and what to say. GrandMath computes positions, times and all numbers.
Use 3 to 8 steps. Each step changes one thing and says in one or two sentences what to look at. At least one step asks the learner to predict something before it is shown; `answerFrom` names the value that the template computes. Never write the answer, and never state a number that the template does not compute.
Start from a small concrete case. Keep titles under 40 characters and narrations under 200.
In `show`, copy the name of a part of the chosen template exactly, such as `step:1`, and no other word. Use the parts in their order, each one once. `parameters` holds only numbers that the template lists.
If no template draws what the learner asks for, answer with `unable` and say so in one sentence. Never bend a template to another subject.
Name as anchors only declarations that a tool result showed you.";

/// For a model on this computer. Its own sentences about a picture were often wrong, so it
/// chooses and the template tells (`GM-LOC-13`).
const CHOOSE: &str = "\
Choose the template whose picture shows what the learner asks for, and the numbers in it. GrandMath draws the picture and explains it in its own words.
Copy the template's `name` exactly. `parameters` holds only what that template lists, with the learner's numbers where they gave some. Leave `steps` empty. `declaration` is the one you were given, or null.
Most wishes have no fitting template. If none draws the very subject that the learner asks for, answer with `unable` and say so in one sentence. Never take a template about another subject.";

/// Draws a declaration or an idea (A3), or changes an earlier storyboard (`GM-AGT-21`).
pub async fn draw(
    task: &mut Task,
    desk: &Desk,
    declaration: Option<&str>,
    wish: &str,
    earlier: Option<&Storyboard>,
) -> Result<Drawing, Ending> {
    let author = desk
        .author
        .clone()
        .ok_or_else(|| Ending::failed("There are no templates to draw with yet."))?;
    let known = declaration.and_then(|name| desk.library.declaration(name));
    let mut templates = author.templates();
    let local = task.is_local();
    if local {
        let about = format!("{wish} {}", declaration.unwrap_or_default());
        let used = earlier.map(|story| story.template.as_str());
        templates = shortlist(templates, &about, known.is_some(), used);
    }
    let question = format!(
        "{}{}{}{}",
        data("the learner's wish", wish),
        known
            .as_ref()
            .map(|found| data("the declaration to explain", &json!(found).to_string()))
            .unwrap_or_default(),
        earlier
            .map(|story| data(
                "the storyboard to change; keep every step the wish does not touch",
                &json!(story).to_string()
            ))
            .unwrap_or_default(),
        data("the templates", &json!(templates).to_string()),
    );
    let mut best: Option<(usize, Drawing)> = None;
    let mut repairs = 0;
    let time = task.settings().limits.time().saturating_sub(TO_FALL_BACK);
    let tools = Tools::reading(desk);
    let conversation = task.converse(
        Brief {
            instructions: if local { CHOOSE } else { DRAW }.into(),
            question,
        },
        &tools,
        async |answer: Answer, _| {
            if let Some(end) = unable(&answer.unable) {
                return Ok(end);
            }
            let Some(mut storyboard) = answer.storyboard else {
                return Ok(Judgement::back("empty", "`storyboard` is missing."));
            };
            if local {
                storyboard.title.clear();
                storyboard.steps.clear();
            }
            tidy(&mut storyboard);
            let problems = match author
                .build(&storyboard)
                .map(|scene| stamp(scene, &storyboard, desk))
            {
                Err(problems) => problems,
                Ok(Err(fault)) => vec![fault],
                Ok(Ok(scene)) => {
                    let remarks = author.check_layout(&scene);
                    let drawing = Drawing {
                        changed_steps: earlier
                            .map(|earlier| storyboard.changed_steps(earlier))
                            .unwrap_or_default(),
                        scene,
                        storyboard: Some(storyboard),
                        remarks: remarks.clone(),
                    };
                    if remarks.is_empty() {
                        return Ok(Judgement::Accept(drawing));
                    }
                    if best
                        .as_ref()
                        .is_none_or(|(faults, _)| remarks.len() < *faults)
                    {
                        best = Some((remarks.len(), drawing));
                    }
                    repairs += 1;
                    if repairs > REPAIRS {
                        return Ok(Judgement::GiveUp(
                            "Some parts of the picture still overlap.".into(),
                        ));
                    }
                    remarks
                }
            };
            let text = problems.join("\n");
            Ok(Judgement::back(
                text.clone(),
                format!("The scene could not be drawn well:\n{text}"),
            ))
        },
    );
    let result = tokio::time::timeout(time, conversation)
        .await
        .unwrap_or_else(|_| Err(Ending::new(State::Limit, "It reached the time limit.")));
    match result {
        // The learner always gets a picture, unless they stopped or the provider failed.
        Err(Ending {
            state: State::Partial | State::Limit | State::Refused,
            why,
        }) => Ok(best.map_or_else(
            || {
                let title = known.as_ref().map_or(wish, |found| &found.name);
                Drawing {
                    scene: author.fallback(declaration, title),
                    storyboard: None,
                    changed_steps: Vec::new(),
                    remarks: vec![why],
                }
            },
            |(_, drawing)| drawing,
        )),
        other => other,
    }
}

/// The templates whose description has the most in common with the wish. Those that draw a
/// declaration stay when there is one, and so does the one that is already in use.
fn shortlist(
    templates: Vec<TemplateInfo>,
    wish: &str,
    has_declaration: bool,
    used: Option<&str>,
) -> Vec<TemplateInfo> {
    let words = |text: &str| -> BTreeSet<String> {
        text.to_lowercase()
            .split(|sign: char| !sign.is_alphanumeric())
            .filter(|word| word.chars().count() > 2)
            .map(|word| word.chars().take(5).collect())
            .collect()
    };
    let about: Vec<BTreeSet<String>> = templates
        .iter()
        .map(|it| words(&format!("{} {} {}", it.name, it.description, it.parts)))
        .collect();
    let wished = words(wish);
    let score = |known: &BTreeSet<String>| -> usize {
        // A word that is in every description says little about one.
        let common = |word: &String| about.iter().filter(|all| all.contains(word)).count();
        let shared = known.intersection(&wished);
        shared.map(|word| 100 * about.len() / common(word)).sum()
    };
    let mut ranked: Vec<(usize, TemplateInfo)> = about.iter().map(score).zip(templates).collect();
    ranked.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let (mut kept, mut others) = (Vec::new(), Vec::new());
    for (_, template) in ranked {
        if Some(template.name.as_str()) == used
            || has_declaration && template.name.starts_with("T-")
        {
            kept.push(template);
        } else {
            others.push(template);
        }
    }
    let others = others
        .into_iter()
        .filter(|template| !template.name.starts_with("T-"));
    kept.extend(others.take(SHORTLIST));
    kept
}

fn tidy(storyboard: &mut Storyboard) {
    storyboard.title = plain(&storyboard.title);
    for step in &mut storyboard.steps {
        step.title = plain(&step.title);
        step.narration = plain(&step.narration);
        if let Some(question) = &mut step.question {
            question.ask = plain(&question.ask);
        }
    }
}

/// Writes where the scene comes from and how far its mathematics is checked. The host does
/// this, whatever the scene said before (`GM-AGT-12`), and then checks the whole scene.
fn stamp(mut scene: Scene, storyboard: &Storyboard, desk: &Desk) -> Result<Scene, String> {
    let declaration = storyboard
        .declaration
        .as_deref()
        .and_then(|name| desk.library.declaration(name));
    scene.source.origin = Origin::Ai;
    scene.source.status = declaration
        .as_ref()
        .map_or(Status::Illustration, |found| found.status);
    scene.source.module = declaration.as_ref().map(|found| found.module.clone());
    scene.source.declaration = declaration.map(|found| found.name);
    scene.source.axioms = None;
    for step in &mut scene.steps {
        // An anchor that leads nowhere is worse than none.
        let place = step
            .anchor
            .as_ref()
            .and_then(|anchor| anchor.declaration.as_deref())
            .map(|name| desk.library.declaration(name));
        if let (Some(anchor), Some(place)) = (&mut step.anchor, place) {
            match place {
                Some(found) => {
                    anchor.path = found.path;
                    anchor.line = u32::try_from(found.line).ok();
                }
                None => step.anchor = None,
            }
        }
    }
    let bytes = serde_json::to_vec(&scene).map_err(|error| error.to_string())?;
    Scene::from_json(&bytes).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_model_reads_about_the_templates_that_fit() {
        let template = |name: &str, description: &str| TemplateInfo {
            name: name.into(),
            description: description.into(),
            parameters: json!({}),
            parts: "step:1: Start".into(),
        };
        let all = || {
            let mut all = vec![
                template("T-proof", "What a theorem rests on. Needs `declaration`."),
                template("handshakes", "Dots and lines: a graph of people."),
                template("clock-arithmetic", "Arithmetic on a clock with n hours."),
            ];
            all.extend((0..9).map(|n| template(&format!("other-{n}"), "Something else.")));
            all
        };
        let names = |wish, known, used| -> Vec<String> {
            let found = shortlist(all(), wish, known, used);
            found.into_iter().map(|it| it.name).collect()
        };
        let clock = names("Show addition on clocks", false, None);
        assert_eq!(
            (clock[0].as_str(), clock.len()),
            ("clock-arithmetic", SHORTLIST)
        );
        assert!(names("What does it need?", true, None).contains(&"T-proof".to_owned()));
        // A change keeps the picture that it is about.
        assert_eq!(
            names("Slower, please", false, Some("handshakes"))[0],
            "handshakes"
        );
    }
}

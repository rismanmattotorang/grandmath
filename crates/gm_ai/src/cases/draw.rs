//! A3, draw. The model writes a storyboard, an [`Author`](crate::storyboard::Author) computes the scene.

use gm_scene::{Origin, Scene, Status};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::unable;
use crate::desk::Desk;
use crate::shown::{data, plain};
use crate::storyboard::Storyboard;
use crate::{Brief, Ending, Judgement, State, Task, Tools};

/// Layout repairs before the best scene so far is taken (`GM-AGT-22`).
const REPAIRS: u32 = 3;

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
Name as anchors only declarations that a tool result showed you.";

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
        data("the templates", &json!(author.templates()).to_string()),
    );
    let mut best: Option<(usize, Drawing)> = None;
    let mut repairs = 0;
    let result = task
        .converse(
            Brief {
                instructions: DRAW.into(),
                question,
            },
            &Tools::reading(desk),
            async |answer: Answer, _| {
                if let Some(end) = unable(&answer.unable) {
                    return Ok(end);
                }
                let Some(mut storyboard) = answer.storyboard else {
                    return Ok(Judgement::back("empty", "`storyboard` is missing."));
                };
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
        )
        .await;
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

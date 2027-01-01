//! What the model writes for a scene: what to show and say, never where or when
//! (`GM-AGT-18`). An [`Author`] turns it into a scene with ordinary code.

use gm_scene::Scene;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Storyboard {
    /// The name of one of the templates.
    pub template: String,
    pub title: String,
    /// The full name of the declaration that the scene explains, if there is one.
    pub declaration: Option<String>,
    pub parameters: Vec<Parameter>,
    pub steps: Vec<StoryStep>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub name: String,
    /// The value as JSON, such as `[48, 18]` or `"squares"`.
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryStep {
    /// The part of the template this step shows.
    pub show: String,
    pub title: String,
    pub narration: String,
    /// The full name of a declaration to open from this step.
    pub anchor: Option<String>,
    pub question: Option<Question>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Question {
    pub ask: String,
    /// The name of a value that the template computes. The answer itself is never written
    /// here (`GM-AGT-19`).
    pub answer_from: String,
}

/// A template as the model sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateInfo {
    pub name: String,
    pub description: String,
    /// Each parameter with its JSON schema.
    pub parameters: Value,
    /// What `show` and `answerFrom` may name.
    pub parts: String,
}

/// Builds scenes. `gm_author` implements it.
pub trait Author: Send + Sync {
    fn templates(&self) -> Vec<TemplateInfo>;
    /// The same storyboard must give the same scene. Errors are sentences for the model.
    fn build(&self, storyboard: &Storyboard) -> Result<Scene, Vec<String>>;
    /// Text off the canvas, text over text, nodes without a role (`GM-AGT-22`).
    fn check_layout(&self, scene: &Scene) -> Vec<String>;
    /// What to show when no storyboard works. It always succeeds.
    fn fallback(&self, declaration: Option<&str>, title: &str) -> Scene;
}

impl Storyboard {
    /// The steps that differ from an earlier version, counted from 1 (`GM-AGT-21`).
    pub fn changed_steps(&self, earlier: &Self) -> Vec<usize> {
        if (&self.template, &self.parameters) != (&earlier.template, &earlier.parameters) {
            return (1..=self.steps.len()).collect();
        }
        (0..self.steps.len().max(earlier.steps.len()))
            .filter(|&index| self.steps.get(index) != earlier.steps.get(index))
            .map(|index| index + 1)
            .collect()
    }
}

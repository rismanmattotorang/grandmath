//! Puts words on a picture. A storyboard names moments that a template has computed and
//! says something about them; it has no positions, times or numbers of its own
//! (`GM-AGT-18`, `GM-AGT-19`).

use gm_scene::Scene;
use serde::{Deserialize, Serialize};

use crate::picture::{Moment, Picture};
use crate::{AuthorError, Subject};

/// The words for one moment of a picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoryStep {
    /// The name of a moment, such as `call:0`.
    pub show: String,
    pub title: String,
    pub narration: String,
    /// Asked before the animation goes on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<String>,
}

/// The moments a storyboard can name, in order.
pub fn moments(picture: &Picture) -> &[Moment] {
    &picture.moments
}

/// The scene with the template's own words.
pub fn scene(subject: &Subject, picture: Picture) -> Result<Scene, AuthorError> {
    picture.into_scene(subject)
}

/// The scene with the words of a storyboard. Moments without a step play as part of the
/// step before. The picture waits where the new words need more time.
pub fn told(
    subject: &Subject,
    mut picture: Picture,
    steps: &[StoryStep],
) -> Result<Scene, AuthorError> {
    let mut words: Vec<Option<&StoryStep>> = vec![None; picture.moments.len()];
    let mut next = 0;
    for (number, step) in steps.iter().enumerate() {
        let found = picture
            .moments
            .iter()
            .position(|moment| moment.name == step.show)
            .ok_or_else(|| AuthorError::UnknownMoment {
                found: step.show.clone(),
                known: picture
                    .moments
                    .iter()
                    .map(|moment| moment.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", "),
            })?;
        if found < next {
            return Err(AuthorError::Order(number + 1));
        }
        next = found + 1;
        words[found] = Some(step);
    }
    let mut kept = Vec::new();
    for (at, step) in words.into_iter().enumerate() {
        let moment = &picture.moments[at];
        match step {
            Some(step) => kept.push(Moment {
                title: step.title.clone(),
                say: step.narration.clone(),
                ask: step.ask.clone(),
                ..moment.clone()
            }),
            // A scene starts with a step, so the first moment keeps its own words.
            None if at == 0 => kept.push(moment.clone()),
            None => {}
        }
    }
    picture.moments = kept;
    picture.wait_for_words();
    picture.into_scene(subject)
}

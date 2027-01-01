//! GrandMath's lessons. Each one is a function from a few whole numbers, which the learner
//! can change, to a scene: the same numbers give the same bytes (`GM-AUT-2`). What can be
//! computed is computed here, and what is only a schematic says so (`GM-RH-3`).

mod board;
mod lattices;
mod motions;
pub mod number;
mod numbers;
mod plane;
mod statements;
mod zeros;
mod zeta;

use std::collections::BTreeMap;

use gm_compute::Dispatcher;
use gm_scene::Scene;
use serde::{Deserialize, Serialize};

/// Something the learner can change.
#[derive(Clone, Copy, Debug)]
pub struct Parameter {
    pub id: &'static str,
    pub label: &'static str,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub start: i32,
    /// The value in words.
    pub text: fn(i32) -> String,
}

/// A parameter with its present value, as a stage shows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Setting {
    pub id: String,
    pub label: String,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub value: i32,
    pub text: String,
}

/// A lesson that the learner can change.
#[derive(Clone, Copy)]
pub struct Exploration {
    pub id: &'static str,
    pub parameters: &'static [Parameter],
    build: fn(&Values<'_>) -> Scene,
}

/// The numbers of one picture, and the device for heavy sums.
pub(crate) struct Values<'a> {
    numbers: BTreeMap<&'static str, i32>,
    pub device: &'a Dispatcher,
}

impl Values<'_> {
    /// Names come from the same table as the parameters, and a test builds every lesson.
    pub fn get(&self, id: &str) -> i32 {
        self.numbers.get(id).copied().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ExploreError {
    #[error("there is no lesson {0:?}")]
    UnknownLesson(String),
    #[error("{lesson} has no number {name:?}")]
    UnknownParameter { lesson: &'static str, name: String },
    #[error("{name} must be from {min} to {max}")]
    OutOfRange {
        name: &'static str,
        min: i32,
        max: i32,
    },
}

/// Every lesson, in no particular order. Learning paths put them in theirs.
pub fn all() -> impl Iterator<Item = &'static Exploration> {
    numbers::ALL
        .iter()
        .chain(motions::ALL)
        .chain(plane::ALL)
        .chain(zeta::ALL)
        .chain(lattices::ALL)
        .chain(statements::ALL)
}

pub fn find(id: &str) -> Result<&'static Exploration, ExploreError> {
    all()
        .find(|exploration| exploration.id == id)
        .ok_or_else(|| ExploreError::UnknownLesson(id.to_owned()))
}

impl Exploration {
    /// The scene for `chosen`. Numbers that are not named keep their start.
    pub fn scene(
        &self,
        chosen: &BTreeMap<String, i32>,
        device: &Dispatcher,
    ) -> Result<Scene, ExploreError> {
        let numbers = self
            .settings(chosen)?
            .iter()
            .zip(self.parameters)
            .map(|(setting, parameter)| (parameter.id, setting.value))
            .collect();
        Ok((self.build)(&Values { numbers, device }))
    }

    /// The parameters with the values of `chosen`.
    pub fn settings(&self, chosen: &BTreeMap<String, i32>) -> Result<Vec<Setting>, ExploreError> {
        if let Some(name) = chosen
            .keys()
            .find(|name| self.parameters.iter().all(|known| known.id != **name))
        {
            return Err(ExploreError::UnknownParameter {
                lesson: self.id,
                name: name.clone(),
            });
        }
        self.parameters
            .iter()
            .map(|parameter| {
                let &Parameter {
                    id, min, max, step, ..
                } = parameter;
                let value = chosen.get(id).copied().unwrap_or(parameter.start);
                if !(min..=max).contains(&value) {
                    return Err(ExploreError::OutOfRange { name: id, min, max });
                }
                Ok(Setting {
                    id: id.into(),
                    label: parameter.label.into(),
                    min,
                    max,
                    step,
                    value,
                    text: (parameter.text)(value),
                })
            })
            .collect()
    }
}

const fn parameter(
    id: &'static str,
    label: &'static str,
    [min, max]: [i32; 2],
    start: i32,
) -> Parameter {
    Parameter {
        id,
        label,
        min,
        max,
        step: 1,
        start,
        text: plain,
    }
}

fn plain(value: i32) -> String {
    number::decimal(i64::from(value), 0)
}

fn tenths(value: i32) -> String {
    number::decimal(i64::from(value), 1)
}

fn hundredths(value: i32) -> String {
    number::decimal(i64::from(value), 2)
}

fn degrees(value: i32) -> String {
    format!("{value}°")
}

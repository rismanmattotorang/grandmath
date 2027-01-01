//! GrandMath scenes, version 1: types, validation and the integer evaluator.
//!
//! A scene is data. What it shows at a tick is a pure function of `(scene, tick)`, computed
//! with integers only, so that every renderer draws the same picture (`GM-SCENE-1`,
//! `GM-SCENE-2`). The format is described in `SPECS.md`, section 5.

mod check;
mod data;
mod evaluate;
mod model;

pub use check::{Limits, SceneError, Violation, load};
pub use data::*;
pub use evaluate::{ease, sample};
pub use model::*;

impl Track {
    /// The value of this track at `tick`.
    pub fn value_at(&self, tick: i32) -> i32 {
        sample(&self.keys, tick)
    }
}

impl Scene {
    /// Reads and validates a scene with the default [`Limits`].
    pub fn from_json(bytes: &[u8]) -> Result<Self, SceneError> {
        load(bytes, &Limits::default())
    }

    /// The checks of [`Scene::from_json`] for a scene that was made in code.
    pub fn check(&self) -> Result<(), SceneError> {
        check::check(self, &Limits::default())
    }

    /// Every animated property at `tick`, in the order of `tracks`.
    pub fn values_at(&self, tick: i32) -> impl Iterator<Item = (&Track, i32)> {
        self.tracks
            .iter()
            .map(move |track| (track, track.value_at(tick)))
    }

    /// The step that is showing at `tick`: the last one that has started.
    pub fn step_at(&self, tick: i32) -> usize {
        self.steps
            .partition_point(|step| step.t <= tick)
            .saturating_sub(1)
    }
}

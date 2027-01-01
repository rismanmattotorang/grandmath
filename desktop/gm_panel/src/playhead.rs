//! Where playback is. The clock decides which tick is shown and nothing else: the picture
//! at a tick does not depend on how the learner got there (`GM-SCENE-2`).

use std::time::{Duration, Instant};

use gm_scene::Scene;

#[derive(Clone, Debug)]
pub struct Playhead {
    tick: i32,
    duration: i32,
    /// Ticks just before a step that follows a question. Playback waits there.
    waits: Vec<i32>,
    playing: Option<Playing>,
}

#[derive(Clone, Copy, Debug)]
struct Playing {
    since: Instant,
    from: i32,
    until: i32,
}

impl Playhead {
    pub fn new(scene: &Scene) -> Self {
        let waits = scene
            .steps
            .windows(2)
            .filter(|pair| pair[0].ask.is_some())
            .map(|pair| pair[1].t - 1)
            .collect();
        Self {
            tick: 0,
            duration: scene.duration,
            waits,
            playing: None,
        }
    }

    pub fn tick(&self) -> i32 {
        self.tick
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// Playback has stopped so that the learner can answer a question.
    pub fn is_waiting(&self) -> bool {
        !self.is_playing() && self.waits.contains(&self.tick)
    }

    /// Starts from here, or from the beginning when the end has been reached.
    pub fn play(&mut self, now: Instant) {
        if self.tick >= self.duration {
            self.tick = 0;
        }
        let until = self
            .waits
            .iter()
            .copied()
            .find(|wait| *wait > self.tick)
            .unwrap_or(self.duration);
        self.playing = Some(Playing {
            since: now,
            from: self.tick,
            until,
        });
    }

    pub fn pause(&mut self) {
        self.playing = None;
    }

    pub fn seek(&mut self, tick: i32) {
        self.playing = None;
        self.tick = tick.clamp(0, self.duration);
    }

    /// Moves to where the clock says playback is.
    pub fn advance(&mut self, now: Instant) {
        let Some(playing) = self.playing else { return };
        let elapsed: Duration = now.saturating_duration_since(playing.since);
        let elapsed = i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX);
        let reached = i64::from(playing.from).saturating_add(elapsed);
        if reached >= i64::from(playing.until) {
            self.tick = playing.until;
            self.playing = None;
        } else {
            self.tick = i32::try_from(reached).unwrap_or(playing.until);
        }
    }
}

/// The last tick of the step that shows at `tick`, where its animation has finished.
pub fn end_of_step(scene: &Scene, tick: i32) -> i32 {
    scene
        .steps
        .get(scene.step_at(tick) + 1)
        .map_or(scene.duration, |next| next.t - 1)
}

/// Where stepping back goes: the start of this step, or of the one before when already
/// near its start.
pub fn step_back(scene: &Scene, tick: i32) -> i32 {
    const NEAR: i32 = 500;
    let step = scene.step_at(tick);
    let start = scene.steps.get(step).map_or(0, |step| step.t);
    if tick - start > NEAR {
        return start;
    }
    step.checked_sub(1)
        .and_then(|previous| scene.steps.get(previous))
        .map_or(0, |step| step.t)
}

pub fn step_forward(scene: &Scene, tick: i32) -> i32 {
    scene
        .steps
        .get(scene.step_at(tick) + 1)
        .map_or(scene.duration, |next| next.t)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps at 0 (with a question), 2000, 5000, 7000 and 9500; 11000 ticks long.
    fn euclid() -> Scene {
        Scene::from_json(crate::LESSONS[0]).unwrap()
    }

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn waits_at_a_question_and_then_plays_to_the_end() {
        let mut playhead = Playhead::new(&euclid());
        let start = Instant::now();
        playhead.play(start);
        playhead.advance(after(start, 600));
        assert_eq!(playhead.tick(), 600);
        assert!(!playhead.is_waiting());
        playhead.advance(after(start, 60_000));
        assert_eq!(playhead.tick(), 1999);
        assert!(playhead.is_waiting());

        playhead.play(start);
        playhead.advance(after(start, 60_000));
        assert_eq!(playhead.tick(), 11_000);
        assert!(!playhead.is_playing() && !playhead.is_waiting());

        playhead.play(start);
        assert_eq!(playhead.tick(), 0);
    }

    #[test]
    fn seeking_stops_playback_and_stays_inside_the_scene() {
        let mut playhead = Playhead::new(&euclid());
        let start = Instant::now();
        playhead.play(start);
        playhead.seek(99_999);
        playhead.advance(after(start, 5));
        assert_eq!(playhead.tick(), 11_000);
        playhead.seek(-3);
        assert_eq!(playhead.tick(), 0);
    }

    #[test]
    fn steps_lead_from_start_to_end_and_back() {
        let scene = euclid();
        let mut forward = vec![0];
        while forward.last() != Some(&scene.duration) {
            forward.push(step_forward(&scene, *forward.last().unwrap()));
        }
        assert_eq!(forward, [0, 2000, 5000, 7000, 9500, 11_000]);
        assert_eq!(step_back(&scene, 11_000), 9500);
        assert_eq!(step_back(&scene, 9500), 7000);
        assert_eq!(step_back(&scene, 0), 0);
        assert_eq!(end_of_step(&scene, 2000), 4999);
        assert_eq!(end_of_step(&scene, 10_000), 11_000);
    }
}

//! Every lesson, at its start, at the ends of each number and at places between.

use std::collections::{BTreeMap, BTreeSet};

use gm_author::check_layout;
use gm_compute::Dispatcher;
use gm_explore::{Exploration, ExploreError, all, find};
use gm_scene::{Kind, Status};

/// Choices that a learner could make: the start, both ends of each number with the others
/// at their start, all corners of two, and some between.
fn choices(lesson: &Exploration) -> Vec<BTreeMap<String, i32>> {
    let mut choices = vec![BTreeMap::new()];
    for parameter in lesson.parameters {
        for value in [parameter.min, parameter.max] {
            choices.push([(parameter.id.to_owned(), value)].into());
        }
    }
    // A generator with a fixed seed, so that a failure comes back.
    let mut seed = 1_u32;
    for _ in 0..12 {
        let chosen = lesson.parameters.iter().map(|parameter| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let places = (parameter.max - parameter.min) / parameter.step + 1;
            let place = (seed >> 8) as i32 % places;
            (
                parameter.id.to_owned(),
                parameter.min + place * parameter.step,
            )
        });
        choices.push(chosen.collect());
    }
    choices
}

#[test]
fn every_choice_gives_a_clean_picture() {
    let device = Dispatcher::processor();
    let mut troubles = Vec::new();
    for lesson in all() {
        let times =
            |scene: &gm_scene::Scene| scene.steps.iter().map(|step| step.t).collect::<Vec<_>>();
        let start = lesson.scene(&BTreeMap::new(), &device).unwrap();
        for chosen in choices(lesson) {
            let scene = lesson.scene(&chosen, &device).unwrap();
            if let Err(error) = scene.check() {
                panic!("{} {chosen:?}: {error:?}", lesson.id);
            }
            assert_eq!(scene.id, lesson.id);
            // A slider changes the picture and not the place in the lesson.
            assert_eq!(
                (times(&scene), scene.duration),
                (times(&start), start.duration),
                "{} {chosen:?}",
                lesson.id
            );
            for trouble in check_layout(&scene) {
                troubles.push(format!("{} {chosen:?}: {trouble}", lesson.id));
            }
        }
    }
    assert!(
        troubles.is_empty(),
        "{} troubles\n{}",
        troubles.len(),
        troubles.join("\n")
    );
}

#[test]
fn the_same_numbers_give_the_same_bytes() {
    let device = Dispatcher::processor();
    for lesson in all() {
        let bytes =
            || serde_json::to_vec(&lesson.scene(&BTreeMap::new(), &device).unwrap()).unwrap();
        assert_eq!(bytes(), bytes(), "{}", lesson.id);
    }
}

#[test]
fn names_are_unique_and_starts_are_allowed() {
    let names: BTreeSet<_> = all().map(|lesson| lesson.id).collect();
    assert_eq!(names.len(), all().count());
    for lesson in all() {
        for parameter in lesson.parameters {
            assert!(
                (parameter.min..=parameter.max).contains(&parameter.start),
                "{} {}",
                lesson.id,
                parameter.id
            );
            assert_eq!(
                (parameter.start - parameter.min) % parameter.step,
                0,
                "{} {}",
                lesson.id,
                parameter.id
            );
        }
    }
}

#[test]
fn claims_name_their_source_and_are_never_called_checked() {
    let device = Dispatcher::processor();
    for lesson in all() {
        let scene = lesson.scene(&BTreeMap::new(), &device).unwrap();
        let source = &scene.source;
        match source.status {
            // GM-RH-1 and GM-RH-4
            Status::Claimed => {
                assert!(
                    source.repo.is_some() && source.rev.as_ref().is_some_and(|rev| rev.len() == 40)
                );
                assert!(
                    scene.steps.iter().any(|step| step.anchor.is_some()),
                    "{}",
                    lesson.id
                );
            }
            status => assert_eq!(status, Status::Illustration, "{}", lesson.id),
        }
        // The core profile, so that the app itself can play it.
        assert!(scene.nodes.iter().all(|node| node.kind != Kind::Surface3d));
        assert!(
            scene.steps.iter().any(|step| step.ask.is_some()) || lesson.parameters.is_empty(),
            "{}",
            lesson.id
        );
    }
}

#[test]
fn refuses_what_it_does_not_know() {
    let device = Dispatcher::processor();
    assert!(matches!(
        find("nothing"),
        Err(ExploreError::UnknownLesson(_))
    ));
    let clock = find("clock-arithmetic").unwrap();
    let wrong = clock.scene(&[("z".to_owned(), 1)].into(), &device);
    assert!(matches!(wrong, Err(ExploreError::UnknownParameter { .. })));
    let large = clock.scene(&[("n".to_owned(), 1000)].into(), &device);
    assert!(matches!(large, Err(ExploreError::OutOfRange { .. })));
}

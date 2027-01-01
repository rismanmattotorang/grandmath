//! Scenes that must be refused, each with the path of its fault (`GM-SCENE-3`,
//! `GM-SCENE-4`, `GM-SCENE-5`).
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_scene::{Limits, Scene, SceneError, load};
use serde_json::{Value, json};

fn euclid() -> Value {
    serde_json::from_str(include_str!("../../../spec/examples/euclid-gcd.scene.json")).unwrap()
}

fn paths(document: &Value) -> Vec<String> {
    match Scene::from_json(document.to_string().as_bytes()) {
        Ok(_) => Vec::new(),
        Err(SceneError::Invalid(violations)) => violations
            .into_iter()
            .map(|violation| violation.path)
            .collect(),
        Err(other) => panic!("refused for another reason: {other}"),
    }
}

/// Changes one place of a valid scene and returns the paths that are refused.
fn with(pointer: &str, value: Value) -> Vec<String> {
    let mut document = euclid();
    let (parent, field) = pointer.rsplit_once('/').unwrap();
    let target = document.pointer_mut(parent).unwrap();
    match field.parse::<usize>() {
        Ok(index) => target[index] = value,
        Err(_) => target[field] = value,
    }
    paths(&document)
}

#[test]
fn the_example_is_accepted_and_survives_a_round_trip() {
    let scene = Scene::from_json(euclid().to_string().as_bytes()).unwrap();
    let written = serde_json::to_vec(&scene).unwrap();
    assert_eq!(Scene::from_json(&written).unwrap(), scene);
}

#[test]
fn each_fault_is_reported_at_its_path() {
    let cases = [
        ("/id", json!("Euclid"), "id"),
        ("/title", json!(""), "title"),
        ("/canvas/w", json!(0), "canvas.w"),
        ("/duration", json!(1.5), "duration"),
        ("/source/status", json!("proved"), "source.status"),
        ("/source/rev", json!("main"), "source.rev"),
        (
            "/source/contentHash",
            json!("blake3:0"),
            "source.contentHash",
        ),
        ("/nodes/0/colour", json!("red"), "nodes[0].colour"),
        ("/nodes/0/x", json!(2_147_483_648_i64), "nodes[0].x"),
        ("/nodes/0/opacity", json!(1001), "nodes[0].opacity"),
        ("/nodes/0/draw", json!(-1), "nodes[0].draw"),
        ("/nodes/0/w", json!(-1), "nodes[0].w"),
        ("/nodes/0/strokeWidth", json!(-1), "nodes[0].strokeWidth"),
        ("/tracks/0/keys/0/v", json!(-1), "tracks[0].keys[0].v"),
        ("/tracks/1/keys/1/v", json!(5000), "tracks[1].keys[1].v"),
        ("/nodes/0/parent", json!("nowhere"), "nodes[0].parent"),
        ("/nodes/0/parent", json!("frame"), "nodes[0].parent"),
        ("/nodes/0/points", json!([[0, 0]]), "nodes[0].points"),
        ("/nodes/1/id", json!("sq0"), "nodes[2].id"),
        ("/nodes/1/size", json!(0), "nodes[1].size"),
        ("/tracks/0/node", json!("nowhere"), "tracks[0].node"),
        ("/tracks/0/prop", json!("colour"), "tracks[0].prop"),
        ("/tracks/0/keys", json!([]), "tracks[0].keys"),
        ("/tracks/0/keys/1/t", json!(0), "tracks[0].keys[1].t"),
        ("/tracks/0/keys/1/t", json!(99999), "tracks[0].keys[1].t"),
        ("/tracks/0/keys/0/t", json!(-1), "tracks[0].keys[0].t"),
        ("/steps/0/t", json!(1), "steps"),
        ("/steps", json!([]), "steps"),
        ("/steps/4/anchor/line", json!(0), "steps[4].anchor.line"),
    ];
    for (pointer, value, expected) in cases {
        let found = with(pointer, value.clone());
        assert!(
            found.iter().any(|path| path == expected),
            "{pointer} = {value}: expected {expected}, found {found:?}"
        );
    }
}

#[test]
fn a_property_has_one_track() {
    let mut document = euclid();
    document["tracks"][2] = document["tracks"][1].clone();
    assert_eq!(paths(&document), ["tracks[2]"]);
}

#[test]
fn a_cycle_of_parents_is_reported_once() {
    let mut document = euclid();
    document["nodes"][0]["parent"] = json!("sq0");
    document["nodes"][2]["parent"] = json!("sq1");
    document["nodes"][3]["parent"] = json!("frame");
    assert_eq!(paths(&document), ["nodes[0].parent"]);
}

#[test]
fn a_claim_needs_a_declaration() {
    let mut document = euclid();
    document["source"] = json!({ "origin": "lean", "status": "claimed" });
    assert_eq!(paths(&document), ["source.declaration"]);
}

#[test]
fn a_later_version_is_refused_as_such() {
    let mut document = euclid();
    document["version"] = json!(2);
    document["somethingNew"] = json!(true);
    let refused = Scene::from_json(document.to_string().as_bytes());
    assert!(matches!(refused, Err(SceneError::UnsupportedVersion(_))));
}

#[test]
fn text_after_the_document_is_refused() {
    let document = format!("{} {{}}", euclid());
    assert!(Scene::from_json(document.as_bytes()).is_err());
}

#[test]
fn limits_are_enforced() {
    let bytes = euclid().to_string();
    let small = Limits {
        bytes: 10,
        ..Limits::default()
    };
    assert!(matches!(
        load(bytes.as_bytes(), &small),
        Err(SceneError::TooLarge { limit: 10, .. })
    ));
    for limits in [
        Limits {
            nodes: 6,
            ..Limits::default()
        },
        Limits {
            tracks: 11,
            ..Limits::default()
        },
    ] {
        assert!(matches!(
            load(bytes.as_bytes(), &limits),
            Err(SceneError::Invalid(_))
        ));
    }
}

#[test]
fn steps_are_found_by_time() {
    let scene = Scene::from_json(euclid().to_string().as_bytes()).unwrap();
    let found: Vec<usize> = [-5, 0, 1999, 2000, 11000]
        .iter()
        .map(|tick| scene.step_at(*tick))
        .collect();
    assert_eq!(found, [0, 0, 0, 1, 4]);
}

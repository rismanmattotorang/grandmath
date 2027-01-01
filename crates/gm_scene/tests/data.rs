//! The `data` of each kind is read by its type, and a fault in it names its place.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_scene::{Data, Scene, SceneError};
use serde_json::{Value, json};

fn scene(kind: &str, data: Value) -> Result<Scene, SceneError> {
    let mut document: Value =
        serde_json::from_str(include_str!("../../../spec/examples/euclid-gcd.scene.json")).unwrap();
    let mut node = json!({ "id": "extra", "kind": kind });
    if !data.is_null() {
        node["data"] = data;
    }
    document["nodes"] = json!([node]);
    document["tracks"] = json!([]);
    Scene::from_json(document.to_string().as_bytes())
}

fn paths(kind: &str, data: Value) -> Vec<String> {
    match scene(kind, data) {
        Err(SceneError::Invalid(found)) => found.into_iter().map(|found| found.path).collect(),
        Err(other) => panic!("refused for another reason: {other}"),
        Ok(_) => Vec::new(),
    }
}

fn chart(form: &str, points: Value) -> Value {
    json!({
        "type": form,
        "x": { "min": 0, "max": 10, "ticks": [{ "at": 5, "text": "5" }] },
        "y": { "label": "count", "min": -5, "max": 5 },
        "series": [{ "name": "a", "role": "teal", "points": points }]
    })
}

fn graph() -> Value {
    json!({
        "vertices": [
            { "id": "A.B", "label": "B", "x": 0, "y": 0, "w": 10, "h": 5 },
            { "id": "c", "label": "c", "role": "accent", "x": 0, "y": 20, "w": 10, "h": 5 }
        ],
        "edges": [{ "from": "A.B", "to": "c", "points": [[5, 5], [5, 20]] }]
    })
}

#[test]
fn good_data_is_read_by_kind() {
    let read = |kind, data| scene(kind, data).unwrap().nodes[0].typed_data().unwrap();
    assert!(matches!(read("code", Value::Null), Data::Code(_)));
    assert!(matches!(read("graph", graph()), Data::Graph(_)));
    assert!(matches!(
        read("matrix", json!({ "rows": [["1", "0"]] })),
        Data::Matrix(_)
    ));
    for form in ["line", "bar", "scatter"] {
        assert!(matches!(
            read("chart", chart(form, json!([[1, 2], [3, 4]]))),
            Data::Chart(_)
        ));
    }
    assert!(matches!(
        read("chart", chart("heatmap", json!([[1, 2, 3], [1, 3, 9]]))),
        Data::Chart(_)
    ));
}

#[test]
fn a_fault_names_its_place() {
    let with = |mut data: Value, pointer: &str, value: Value| {
        *data.pointer_mut(pointer).unwrap() = value;
        data
    };
    let line = || chart("line", json!([[1, 2], [3, 4]]));
    let cases = [
        (
            "code",
            json!({ "highlight": [[1, 2], [3, 2]] }),
            "data.highlight[1]",
        ),
        ("graph", Value::Null, "data"),
        (
            "graph",
            with(graph(), "/vertices/1/id", json!("A.B")),
            "data.vertices[1].id",
        ),
        (
            "graph",
            with(graph(), "/vertices/0/w", json!(-1)),
            "data.vertices[0].w",
        ),
        (
            "graph",
            with(graph(), "/vertices/0/x", json!("left")),
            "data.vertices[0].x",
        ),
        (
            "graph",
            with(graph(), "/edges/0/to", json!("d")),
            "data.edges[0].to",
        ),
        (
            "graph",
            with(graph(), "/edges/0/points", json!([[1, 1]])),
            "data.edges[0].points",
        ),
        ("matrix", json!({ "rows": [] }), "data.rows"),
        (
            "matrix",
            json!({ "rows": [["1", "2"], ["3"]] }),
            "data.rows[1]",
        ),
        ("chart", with(line(), "/type", json!("pie")), "data.type"),
        ("chart", with(line(), "/x/max", json!(0)), "data.x.max"),
        (
            "chart",
            with(line(), "/x/ticks/0/at", json!(11)),
            "data.x.ticks[0].at",
        ),
        (
            "chart",
            with(line(), "/series/0/points/1", json!([1, 4])),
            "data.series[0].points[1]",
        ),
        (
            "chart",
            with(line(), "/series/0/points/1", json!([3, 6])),
            "data.series[0].points[1]",
        ),
        (
            "chart",
            with(line(), "/series/0/points/1", json!([3])),
            "data.series[0].points[1]",
        ),
        ("surface3d", json!({}), "data"),
        ("surface3d", json!({ "grid": [[1, 2]] }), "data.grid"),
        (
            "surface3d",
            json!({ "grid": [[1, 2], [3]] }),
            "data.grid[1]",
        ),
        (
            "surface3d",
            json!({ "mesh": { "vertices": [[0, 0, 0]], "triangles": [[0, 0, 0], [0, 1, 0]] } }),
            "data.mesh.triangles[1]",
        ),
    ];
    for (kind, data, path) in cases {
        let found = paths(kind, data);
        assert!(
            found.contains(&format!("nodes[0].{path}")),
            "{path}: {found:?}"
        );
    }
}

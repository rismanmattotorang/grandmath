//! Every template gives a valid, readable scene and the same bytes each time, and the
//! layout check finds what it is there to find.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use gm_author::{
    AuthorError, Call, Dependencies, Dependency, Language, Picture, StoryStep, Subject, Trace,
    Trouble, check_layout, moments, proof, recursion, scene, statement, told,
};
use gm_scene::{Graph, Kind, Scene, Status, Vertex};

fn subject(word: &str, statement: &str) -> Subject {
    Subject {
        name: "Nat.Example.name".into(),
        word: word.into(),
        language: Language::Lean,
        module: "Example".into(),
        path: "Example.lean".into(),
        line: 7,
        doc: Some("What it is **about**. And more.".into()),
        statement: statement.into(),
        source: None,
        repo: None,
        rev: None,
        toolchain: None,
        status: Status::Illustration,
        axioms: None,
    }
}

fn readable(subject: &Subject, picture: &Picture) -> Scene {
    let made = scene(subject, picture.clone()).unwrap();
    assert_eq!(check_layout(&made), []);
    assert_eq!(made, scene(subject, picture.clone()).unwrap());
    made
}

fn names(picture: &Picture) -> Vec<&str> {
    moments(picture)
        .iter()
        .map(|moment| moment.name.as_str())
        .collect()
}

const GCD: &str = "def gcd (m n : Nat) : Nat :=\n  if m = 0 then n else gcd (n % m) m";

fn gcd() -> (Subject, Trace) {
    let calls = [
        ["48", "18"],
        ["18", "48"],
        ["12", "18"],
        ["6", "12"],
        ["0", "6"],
    ];
    let calls = calls
        .iter()
        .enumerate()
        .map(|(at, arguments)| Call {
            parent: at.checked_sub(1),
            arguments: arguments.iter().map(ToString::to_string).collect(),
            value: "6".into(),
        })
        .collect();
    (subject("def", "def gcd (m n : Nat) : Nat"), Trace { calls })
}

#[test]
fn a_statement_is_read_part_by_part() {
    let subject = subject(
        "theorem",
        "theorem name {G : Type*} [Group G] (a b : G) (h : a * b = 1) :\n    b * a = 1",
    );
    let picture = statement(&subject).unwrap();
    assert_eq!(
        names(&picture),
        ["statement", "given:0", "given:1", "given:2", "conclusion"]
    );
    let scene = readable(&subject, &picture);
    assert_eq!(
        scene.steps[1].say.as_deref(),
        Some("G is a type. G is a group.")
    );
    assert!(scene.steps[3].ask.is_some());
    assert_eq!(scene.summary.as_deref(), Some("What it is about."));
}

#[test]
fn a_statement_with_very_much_in_it_stays_readable() {
    let given: String = (0..40)
        .map(|at| format!(" (x{at} y{at} : Foo.Bar.Baz)\n"))
        .collect();
    let subject = subject("theorem", &format!("theorem name\n{given} : x1 = y1"));
    readable(&subject, &statement(&subject).unwrap());
}

#[test]
fn a_proof_shows_everything_before_what_uses_it() {
    let item = |name: &str, uses: &[usize]| Dependency {
        name: name.into(),
        word: "theorem".into(),
        doc: None,
        uses: uses.to_vec(),
    };
    let items = vec![
        item("T", &[1, 2]),
        item("A.x", &[3]),
        item("B.x", &[]),
        item("base", &[]),
    ];
    let subject = subject("theorem", "theorem name : P");
    let picture = proof(&subject, &Dependencies { items, hidden: 2 }).unwrap();
    assert_eq!(
        names(&picture),
        ["statement", "layer:0", "layer:1", "conclusion"]
    );
    let scene = readable(&subject, &picture);
    assert!(
        scene.steps[1]
            .say
            .as_deref()
            .unwrap()
            .contains("2 more are not shown")
    );
    let appears = |item: usize| {
        let id = format!("item-{item}");
        scene
            .tracks
            .iter()
            .find(|track| track.node == id)
            .unwrap()
            .keys[0]
            .t
    };
    assert!(appears(3) < appears(1) && appears(1) < appears(0) && appears(2) < appears(0));
}

#[test]
fn a_recursion_goes_down_and_its_values_come_back_up() {
    let (subject, trace) = gcd();
    let scene = readable(&subject, &recursion(&subject, GCD, &trace).unwrap());
    assert_eq!(scene.steps.len(), 7);
    assert_eq!(scene.steps.last().unwrap().title, "The value is 6");
    let starts = |id: &str| {
        scene
            .tracks
            .iter()
            .find(|track| track.node == id)
            .unwrap()
            .keys[0]
            .t
    };
    assert!(starts("value-4") < starts("value-0"));
}

#[test]
fn a_recursion_with_branches_or_many_calls_stays_readable() {
    let (subject, _) = gcd();
    let call = |parent, argument: usize| Call {
        parent,
        arguments: vec![argument.to_string()],
        value: "1".into(),
    };
    let mut tree = vec![call(None, 4)];
    for at in 0..7 {
        tree.extend([call(Some(at), at), call(Some(at), at + 1)]);
    }
    let chain = (0..60)
        .map(|at: usize| call(at.checked_sub(1), 60 - at))
        .collect();
    for calls in [tree, chain] {
        readable(
            &subject,
            &recursion(&subject, GCD, &Trace { calls }).unwrap(),
        );
    }
}

#[test]
fn a_storyboard_changes_words_and_waits_for_them() {
    let (subject, trace) = gcd();
    let picture = recursion(&subject, GCD, &trace).unwrap();
    let step = |show: &str, narration: String| StoryStep {
        show: show.into(),
        title: "Title".into(),
        narration,
        ask: None,
    };
    let steps = [
        step("call:0", "Long. ".repeat(40)),
        step("values", "Short.".into()),
    ];
    let scene = told(&subject, picture.clone(), &steps).unwrap();
    assert_eq!(check_layout(&scene), []);
    assert_eq!(scene.steps.len(), 3);
    assert!(scene.steps[2].t - scene.steps[1].t >= 9_000);

    let wrong = told(&subject, picture.clone(), &[step("call:99", String::new())]);
    assert!(matches!(wrong, Err(AuthorError::UnknownMoment { .. })));
    let turned = [steps[1].clone(), steps[0].clone()];
    assert!(matches!(
        told(&subject, picture, &turned),
        Err(AuthorError::Order(2))
    ));
}

#[test]
fn the_layout_check_finds_each_kind_of_trouble() {
    let (subject, trace) = gcd();
    let good = scene(&subject, recursion(&subject, GCD, &trace).unwrap()).unwrap();
    let troubles = |scene: &Scene| -> Vec<Trouble> {
        check_layout(scene)
            .into_iter()
            .map(|problem| problem.trouble)
            .collect()
    };
    let at = |id: &str| good.nodes.iter().position(|node| node.id == id).unwrap();

    let mut outside = good.clone();
    outside.nodes[at("call-4")].x = Some(1_580_000);
    assert!(troubles(&outside).contains(&Trouble::Outside));

    let mut covered = good.clone();
    covered.nodes[at("call-4")].y = covered.nodes[at("call-3")].y;
    assert!(troubles(&covered).contains(&Trouble::Covers("call-3".into())));

    let mut small = good.clone();
    let label = Vertex {
        id: "a".into(),
        label: "too long for it".into(),
        role: None,
        x: 0,
        y: 0,
        w: 50_000,
        h: 50_000,
    };
    let graph = Graph {
        vertices: vec![label],
        edges: Vec::new(),
    };
    small.nodes.push(graph.into_node("graph"));
    assert!(troubles(&small).contains(&Trouble::LabelTooWide("too long for it".into())));

    let mut unseen = good.clone();
    let path = unseen
        .nodes
        .iter()
        .position(|node| node.kind == Kind::Path)
        .unwrap();
    unseen.nodes[path].stroke = None;
    assert_eq!(troubles(&unseen), [Trouble::NoRole]);
}

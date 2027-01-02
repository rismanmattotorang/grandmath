#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use gm_ai::library::Library as _;
use gm_ai::storyboard::{Author as _, Parameter, Question, StoryStep, Storyboard};
use gm_author::{Call, Provenance, Trace};
use gm_desk::{Indexed, Templates};
use tempfile::TempDir;

const BASIC: &str = "namespace Shop

/-- Twice a number. -/
def double (n : Nat) : Nat := n + n

/-- Doubling is multiplying by two. -/
theorem double_eq (n : Nat) (h : 0 < n) : double n = 2 * n := by
  unfold double; omega

end Shop
";
const LAST: &str =
    "import Shop.Basic\n\ntheorem last : Shop.double 1 = 2 := Shop.double_eq 1 (by decide)\n";

fn shop(folder: &str) -> (TempDir, Arc<Indexed>) {
    let root = TempDir::new().unwrap();
    std::fs::create_dir(root.path().join("Shop")).unwrap();
    std::fs::write(root.path().join("Shop/Basic.lean"), BASIC).unwrap();
    std::fs::write(root.path().join("Shop/Last.lean"), LAST).unwrap();
    std::fs::write(root.path().join("secret"), "x").unwrap();
    let from = Provenance {
        repo: Some("https://example.org/shop".into()),
        folder: folder.into(),
        ..Provenance::default()
    };
    let indexed = Indexed::read(root.path(), from).unwrap();
    (root, Arc::new(indexed))
}

fn step(show: &str) -> StoryStep {
    StoryStep {
        show: show.into(),
        title: "A title".into(),
        narration: "Some words.".into(),
        anchor: None,
        question: None,
    }
}

fn story(template: &str, declaration: Option<&str>, steps: Vec<StoryStep>) -> Storyboard {
    Storyboard {
        template: template.into(),
        title: "My title".into(),
        declaration: declaration.map(str::to_owned),
        parameters: Vec::new(),
        steps,
    }
}

#[test]
fn the_index_answers_like_a_library() {
    let (_root, shop) = shop("lean");
    assert_eq!(shop.search("double eq", 5)[0].name, "Shop.double_eq");
    // By words of the documentation, which are in no name.
    assert_eq!(shop.search("multiplying two", 5)[0].name, "Shop.double_eq");
    let found = shop.declaration("Shop.double_eq").unwrap();
    assert_eq!(
        (found.path.as_str(), found.line),
        ("lean/Shop/Basic.lean", 7)
    );
    assert_eq!(found.status, gm_scene::Status::Claimed);
    let dependencies = shop.dependencies("Shop.double_eq").unwrap();
    assert_eq!(dependencies.uses, ["Shop.double"]);
    assert_eq!(dependencies.used_by, ["last"]);
    assert_eq!(
        shop.source("lean/Shop/Basic.lean", 1, 1).as_deref(),
        Some("namespace Shop")
    );
    for outside in ["secret", "lean/../secret", "/etc/passwd"] {
        assert_eq!(shop.source(outside, 1, 1), None);
    }
}

#[test]
fn a_storyboard_gives_the_same_scene_twice_with_its_own_words() {
    let (_root, shop) = shop("");
    let templates = Templates::new(Some(shop), None);
    let mut second = step("conclusion");
    second.anchor = Some("Shop.double".into());
    let plan = story(
        "T-statement",
        Some("Shop.double_eq"),
        vec![step("statement"), second],
    );
    let scene = templates.build(&plan).unwrap();
    assert_eq!(scene, templates.build(&plan).unwrap());
    assert_eq!(scene.title, "My title");
    assert_eq!(scene.steps.len(), 2);
    let anchor = scene.steps[1].anchor.as_ref().unwrap();
    assert_eq!(
        (anchor.path.as_str(), anchor.line),
        ("Shop/Basic.lean", Some(4))
    );
    assert!(templates.check_layout(&scene).is_empty());
    let proof = story("T-proof", Some("last"), vec![step("statement")]);
    assert!(templates.build(&proof).is_ok());
}

#[test]
fn what_a_storyboard_gets_wrong_is_said_in_words() {
    let (_root, shop) = shop("");
    let templates = Templates::new(Some(shop), None);
    let wrong = |story: &Storyboard| templates.build(story).unwrap_err().join("\n");
    let unknown = story("T-statement", Some("Shop.double_eq"), vec![step("call:0")]);
    assert!(
        wrong(&unknown).contains("conclusion"),
        "the parts are named"
    );
    let mut late = step("conclusion");
    late.question = Some(Question {
        ask: "What?".into(),
        answer_from: "statement".into(),
    });
    let late = story("T-statement", Some("Shop.double_eq"), vec![late]);
    assert!(wrong(&late).contains("before the question"));
    let missing = story("T-statement", Some("Nat.double"), vec![step("statement")]);
    assert!(wrong(&missing).contains("Shop.double"));
    let recursion = story("T-recursion", Some("Shop.double"), vec![step("values")]);
    assert!(
        wrong(&recursion).contains("no template"),
        "nobody agreed to run code"
    );
}

#[test]
fn lessons_take_numbers_and_new_words() {
    let templates = Templates::default();
    let lesson = templates
        .templates()
        .into_iter()
        .find(|known| known.name == "clock-arithmetic")
        .unwrap();
    assert!(lesson.parts.starts_with("step:1: "));
    let (name, about) = lesson
        .parameters
        .as_object()
        .unwrap()
        .iter()
        .next()
        .unwrap();
    let parameter = |value: i64| Parameter {
        name: name.clone(),
        value: value.to_string(),
    };
    let largest = about["maximum"].as_i64().unwrap();
    let mut plan = story("clock-arithmetic", None, vec![step("step:2")]);
    plan.parameters = vec![parameter(largest)];
    let scene = templates.build(&plan).unwrap();
    assert_eq!(scene.steps.len(), 2, "the first step stays");
    assert_eq!(scene.steps[1].title, "A title");
    plan.parameters = vec![parameter(largest + 1)];
    assert!(templates.build(&plan).is_err());

    // A small model names a part with its title, and asks what no part answers.
    let mut slips = step("step:2: Multiply by 5");
    slips.question = Some(Question {
        ask: "What?".into(),
        answer_from: "clock-arithmetic".into(),
    });
    let scene = templates.build(&story("clock-arithmetic", None, vec![slips]));
    assert!(scene.unwrap().steps[1].ask.is_none());
    // Without steps the lesson speaks in its own words.
    let own = templates.build(&story("clock-arithmetic", None, Vec::new()));
    let lesson = gm_explore::find("clock-arithmetic").unwrap();
    let lesson = lesson.scene(&BTreeMap::new(), &gm_compute::Dispatcher::processor());
    assert_eq!(own.unwrap().steps, lesson.unwrap().steps);
    let shows = ["step:1", "step:2", "step:3", "step:3", "step:9"];
    let long = story("clock-arithmetic", None, shows.map(step).to_vec());
    assert_eq!(templates.build(&long).unwrap().steps.len(), 3);
}

#[test]
fn a_recursion_runs_with_values_and_never_with_code() {
    let (_root, shop) = shop("");
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let heard = asked.clone();
    let templates = Templates::new(
        Some(shop),
        Some(Box::new(move |module, name, arguments| {
            heard
                .lock()
                .unwrap()
                .push(format!("{module} {name} {}", arguments.join(" ")));
            Ok(Trace {
                calls: vec![Call {
                    parent: None,
                    arguments: arguments.to_vec(),
                    value: "42".into(),
                }],
            })
        })),
    );
    let mut plan = story("T-recursion", Some("Shop.double"), vec![step("values")]);
    for value in ["[\"IO.rmrf\"]", "[{}]", "#eval 1", "[1.5]"] {
        plan.parameters = vec![Parameter {
            name: "arguments".into(),
            value: value.into(),
        }];
        assert!(templates.build(&plan).is_err(), "{value}");
    }
    assert!(asked.lock().unwrap().is_empty());
    plan.parameters[0].value = "[21, [1, -2], true]".into();
    assert!(templates.build(&plan).is_ok());
    assert_eq!(
        *asked.lock().unwrap(),
        ["Shop.Basic Shop.double 21 [1, (-2)] true"]
    );
}

#[test]
fn the_fallback_always_gives_a_valid_scene() {
    let templates = Templates::default();
    for title in ["", "Why?", &"long words ".repeat(60)] {
        let scene = templates.fallback(None, title);
        scene.check().unwrap();
        assert!(templates.check_layout(&scene).is_empty(), "{title}");
    }
    let (_root, shop) = shop("");
    let templates = Templates::new(Some(shop), None);
    let scene = templates.fallback(Some("last"), "");
    assert_eq!(scene.source.declaration.as_deref(), Some("last"));
}

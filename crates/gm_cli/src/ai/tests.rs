#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Mutex;

use gm_ai::{HttpCall, HttpReply, KeyError, LocalFuture, ProviderId, Secret, TransportError};
use gm_verify::text::{Signature, holes};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;

#[derive(Clone, Default)]
struct Keys(Rc<RefCell<BTreeMap<ProviderId, Secret>>>);

impl KeyStore for Keys {
    fn get(&self, provider: ProviderId) -> Result<Option<Secret>, KeyError> {
        Ok(self.0.borrow().get(&provider).cloned())
    }
    fn set(&self, provider: ProviderId, key: &Secret) -> Result<(), KeyError> {
        self.0.borrow_mut().insert(provider, key.clone());
        Ok(())
    }
    fn remove(&self, provider: ProviderId) -> Result<(), KeyError> {
        self.0.borrow_mut().remove(&provider);
        Ok(())
    }
}

/// A model that gives the same answer to every question.
struct Always(Value, Mutex<u32>);

impl Transport for Always {
    fn send<'a>(&'a self, _: &'a HttpCall) -> LocalFuture<'a, Result<HttpReply, TransportError>> {
        *self.1.lock().unwrap() += 1;
        let body = json!({
            "content": [{ "type": "text", "text": self.0.to_string() }],
            "stop_reason": "end_turn",
            "usage": { "input_tokens": 1_000, "output_tokens": 500 },
        });
        Box::pin(async move {
            Ok(HttpReply {
                status: 200,
                retry_after: None,
                body: body.to_string(),
            })
        })
    }
}

struct Here {
    world: World,
    folder: TempDir,
    model: Arc<Always>,
}

fn here(answer: Value) -> Here {
    let folder = TempDir::new().unwrap();
    let model = Arc::new(Always(answer, Mutex::new(0)));
    let transport = model.clone();
    Here {
        world: World {
            settings: Some(folder.path().join("config/ai.json")),
            records: Some(folder.path().join("records")),
            memory: Some(folder.path().join("proofs.jsonl")),
            keys: Box::new(Keys::default()),
            transport: Box::new(move |_| Ok(transport.clone())),
        },
        folder,
        model,
    }
}

impl Here {
    fn say(&self, arguments: &[&str], input: &str) -> Result<String, String> {
        let mut output = Vec::new();
        run_with(arguments, &self.world, &mut input.as_bytes(), &mut output)
            .map(|()| String::from_utf8(output).unwrap())
            .map_err(|problem| problem.to_string())
    }

    fn set_up(&self) {
        self.say(&["ai", "use", "claude"], "").unwrap();
        self.say(&["ai", "accept", "claude", "--yes"], "").unwrap();
        self.say(&["ai", "key", "set", "claude"], "sk-very-secret\n")
            .unwrap();
    }

    fn file(&self, name: &str, text: &str) -> String {
        let path = self.folder.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path.to_str().unwrap().to_owned()
    }
}

const EXPLAINED: &str = "ai explain double --in";

fn explained(here: &Here) -> Result<String, String> {
    here.file("shop/Shop.lean", "def double (n : Nat) : Nat := n + n\n");
    let folder = here.folder.path().join("shop");
    let mut arguments: Vec<&str> = EXPLAINED.split(' ').collect();
    arguments.push(folder.to_str().unwrap());
    here.say(&arguments, "")
}

fn explanation() -> Value {
    json!({ "unable": null, "sentences": [
        { "text": "It adds a number to itself.\u{1b}[2J", "general": false, "links": ["double"] },
        { "text": "Someone proved it.", "general": false, "links": ["made.up"] },
    ] })
}

#[test]
fn nothing_is_sent_before_the_learner_agreed_and_set_a_key() {
    let here = here(explanation());
    here.say(&["ai", "use", "claude"], "").unwrap();
    let why = explained(&here).unwrap_err();
    assert!(why.contains("ai accept claude"), "{why}");
    let notice = here.say(&["ai", "accept", "claude"], "").unwrap();
    assert!(notice.contains("30 days") && notice.contains("--yes"));
    assert!(explained(&here).is_err(), "reading is not agreeing");

    here.say(&["ai", "accept", "claude", "--yes"], "").unwrap();
    let why = explained(&here).unwrap_err();
    assert!(why.contains("ai key set claude"), "{why}");
    assert_eq!(*here.model.1.lock().unwrap(), 0);

    here.say(&["ai", "key", "set", "claude"], "sk-very-secret\n")
        .unwrap();
    let text = explained(&here).unwrap();
    assert!(text.contains("[double, Shop.lean:1]"), "{text}");
    assert!(text.contains("made.up was not found"), "{text}");
    assert!(!text.contains('\u{1b}'), "the terminal was steered");
    let folder = here.folder.path().join("shop");
    let arguments = [
        "ai",
        "explain",
        "My.double",
        "--in",
        folder.to_str().unwrap(),
    ];
    let why = here.say(&arguments, "").unwrap_err();
    assert!(why.contains("Similar names: double"), "{why}");
}

/// A14: the file of a conversation takes the next question along, and is made when it is new.
#[test]
fn a_conversation_goes_on_in_its_file() {
    let here = here(json!({ "unable": null, "example": null, "sentences": [
        { "text": "It adds a number to itself.", "general": false, "links": ["double"] } ] }));
    here.set_up();
    here.file("shop/Shop.lean", "def double (n : Nat) : Nat := n + n\n");
    let folder = here.folder.path().join("shop");
    let talk = here.folder.path().join("talk.json");
    let (folder, talk) = (folder.to_str().unwrap(), talk.to_str().unwrap());
    for question in ["what is double", "and why"] {
        let arguments = ["ai", "ask", question, "--in", folder, "--talk", talk];
        let text = here.say(&arguments, "").unwrap();
        assert!(text.contains("[double, Shop.lean:1]"), "{text}");
    }
    let kept: Vec<gm_ai::cases::Turn> =
        serde_json::from_slice(&std::fs::read(talk).unwrap()).unwrap();
    let questions: Vec<&str> = kept.iter().map(|turn| turn.question.as_str()).collect();
    assert_eq!(questions, ["what is double", "and why"]);
    assert_eq!(kept[0].answer, "It adds a number to itself.");
    let other = here.file("notes.txt", "mine");
    let arguments = ["ai", "ask", "why", "--in", folder, "--talk", &other];
    assert!(here.say(&arguments, "").is_err());
    assert_eq!(std::fs::read_to_string(&other).unwrap(), "mine");
}

/// Who never opened the settings has Local AI (`GM-LOC-1`).
#[test]
fn local_ai_is_there_from_the_start() {
    let here = here(Value::Null);
    let status = here.say(&["ai", "status"], "").unwrap();
    assert!(status.contains("* Local AI"), "{status}");
    assert!(status.contains("sends nothing") && status.contains("tactics are tried"));
    here.say(&["ai", "tactics", "off"], "").unwrap();
    let status = here.say(&["ai", "status"], "").unwrap();
    assert!(status.contains("A model is asked at once"), "{status}");
    assert!(here.say(&["ai", "tactics", "maybe"], "").is_err());
}

#[test]
fn what_is_remembered_can_be_read_and_forgotten() {
    let here = here(Value::Null);
    let path = here.world.memory.clone().unwrap();
    Memory::at(&path).remember("⊢ 1 = 1", "rfl").unwrap();
    assert!(
        here.say(&["ai", "memory"], "")
            .unwrap()
            .contains("⊢ 1 = 1\nrfl")
    );
    here.say(&["ai", "memory", "forget"], "").unwrap();
    assert!(!path.exists());
}

#[test]
fn a_key_is_in_the_keychain_and_nowhere_else() {
    let here = here(explanation());
    here.set_up();
    explained(&here).unwrap();
    let status = here.say(&["ai", "status"], "").unwrap();
    assert!(status.contains("key stored") && !status.contains("sk-very"));
    let mut folders = vec![here.folder.path().to_path_buf()];
    let mut files = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files += 1;
                let text = std::fs::read_to_string(&path).unwrap();
                assert!(!text.contains("sk-very-secret"), "{}", path.display());
            }
        }
    }
    assert!(files >= 3, "settings, record and library");
    here.say(&["ai", "key", "remove", "claude"], "").unwrap();
    assert!(explained(&here).is_err());
}

#[test]
fn mistakes_in_a_command_are_named() {
    let here = here(Value::Null);
    for (arguments, word) in [
        (vec!["ai", "use", "gemini"], "gemini"),
        (vec!["ai", "explain", "x", "--levle", "new"], "levle"),
        (vec!["ai", "explain", "x", "y"], "\"y\""),
        (
            vec!["ai", "finish", "x.lean", "--sorry", "0"],
            "counts from 1",
        ),
        (vec!["ai", "sing"], "sing"),
        (vec!["ai", "find", "x", "--file"], "needs a value"),
    ] {
        let why = here.say(&arguments, "").unwrap_err();
        assert!(why.lines().next().unwrap().contains(word), "{why}");
    }
}

#[test]
fn a_file_is_never_replaced() {
    let here = here(Value::Null);
    let file = here.file("mine.lean", "mine");
    assert!(ask::create(&file, "new").is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "mine");
}

fn proofs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../proofs")
}

fn evals() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../evals")
}

/// The real Lean, or nothing when it is missing here. In CI that is a failure.
fn real_lean() -> Option<(Project, Lean)> {
    let found = Project::open(&proofs())
        .map_err(|error| error.to_string())
        .and_then(|project| Ok((project.clone(), lean(project)?)));
    match found {
        Ok(found) => Some(found),
        Err(why) => {
            assert!(
                std::env::var_os("GRANDMATH_REQUIRE_LEAN").is_none(),
                "{why}"
            );
            eprintln!("not checked: {why}");
            None
        }
    }
}

fn ok<T>(result: Result<T, Problem>) -> T {
    result.map_err(|problem| problem.to_string()).unwrap()
}

/// Puts items into one file, each in a namespace of its own, and lets the gate judge it.
fn check_proofs(lean: &Lean, items: impl Iterator<Item = (String, String, String)>) {
    let (mut open, mut proved) = (String::new(), String::new());
    for (index, (prelude, theorem, proof)) in items.enumerate() {
        let hole = holes(&theorem).pop().unwrap();
        for (file, theorem) in [
            (&mut open, theorem.clone()),
            (&mut proved, hole.fill(&theorem, &proof)),
        ] {
            file.push_str(&format!(
                "namespace E{index}\n{prelude}\n{theorem}\nend E{index}\n"
            ));
        }
    }
    let verdict = block_on(lean.gate(&open, &proved)).unwrap().unwrap();
    assert!(verdict.accepted, "{:?}", verdict.problems);
    assert_eq!(verdict.finished.len(), 20);
}

#[test]
fn the_task_set_is_right() {
    let goals: Vec<eval::Goal> = ok(eval::read(&evals(), "goals"));
    let guesses: Vec<eval::Conjecture> = ok(eval::read(&evals(), "guesses"));
    let claims: Vec<eval::Claim> = ok(eval::read(&evals(), "statements"));
    let questions: Vec<eval::Question> = ok(eval::read(&evals(), "search"));
    let open: Vec<eval::Open> = ok(eval::read(&evals(), "questions"));
    let dialogues: Vec<eval::Dialogue> = ok(eval::read(&evals(), "tutor"));
    let storyboards: Vec<eval::Wish> = ok(eval::read(&evals(), "storyboards"));
    for count in [
        goals.len(),
        guesses.len(),
        claims.len(),
        questions.len(),
        dialogues.len(),
        storyboards.len(),
    ] {
        assert_eq!(count, 20);
    }
    let held_out: Vec<eval::Conjecture> = ok(eval::read(&evals().join("held-out"), "guesses"));
    for guesses in [&guesses, &held_out] {
        assert_eq!(guesses.len(), 20);
        assert_eq!(guesses.iter().filter(|guess| guess.holds).count(), 10);
    }
    assert_eq!(
        claims.iter().filter(|claim| claim.trap.is_some()).count(),
        10
    );
    for dialogue in &dialogues {
        assert!(
            goals.iter().any(|goal| goal.id == dialogue.exercise),
            "{}",
            dialogue.id
        );
        assert!(dialogue.after < 4);
    }

    let Some((project, lean)) = real_lean() else {
        return;
    };
    check_proofs(
        &lean,
        goals.into_iter().map(|goal| {
            let theorem = Signature::parse(&goal.statement).unwrap().theorem("goal");
            (goal.prelude, theorem, goal.proof)
        }),
    );
    for guesses in [guesses, held_out] {
        check_proofs(
            &lean,
            guesses.into_iter().map(|guess| {
                let mut statement = Signature::parse(&guess.statement).unwrap();
                if !guess.holds {
                    statement = Signature {
                        binders: String::new(),
                        claim: format!("¬ ({})", statement.closed()),
                    };
                }
                (guess.prelude, statement.theorem("goal"), guess.proof)
            }),
        );
    }
    for claim in &claims {
        let same = |one: &str, other: &str| {
            block_on(eval::same(&lean, &claim.prelude, one, other))
                .unwrap()
                .unwrap()
        };
        assert!(same(&claim.right, &claim.right), "{}", claim.id);
        if let Some(trap) = &claim.trap {
            assert!(same(trap, trap), "{}", claim.id);
            assert!(!same(&claim.right, trap), "{}", claim.id);
        }
    }
    let library = ok(eval::searched(&project));
    let missing: Vec<&String> = questions
        .iter()
        .flat_map(|question| &question.answers)
        .chain(open.iter().flat_map(|question| &question.answers))
        .filter(|answer| gm_ai::library::Library::declaration(&library, answer).is_none())
        .collect();
    assert!(missing.is_empty(), "not in the library: {missing:?}");
}

/// A model that always gives up must end in a full list of bad outcomes, not in an error.
#[test]
fn a_run_writes_down_every_outcome_and_keeps_to_its_budget() {
    if real_lean().is_none() {
        return;
    }
    let here = here(json!({ "unable": "I do not know.", "lemmas": [] }));
    here.set_up();
    let (evals, proofs) = (evals(), proofs());
    let log = here.folder.path().join("log.jsonl");
    let mut arguments = vec![
        "ai",
        "eval",
        evals.to_str().unwrap(),
        "--in",
        proofs.to_str().unwrap(),
        "--only",
        "search",
        "--write",
        log.to_str().unwrap(),
    ];
    assert!(here.say(&arguments, "").unwrap().contains("--yes"));
    assert_eq!(*here.model.1.lock().unwrap(), 0, "it asked before the yes");
    arguments.push("--yes");
    let text = here.say(&arguments, "").unwrap();
    assert!(text.contains("search: 0 good, 20 not good"), "{text}");
    let written = std::fs::read_to_string(&log).unwrap();
    assert_eq!(written.lines().count(), 21);
    let first: Value = serde_json::from_str(written.lines().next().unwrap()).unwrap();
    assert_eq!(first["model"], "claude-opus-5-6");
    assert!(here.say(&arguments, "").is_err(), "the log was replaced");

    let other = here.folder.path().join("none.jsonl");
    arguments[8] = other.to_str().unwrap();
    arguments.extend(["--budget", "0"]);
    let text = here.say(&arguments, "").unwrap();
    assert!(text.contains("budget is used"), "{text}");
    assert_eq!(*here.model.1.lock().unwrap(), 20);
}

fn plan(steps: &[&str]) -> Value {
    let steps: Vec<Value> = steps
        .iter()
        .map(|show| json!({ "show": show, "title": "Look", "narration": "See.", "anchor": null, "question": null }))
        .collect();
    json!({ "unable": null, "storyboard": {
        "template": "T-statement", "title": "Twice", "declaration": "double", "parameters": [], "steps": steps,
    } })
}

#[test]
fn a_wish_becomes_a_scene_file() {
    let here = here(plan(&["statement", "conclusion"]));
    here.set_up();
    here.file("shop/Shop.lean", "def double (n : Nat) : Nat := n + n\n");
    let folder = here.folder.path().join("shop");
    let (scene, story) = (folder.join("new.json"), folder.join("story.json"));
    let arguments = [
        "ai",
        "draw",
        "show it",
        "double",
        "--in",
        folder.to_str().unwrap(),
        "--write",
        scene.to_str().unwrap(),
        "--story",
        story.to_str().unwrap(),
    ];
    let text = here.say(&arguments, "").unwrap();
    assert!(
        text.starts_with("Twice") && text.contains("2. Look"),
        "{text}"
    );
    let scene = gm_scene::Scene::from_json(&std::fs::read(scene).unwrap()).unwrap();
    assert_eq!(scene.source.origin, gm_scene::Origin::Ai);
    assert!(story.exists());
}

/// Gate G3: whatever the model makes of it, each wish of the task set ends in a valid scene.
#[test]
fn every_wish_of_the_task_set_ends_in_a_valid_scene() {
    let here = here(plan(&["call:99"]));
    here.set_up();
    here.file(
        "shop/Shop.lean",
        "theorem Nat.gcd (n : Nat) : n = n := rfl\n",
    );
    let folder = here.folder.path().join("shop");
    let wishes: Vec<eval::Wish> = ok(eval::read(&evals(), "storyboards"));
    for wish in wishes {
        let (desk, _) = ok(desk(&folder, None));
        let drawing = ok(ask::ask(
            &here.world,
            &ok(here.world.load()),
            "draw",
            async |task| {
                gm_ai::cases::draw(task, &desk, wish.declaration.as_deref(), &wish.wish, None).await
            },
        ));
        assert!(drawing.storyboard.is_none(), "{}", wish.id);
        drawing.scene.check().unwrap();
    }
}

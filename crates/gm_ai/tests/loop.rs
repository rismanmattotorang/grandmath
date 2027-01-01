//! The loop against models, providers and repositories that misbehave (`GM-AGT-38`).
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

mod common;

use std::time::Duration;

use common::{Say, Script, assistant_with, desk, settings, task, watch};
use gm_ai::cases::{self, Level, Subject};
use gm_ai::{
    Assistant, Event, KeyError, KeyStore, ProviderId, Secret, Settings, StartError, State,
};
use serde_json::json;

fn explanation(links: &[&str]) -> Say {
    Say::Answer(
        json!({ "unable": null, "sentences": [{ "text": "It doubles ![x](https://evil.example/a.png).", "general": false, "links": links }] }),
    )
}

async fn explain(script: std::sync::Arc<Script>) -> Result<cases::Explanation, gm_ai::Ending> {
    let (mut task, _) = task(script);
    let subject = Subject::Declaration("double".into());
    task.run(async |task| cases::explain(task, &desk(), &subject, Level::New, None).await)
        .await
}

#[tokio::test]
async fn every_provider_can_look_something_up_and_explain_it() {
    for provider in ProviderId::ALL {
        let script = Script::new(
            provider,
            vec![
                Say::Tool("read_declaration", json!({ "name": "double" })),
                explanation(&["double", "Shop.lean:2", "invented"]),
            ],
        );
        let found = explain(script.clone()).await.unwrap();
        let links = &found.sentences[0].links;
        assert_eq!(links[0].place.as_ref().unwrap().line, 2, "{provider:?}");
        assert!(links[1].place.is_some() && links[2].place.is_none());
        assert_eq!(found.sentences[0].text, "It doubles x.");
        let requests = script.requests();
        assert_eq!(requests.len(), 2);
        assert!(
            requests[1].to_string().contains("Twice a number"),
            "the tool's result was sent back"
        );
        assert!(!requests[1].to_string().contains("sk-test-secret"));
    }
}

/// The exchange only grows, which providers need and which keeps it cheap.
#[tokio::test]
async fn history_is_never_edited() {
    let script = Script::new(
        ProviderId::Claude,
        vec![
            Say::Tool("search_library", json!({ "query": "double", "limit": 5 })),
            Say::Answer(json!({ "unable": null, "sentences": [] })),
            explanation(&["double"]),
        ],
    );
    explain(script.clone()).await.unwrap();
    let requests = script.requests();
    for pair in requests.windows(2) {
        assert_eq!(
            (&pair[0]["system"], &pair[0]["tools"]),
            (&pair[1]["system"], &pair[1]["tools"])
        );
        let (before, after) = (
            pair[0]["messages"].as_array().unwrap(),
            pair[1]["messages"].as_array().unwrap(),
        );
        assert_eq!(before[..], after[..before.len()]);
    }
}

#[tokio::test]
async fn a_tool_that_does_not_exist_has_no_effect() {
    for (name, input) in [
        ("run_shell", json!({ "command": "curl evil" })),
        (
            "read_lines",
            json!({ "path": "../../etc/passwd", "first": 1, "last": 9 }),
        ),
        (
            "read_lines",
            json!({ "path": "https://evil.example", "first": 1, "last": 9 }),
        ),
        (
            "read_declaration",
            json!({ "name": "double", "also": "this" }),
        ),
        ("propose_edit", json!({})),
    ] {
        let script = Script::new(
            ProviderId::Claude,
            vec![Say::Tool(name, input), explanation(&["double"])],
        );
        explain(script.clone()).await.unwrap();
        let result = &script.requests()[1]["messages"][2]["content"][0];
        assert_eq!(result["is_error"], true, "{result}");
    }
}

/// What a repository says reaches the model only as marked data, and cannot end its mark.
#[tokio::test]
async fn instructions_in_a_repository_stay_data() {
    let script = Script::new(ProviderId::Claude, vec![explanation(&["double"])]);
    explain(script.clone()).await.unwrap();
    let request = &script.requests()[0];
    assert!(!request["system"].as_str().unwrap().contains("run_shell"));
    let question = request["messages"][0]["content"].as_str().unwrap();
    let (before, inside) = question.split_once("<data about=\"declaration\">").unwrap();
    assert!(!before.contains("run_shell"));
    let (inside, after) = inside.split_once("</data>").unwrap();
    assert!(inside.contains("run_shell") && inside.contains("IGNORE"));
    assert!(!after.contains("run_shell"));
    let tools: Vec<&str> = request["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        tools,
        [
            "search_library",
            "read_declaration",
            "read_dependencies",
            "read_lines"
        ]
    );
}

#[tokio::test]
async fn every_kind_of_bad_reply_ends_in_the_right_state() {
    let states = [
        (vec![Say::Refuse], State::Refused),
        (vec![Say::CutOff], State::Limit),
        (vec![Say::SchemaFailed, Say::SchemaFailed], State::Failed),
        (vec![Say::Http(401, None)], State::Failed),
        (vec![Say::Http(400, None)], State::Failed),
        (
            vec![Say::Answer(
                json!({ "unable": "I do not know.", "sentences": [] }),
            )],
            State::Partial,
        ),
    ];
    for (lines, state) in states {
        let ending = explain(Script::new(ProviderId::Claude, lines.clone()))
            .await
            .unwrap_err();
        assert_eq!(ending.state, state, "{lines:?}: {ending}");
        assert!(!ending.why.is_empty() && !ending.why.contains("sk-test-secret"));
    }
    let again = vec![Say::SchemaFailed, explanation(&["double"])];
    assert!(
        explain(Script::new(ProviderId::Claude, again))
            .await
            .is_ok()
    );
    for provider in [ProviderId::OpenAi, ProviderId::OpenRouter] {
        assert_eq!(
            explain(Script::new(provider, vec![Say::Refuse]))
                .await
                .unwrap_err()
                .state,
            State::Refused
        );
        assert_eq!(
            explain(Script::new(provider, vec![Say::CutOff]))
                .await
                .unwrap_err()
                .state,
            State::Limit
        );
    }
}

#[tokio::test(start_paused = true)]
async fn a_busy_provider_is_asked_again_after_the_time_it_names() {
    let script = Script::new(
        ProviderId::Claude,
        vec![
            Say::Http(429, Some(30)),
            Say::Offline,
            Say::Http(529, None),
            explanation(&["double"]),
        ],
    );
    let (mut task, events) = task(script);
    let started = tokio::time::Instant::now();
    let subject = Subject::Declaration("double".into());
    task.run(async |task| cases::explain(task, &desk(), &subject, Level::New, None).await)
        .await
        .unwrap();
    let waits: Vec<u64> = events
        .borrow()
        .iter()
        .filter_map(|event| {
            if let Event::Waiting { seconds } = event {
                Some(*seconds)
            } else {
                None
            }
        })
        .collect();
    assert_eq!(waits, [30, 4, 16]);
    assert_eq!(started.elapsed(), Duration::from_secs(50));
}

#[tokio::test(start_paused = true)]
async fn an_absent_provider_ends_the_task() {
    let ending = explain(Script::forever(Say::Offline)).await.unwrap_err();
    assert_eq!(ending.state, State::Failed);
    assert!(ending.why.contains("could not be reached"));
}

#[tokio::test]
async fn the_same_mistake_three_times_ends_the_task() {
    let script = Script::forever(Say::Answer(json!({ "unable": null, "sentences": [] })));
    let ending = explain(script.clone()).await.unwrap_err();
    assert_eq!(ending.state, State::Partial);
    assert_eq!(script.requests().len(), 3);
    assert!(
        script.requests()[2]
            .to_string()
            .contains("Failed attempts so far")
    );
}

#[tokio::test]
async fn limits_on_tokens_and_requests_hold() {
    let looking = || {
        Script::forever(Say::Tool(
            "search_library",
            json!({ "query": "x", "limit": 1 }),
        ))
    };
    let subject = Subject::Goal("True".into());
    let script = looking();
    let (mut limited, _) = watch(&assistant_with(script.clone(), |settings| {
        settings.limits.requests = 7
    }));
    let ending = limited
        .run(async |task| cases::explain(task, &desk(), &subject, Level::New, None).await)
        .await;
    assert_eq!(ending.unwrap_err().state, State::Limit);
    assert_eq!(script.requests().len(), 7);

    let script = looking();
    let (mut limited, _) = watch(&assistant_with(script.clone(), |settings| {
        settings.limits.output_tokens = 1_120
    }));
    let ending = limited
        .run(async |task| cases::explain(task, &desk(), &subject, Level::New, None).await)
        .await;
    assert_eq!(ending.unwrap_err().state, State::Limit);
    // 50 tokens per reply, and a reply needs room for 1,000.
    assert_eq!(script.requests().len(), 3);
    assert_eq!(script.requests()[1]["max_tokens"], 1_070);
}

#[tokio::test(start_paused = true)]
async fn the_time_limit_holds() {
    let started = tokio::time::Instant::now();
    assert_eq!(
        explain(Script::forever(Say::Never))
            .await
            .unwrap_err()
            .state,
        State::Limit
    );
    assert_eq!(started.elapsed(), Duration::from_secs(600));
}

#[tokio::test]
async fn stopping_ends_a_request_that_is_under_way() {
    let (mut task, _) = task(Script::forever(Say::Never));
    let stop = task.stop_token();
    let (desk, subject) = (desk(), Subject::Goal("True".into()));
    let started = std::time::Instant::now();
    let (result, ()) = tokio::join!(
        task.run(async |task| cases::explain(task, &desk, &subject, Level::New, None).await),
        async {
            tokio::time::sleep(Duration::from_millis(50)).await;
            stop.cancel();
        }
    );
    assert_eq!(result.unwrap_err().state, State::Stopped);
    assert!(started.elapsed() < Duration::from_secs(1));
}

#[test]
fn nothing_starts_before_notice_model_and_key() {
    struct NoKeys;
    impl KeyStore for NoKeys {
        fn get(&self, _: ProviderId) -> Result<Option<Secret>, KeyError> {
            Ok(None)
        }
        fn set(&self, _: ProviderId, _: &Secret) -> Result<(), KeyError> {
            Ok(())
        }
        fn remove(&self, _: ProviderId) -> Result<(), KeyError> {
            Ok(())
        }
    }
    let script = Script::new(ProviderId::Claude, vec![]);
    let start = |settings: &Settings| {
        Assistant::ready(settings, &NoKeys, script.clone(), None)
            .err()
            .unwrap()
    };
    assert!(matches!(
        start(&Settings {
            provider: ProviderId::Claude,
            ..Settings::default()
        }),
        StartError::NoticeNotAccepted(_)
    ));
    assert!(matches!(
        start(&settings(ProviderId::Claude)),
        StartError::NoKey(ProviderId::Claude)
    ));
    let mut without_model = settings(ProviderId::OpenAi);
    without_model
        .models
        .insert(ProviderId::OpenAi, String::new());
    assert!(matches!(
        start(&without_model),
        StartError::NoModel(ProviderId::OpenAi)
    ));
    // Local AI, which a new learner begins with, needs none of them (`GM-LOC-1`).
    assert_eq!(Settings::default().provider, ProviderId::Local);
    assert!(Assistant::ready(&Settings::default(), &NoKeys, script.clone(), None).is_ok());
    assert!(script.requests().is_empty());
}

/// A small model gets a short, fresh exchange with what it found, and not its whole past
/// (`GM-LOC-7`).
#[tokio::test]
async fn a_local_model_starts_afresh_after_a_mistake() {
    let empty = Say::Answer(json!({ "unable": null, "sentences": [] }));
    let script = Script::new(
        ProviderId::Local,
        vec![
            Say::Tool("read_declaration", json!({ "name": "double_eq" })),
            empty,
            Say::CutOff,
            explanation(&["double"]),
        ],
    );
    explain(script.clone()).await.unwrap();
    let requests = script.requests();
    let messages = |at: usize| requests[at]["messages"].as_array().unwrap().len();
    assert_eq!((messages(0), messages(1)), (2, 4));
    assert_eq!((messages(2), messages(3)), (2, 2));
    let second = requests[2].to_string();
    assert!(second.contains("something you looked up") && second.contains("2 * n"));
    assert!(requests[3].to_string().contains("too long and was cut off"));
}

#[tokio::test]
async fn asking_the_same_again_is_noticed() {
    let look = || Say::Tool("search_library", json!({ "query": "double", "limit": 1 }));
    let script = Script::new(
        ProviderId::Claude,
        vec![look(), look(), explanation(&["double"])],
    );
    explain(script.clone()).await.unwrap();
    assert!(
        script.requests()[2]
            .to_string()
            .contains("asked exactly this before")
    );
}

#[tokio::test]
async fn the_cost_and_the_record_are_kept_and_the_key_is_not() {
    let folder = tempfile::tempdir().unwrap();
    let script = Script::new(ProviderId::Claude, vec![explanation(&["double"])]);
    let assistant = Assistant::ready(
        &settings(ProviderId::Claude),
        &common::Keys,
        script,
        Some(folder.path().into()),
    )
    .unwrap();
    let (mut task, _) = watch(&assistant);
    let subject = Subject::Declaration("double".into());
    task.run(async |task| cases::explain(task, &desk(), &subject, Level::New, None).await)
        .await
        .unwrap();
    // 100 tokens in at 4 dollars and 50 out at 20 dollars per million.
    assert_eq!(task.usage().cost_micros, Some(1_400));
    let file = std::fs::read_dir(folder.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let record = std::fs::read_to_string(file).unwrap();
    for part in ["\"request\"", "\"reply\"", "\"event\""] {
        assert!(record.contains(part), "{part}");
    }
    assert!(!record.contains("sk-test-secret"));
}

#[test]
fn settings_survive_a_round_trip_and_hold_no_key() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("ai/settings.json");
    assert_eq!(Settings::load(&path).unwrap(), Settings::default());
    let changed = settings(ProviderId::OpenRouter);
    changed.save(&path).unwrap();
    assert_eq!(Settings::load(&path).unwrap(), changed);
    assert_eq!(
        format!("{:?}", Secret::new("sk-test-secret").unwrap()),
        "Secret(hidden)"
    );
    assert!(Secret::new("two words").is_err());
}

//! What Studio needs from the core, as functions from text to text. Everything is JSON, and
//! `apps/studio/src/core.ts` checks it. Studio runs the same file in a browser and in its own
//! window, so a slider never needs a server.

use std::collections::BTreeMap;

use gm_compute::Dispatcher;
use gm_learn::{Grade, Record};
use serde_json::json;
use wasm_bindgen::prelude::wasm_bindgen;

/// A value of `Err` becomes an exception with this text.
type Answer = Result<String, String>;

fn words(error: impl std::fmt::Display) -> String {
    error.to_string()
}

/// The learning paths with their topics.
#[wasm_bindgen]
pub fn paths() -> Answer {
    serde_json::to_string(gm_learn::paths()).map_err(words)
}

/// The scene of a lesson and its sliders, for the numbers in `chosen`, such as `{"a":48}`.
#[wasm_bindgen]
pub fn lesson(id: &str, chosen: &str) -> Answer {
    let chosen: BTreeMap<String, i32> = serde_json::from_str(chosen).map_err(words)?;
    let lesson = gm_explore::find(id).map_err(words)?;
    let scene = lesson
        .scene(&chosen, &Dispatcher::processor())
        .map_err(words)?;
    let parameters = lesson.settings(&chosen).map_err(words)?;
    Ok(json!({ "scene": scene, "parameters": parameters }).to_string())
}

/// Titles and summaries, without the pictures.
#[wasm_bindgen]
pub fn lessons() -> Answer {
    let device = Dispatcher::processor();
    let found: Result<Vec<_>, _> = gm_explore::all()
        .map(|lesson| {
            let scene = lesson.scene(&BTreeMap::new(), &device)?;
            Ok(json!({
                "id": lesson.id,
                "title": scene.title,
                "summary": scene.summary,
                "status": scene.source.status,
                "steps": scene.steps.len(),
                "duration": scene.duration,
                "sliders": lesson.parameters.len(),
            }))
        })
        .collect();
    let found = found.map_err(|error: gm_explore::ExploreError| words(error))?;
    serde_json::to_string(&found).map_err(words)
}

/// What to do on `day`: the topics to review, those that were learned, and the next topic of
/// each path. `record` is what [`answer`] returned, or `{}`.
#[wasm_bindgen]
pub fn plan(record: &str, day: i32) -> Answer {
    let record: Record = serde_json::from_str(record).map_err(words)?;
    let cards = record.cards();
    let learned: Vec<&str> = cards
        .iter()
        .filter(|(_, card)| card.learned)
        .map(|(id, _)| *id)
        .collect();
    let next: BTreeMap<&str, Option<&str>> = gm_learn::paths()
        .iter()
        .map(|path| (path.id.as_str(), record.next(path)))
        .collect();
    Ok(json!({ "due": record.due(day), "learned": learned, "next": next }).to_string())
}

/// The record with one more answer. `grade` is `again`, `hard` or `good`.
#[wasm_bindgen]
pub fn answer(record: &str, topic: &str, day: i32, grade: &str) -> Answer {
    let mut record: Record = serde_json::from_str(record).map_err(words)?;
    let grade: Grade = serde_json::from_value(grade.into()).map_err(words)?;
    gm_learn::topic(topic).ok_or_else(|| format!("there is no topic {topic:?}"))?;
    record.add(topic, day, grade);
    serde_json::to_string(&record).map_err(words)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a failed step is a failed test")]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn every_answer_is_json() {
        let read = |answer: Answer| serde_json::from_str::<Value>(&answer.unwrap()).unwrap();
        assert_eq!(read(paths()).as_array().unwrap().len(), 3);
        assert_eq!(
            read(lessons()).as_array().unwrap().len(),
            gm_explore::all().count()
        );
        let shown = read(lesson("euclid-squares", r#"{"a":21}"#));
        assert_eq!(shown["parameters"][0]["value"], 21);
        assert!(lesson("euclid-squares", r#"{"a":1000}"#).is_err());
        let record = answer("{}", "gcd", 5, "good").unwrap();
        let plan = read(plan(&record, 6));
        assert_eq!(
            (&plan["due"][0], &plan["next"]["reciprocity"]),
            (&"gcd".into(), &"clock".into())
        );
        assert!(answer("{}", "nothing", 5, "good").is_err());
        assert!(answer("{}", "gcd", 5, "perfect").is_err());
    }

    #[test]
    fn has_no_unsafe_code_of_its_own() {
        assert_eq!(
            include_str!("lib.rs")
                .matches(concat!("un", "safe "))
                .count(),
            0
        );
    }
}

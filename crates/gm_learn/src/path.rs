use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// A learning path, as its file says it (`GM-LRN-1`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Path {
    pub id: String,
    pub title: String,
    pub summary: String,
    /// The library that it leads to, by its name in the registry of repositories.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    #[serde(rename = "topic")]
    pub topics: Vec<Topic>,
}

/// One topic with its six parts (`GM-LRN-2`). The picture is the lesson.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Topic {
    pub id: String,
    /// The name of a lesson in `gm_explore`.
    pub lesson: String,
    /// Topics that come before this one.
    pub needs: Vec<String>,
    pub idea: String,
    /// One thing to change.
    pub change: String,
    /// One question to answer before looking.
    pub ask: String,
    pub answer: String,
    /// The statement, in the words of Lean or close to them.
    pub formal: String,
    /// The exercise: a Lean file with one `sorry`.
    pub file: String,
    /// What the `sorry` can be replaced by.
    pub solution: String,
    /// A question, the idea, the lemma and the next step (`GM-AGT-32`).
    pub hints: [String; 4],
}

impl Topic {
    /// The exercise with its solution.
    pub fn solved(&self) -> String {
        self.file
            .replacen(HOLE, self.solution.trim_matches('\n'), 1)
    }
}

const HOLE: &str = "sorry";

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LearnError {
    #[error("{0}")]
    Read(String),
    #[error("two topics are called {0:?}")]
    Twice(String),
    #[error("{topic} needs {missing:?}, which is no topic")]
    Missing { topic: String, missing: String },
    #[error("{topic} shows {lesson:?}, which is no lesson")]
    NoLesson { topic: String, lesson: String },
    #[error("the exercise of {0} must have exactly one sorry")]
    Hole(String),
    #[error("{0} needs itself, directly or through other topics")]
    Circle(String),
}

const SHIPPED: [&str; 3] = [
    include_str!("../../../lessons/reciprocity.toml"),
    include_str!("../../../lessons/colours.toml"),
    include_str!("../../../lessons/riemann.toml"),
];

/// The paths that ship with GrandMath. A test reads them, so none is left out.
pub fn paths() -> &'static [Path] {
    static PATHS: LazyLock<Vec<Path>> =
        LazyLock::new(|| SHIPPED.iter().filter_map(|text| read(text).ok()).collect());
    &PATHS
}

/// A topic of a path that ships with GrandMath.
pub fn topic(id: &str) -> Option<&'static Topic> {
    paths()
        .iter()
        .flat_map(|path| &path.topics)
        .find(|topic| topic.id == id)
}

/// Reads and checks a path file, also one that a learner wrote (`GM-AGT-36`).
pub fn read(text: &str) -> Result<Path, LearnError> {
    let path: Path = toml::from_str(text).map_err(|error| LearnError::Read(error.to_string()))?;
    check(&path)?;
    Ok(path)
}

fn check(path: &Path) -> Result<(), LearnError> {
    let mut needs: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for topic in &path.topics {
        let wanted = topic.needs.iter().map(String::as_str).collect();
        if needs.insert(&topic.id, wanted).is_some() {
            return Err(LearnError::Twice(topic.id.clone()));
        }
        if gm_explore::find(&topic.lesson).is_err() {
            return Err(LearnError::NoLesson {
                topic: topic.id.clone(),
                lesson: topic.lesson.clone(),
            });
        }
        if topic.file.matches(HOLE).count() != 1 {
            return Err(LearnError::Hole(topic.id.clone()));
        }
    }
    for topic in &path.topics {
        if let Some(missing) = topic
            .needs
            .iter()
            .find(|need| !needs.contains_key(need.as_str()))
        {
            return Err(LearnError::Missing {
                topic: topic.id.clone(),
                missing: missing.clone(),
            });
        }
    }
    // Take away topics that need nothing until none is left.
    while !needs.is_empty() {
        let ready: BTreeSet<&str> = needs
            .iter()
            .filter(|(_, needs)| needs.is_empty())
            .map(|(id, _)| *id)
            .collect();
        if ready.is_empty() {
            let first = needs.keys().next().copied().unwrap_or_default();
            return Err(LearnError::Circle(first.to_owned()));
        }
        needs.retain(|id, _| !ready.contains(id));
        for rest in needs.values_mut() {
            rest.retain(|id| !ready.contains(id));
        }
    }
    Ok(())
}

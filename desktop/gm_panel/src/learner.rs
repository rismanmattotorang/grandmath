//! What the learner has answered, in a file of their own computer (`GM-LRN-3`,
//! `GM-AGT-37`). One for the whole app.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use gm_learn::{Grade, Record};
use gpui::{App, AppContext as _, Context, Entity, Global, SharedString};

pub struct Learner {
    record: Record,
    file: PathBuf,
    /// The record could not be read or written. What cannot be read is never replaced.
    problem: Option<SharedString>,
    readable: bool,
}

struct TheLearner(Entity<Learner>);

impl Global for TheLearner {}

/// Where a learner stands, for the lists that show it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub learned: BTreeSet<String>,
    /// The longest overdue first.
    pub due: Vec<String>,
}

impl Learner {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(learner) = cx.try_global::<TheLearner>() {
            return learner.0.clone();
        }
        let learner = cx.new(|_| Self::open(paths::data_dir().join("learning.json")));
        cx.set_global(TheLearner(learner.clone()));
        learner
    }

    fn open(file: PathBuf) -> Self {
        let (record, problem) = match read(&file) {
            Ok(record) => (record, None),
            Err(why) => (
                Record::default(),
                Some(format!(
                    "Your answers could not be read, so new ones are not kept: {why}"
                )),
            ),
        };
        Self {
            record,
            file,
            readable: problem.is_none(),
            problem: problem.map(Into::into),
        }
    }

    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn record(&self) -> &Record {
        &self.record
    }

    pub fn standing(&self) -> Standing {
        let cards = self.record.cards();
        let learned = cards.iter().filter(|(_, card)| card.learned);
        Standing {
            learned: learned.map(|(topic, _)| (*topic).to_owned()).collect(),
            due: self
                .record
                .due(today())
                .into_iter()
                .filter(|topic| gm_learn::topic(topic).is_some())
                .map(str::to_owned)
                .collect(),
        }
    }

    pub fn answer(&mut self, topic: &str, grade: Grade, cx: &mut Context<Self>) {
        self.record.add(topic, today(), grade);
        log::debug!("{topic} was answered: {grade:?}");
        if self.readable {
            self.problem = write(&self.file, &self.record)
                .err()
                .map(|why| format!("Your answer could not be kept: {why}").into());
        }
        cx.notify();
    }
}

/// Days since 1 January 1970 where the learner is.
fn today() -> i32 {
    let day = chrono::Local::now().date_naive();
    day.signed_duration_since(chrono::NaiveDate::default())
        .num_days()
        .try_into()
        .unwrap_or_default()
}

fn read(file: &Path) -> Result<Record, String> {
    match std::fs::read(file) {
        Ok(text) => serde_json::from_slice(&text).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Record::default()),
        Err(error) => Err(error.to_string()),
    }
}

/// A new file replaces the old one in one move, so a crash leaves one of them whole.
fn write(file: &Path, record: &Record) -> Result<(), String> {
    let draft = file.with_extension("new");
    let text = serde_json::to_vec_pretty(record).map_err(|error| error.to_string())?;
    std::fs::write(&draft, text)
        .and_then(|()| std::fs::rename(&draft, file))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_are_kept_and_a_broken_record_is_not_replaced() {
        let folder = std::env::temp_dir().join(format!("grandmath-learner-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("learning.json");
        let mut record = Record::default();
        record.add("graphs", today(), Grade::Good);
        write(&file, &record).unwrap();
        let learner = Learner::open(file.clone());
        assert!(learner.standing().learned.contains("graphs"));
        assert!(learner.standing().due.is_empty());
        std::fs::write(&file, "not a record").unwrap();
        let learner = Learner::open(file);
        assert!(!learner.readable && learner.problem().is_some());
        std::fs::remove_dir_all(folder).unwrap();
    }
}

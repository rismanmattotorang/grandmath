//! What an update changed in a library (A13). The difference is computed from the two
//! revisions when the update is done, and kept, so it is there without a key.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use gm_ai::cases::{Change, ChangeKind, differences};
use gm_ai::library::{Folder, Origin};
use gm_repos::{ChangedFile, Repository, Store};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Changes {
    pub from: String,
    pub to: String,
    pub changes: Vec<Change>,
}

impl Changes {
    fn between(from: &str, to: &str, files: Vec<ChangedFile>) -> Self {
        let (mut before, mut after) = (BTreeMap::new(), BTreeMap::new());
        for (at, file) in files.into_iter().enumerate() {
            before.insert(at.to_string(), file.before);
            after.insert(at.to_string(), file.after);
        }
        let read = |files| Folder::from_files(Origin::default(), files);
        let (before, after) = (read(before), read(after));
        Self {
            from: from.to_owned(),
            to: to.to_owned(),
            changes: differences(before.declarations(), after.declarations()),
        }
    }

    /// Compares and keeps the result in `file`. Without one, an older result would be taken
    /// for that of this update, so it goes first.
    pub fn keep(
        store: &Store,
        repository: &Repository,
        (from, to): (&str, &str),
        file: &Path,
        stop: &AtomicBool,
    ) -> Result<(), String> {
        std::fs::remove_file(file).ok();
        let changed = store.changed_files(repository, (from, to), stop, &|_| {});
        let changed = changed.map_err(|error| error.to_string())?;
        let changes = Self::between(from, to, changed);
        let text = serde_json::to_string(&changes).map_err(|error| error.to_string())?;
        std::fs::write(file, text).map_err(|error| error.to_string())
    }

    pub fn open(file: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    }

    /// What matters first: `goals`, which the repository puts forward, and then what can
    /// break something that the learner knows. What is new comes last.
    pub fn in_order(&self, goals: &BTreeSet<String>) -> Vec<&Change> {
        let mut changes: Vec<&Change> = self.changes.iter().collect();
        changes.sort_by_key(|change| {
            let kind = match change.kind {
                ChangeKind::Changed => 0,
                ChangeKind::Removed => 1,
                ChangeKind::Added => 2,
            };
            (!goals.contains(&change.name), kind)
        });
        changes
    }

    /// For example "2 statements changed, 1 is new, 3 are gone".
    pub fn summary(&self) -> String {
        let of = |kind| {
            let same = self.changes.iter().filter(|change| change.kind == kind);
            same.count()
        };
        let is = |number: usize| if number == 1 { "is" } else { "are" };
        let changed = of(ChangeKind::Changed);
        let (added, removed) = (of(ChangeKind::Added), of(ChangeKind::Removed));
        let statements = if changed == 1 {
            "statement"
        } else {
            "statements"
        };
        format!(
            "{changed} {statements} changed, {added} {} new, {removed} {} gone.",
            is(added),
            is(removed)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_matters_comes_first() {
        let file = |before: &str, after: &str| ChangedFile {
            before: before.into(),
            after: after.into(),
        };
        let files = vec![
            file(
                "theorem a : 1 = 1 := rfl\ntheorem moved : True := trivial\n",
                "theorem a : 2 = 2 := rfl\n",
            ),
            file(
                "theorem gone : True := trivial\ntheorem same : True := by\n  trivial\n",
                "theorem moved : True := trivial\ntheorem same : True := ⟨⟩\ntheorem main : 1 ≤ 2 := by decide\n",
            ),
        ];
        let changes = Changes::between("old", "new", files);
        assert_eq!(
            changes.summary(),
            "1 statement changed, 1 is new, 1 is gone."
        );
        let names = |goals: &[&str]| -> Vec<String> {
            let goals = goals.iter().map(|&name| name.to_owned()).collect();
            let found = changes.in_order(&goals);
            found.iter().map(|change| change.name.clone()).collect()
        };
        assert_eq!(names(&[]), ["a", "gone", "main"]);
        assert_eq!(names(&["main"]), ["main", "a", "gone"]);
    }
}

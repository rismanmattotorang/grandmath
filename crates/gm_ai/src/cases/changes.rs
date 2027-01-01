//! A13, what changed. The difference is computed; only the words are the model's.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::unable;
use crate::desk::Desk;
use crate::library::Declaration;
use crate::shown::{data, plain};
use crate::{Brief, Ending, Judgement, Task, Tools};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    pub name: String,
    pub kind: ChangeKind,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The declarations that differ between two versions of a library. White space does not
/// count. Needs no model.
pub fn differences<'a>(
    before: impl IntoIterator<Item = &'a Declaration>,
    after: impl IntoIterator<Item = &'a Declaration>,
) -> Vec<Change> {
    let statements =
        |declarations: &mut dyn Iterator<Item = &'a Declaration>| -> BTreeMap<String, String> {
            declarations
                .map(|found| {
                    (
                        found.name.clone(),
                        found
                            .statement
                            .split_whitespace()
                            .collect::<Vec<_>>()
                            .join(" "),
                    )
                })
                .collect()
        };
    let before = statements(&mut before.into_iter());
    let after = statements(&mut after.into_iter());
    let names: BTreeSet<&String> = before.keys().chain(after.keys()).collect();
    names
        .into_iter()
        .filter_map(|name| {
            let (old, new) = (before.get(name), after.get(name));
            let kind = match (old, new) {
                (None, _) => ChangeKind::Added,
                (_, None) => ChangeKind::Removed,
                _ if old != new => ChangeKind::Changed,
                _ => return None,
            };
            Some(Change {
                name: name.clone(),
                kind,
                before: old.cloned(),
                after: new.cloned(),
            })
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ChangeNote {
    pub change: Change,
    pub note: String,
}

#[derive(Deserialize, JsonSchema)]
struct Answer {
    unable: Option<String>,
    notes: Vec<Note>,
}

#[derive(Deserialize, JsonSchema)]
struct Note {
    /// The name as it stands in the list.
    name: String,
    /// What the change means for someone who learned the old version, in one or two
    /// sentences.
    note: String,
}

const CHANGES: &str = "\
A library was updated. Say what its changed statements mean for the learner. Write a note only for changes that matter; renamed variables do not. A removed name may have come back under another one: look before you say that it is gone.
Use only names from the list of changes.";

/// How many changes are described at once. The rest is listed without words.
const MOST: usize = 60;

/// Describes the changes that touch what the learner works with (A13). `matters` are the
/// names in their paths and open lessons.
pub async fn describe_changes(
    task: &mut Task,
    desk: &Desk,
    changes: &[Change],
    matters: &BTreeSet<String>,
) -> Result<Vec<ChangeNote>, Ending> {
    let relevant: Vec<&Change> = changes
        .iter()
        .filter(|change| matters.contains(&change.name))
        .take(MOST)
        .collect();
    if relevant.is_empty() {
        return Ok(Vec::new());
    }
    let brief = Brief {
        instructions: CHANGES.into(),
        question: format!(
            "Describe these changes.\n{}",
            data("the changes", &json!(relevant).to_string())
        ),
    };
    task.converse(brief, &Tools::reading(desk), async |answer: Answer, _| {
        if let Some(end) = unable(&answer.unable) {
            return Ok(end);
        }
        let mut notes = Vec::new();
        for said in answer.notes {
            let Some(change) = relevant.iter().find(|change| change.name == said.name) else {
                return Ok(Judgement::back(
                    "unknown name",
                    format!("{} is not in the list of changes.", said.name),
                ));
            };
            notes.push(ChangeNote {
                change: (*change).clone(),
                note: plain(&said.note),
            });
        }
        Ok(Judgement::Accept(notes))
    })
    .await
}

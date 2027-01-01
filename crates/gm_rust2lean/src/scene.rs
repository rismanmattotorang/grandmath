//! The scene of one translated function or type.

use std::fs;
use std::path::Path;

use gm_author::{Language, Note, Subject, Translated, translation};
use gm_scene::{Scene, Status};

use crate::project::{Item, TRANSLATED, lean_source};
use crate::{TranslateError, Translation, at};

/// The scene of what stands at a line of a Rust file.
pub fn translated_scene(
    translation: &Translation,
    path: &str,
    line: u32,
) -> Result<Scene, TranslateError> {
    // A method is inside the lines of its module; the shortest one is meant.
    let item = translation
        .items
        .iter()
        .filter(|item| !item.is_part && item.path == path)
        .filter(|item| (documented(translation, item)..=item.lines[1]).contains(&line))
        .min_by_key(|item| item.lines[1] - item.lines[0]);
    scene(translation, item.ok_or(TranslateError::Nothing)?)
}

/// The first line of the comment above an item.
fn documented(translation: &Translation, item: &Item) -> u32 {
    let text = fs::read_to_string(translation.package.join(&item.path)).unwrap_or_default();
    above(&text, item.lines[0]).0
}

/// Where the comment and the attributes above a line start, and the words of the comment.
fn above(text: &str, line: u32) -> (u32, String) {
    let lines: Vec<&str> = text.lines().collect();
    let first = usize::try_from(line.saturating_sub(1)).unwrap_or_default();
    let before = lines.get(..first).unwrap_or_default();
    let mut words = Vec::new();
    let mut start = line;
    for row in before.iter().rev() {
        let row = row.trim();
        if let Some(said) = row.strip_prefix("///") {
            words.push(said.trim());
        } else if !row.starts_with("#[") {
            break;
        }
        start -= 1;
    }
    words.reverse();
    (start, words.join("\n"))
}

fn read(folder: &Path, path: &str) -> Result<String, TranslateError> {
    let file = folder.join(path);
    fs::read_to_string(&file).map_err(at(file))
}

fn scene(from: &Translation, item: &Item) -> Result<Scene, TranslateError> {
    let text = read(&from.package, &item.path)?;
    let [first, last] = item
        .lines
        .map(|line| usize::try_from(line).unwrap_or(usize::MAX));
    let lines: Vec<&str> = text
        .lines()
        .skip(first.saturating_sub(1))
        .take((last + 1).saturating_sub(first))
        .collect();
    let (_, doc) = above(&text, item.lines[0]);
    let generated = read(&from.package.join(TRANSLATED), &item.lean_path)?;
    // The body of a loop is a function of its own in Lean. It comes before the one that
    // uses it. What only repeats it is left out.
    let parts = from
        .items
        .iter()
        .filter(|other| other.is_part && other.rust == item.rust && other.lean.ends_with(".body"));
    let mut lean = Vec::new();
    for part in parts.chain([item]) {
        let (_, excerpt) = lean_source(&generated, &part.lean).ok_or(TranslateError::Nothing)?;
        let whole = excerpt.source.trim_end();
        // Attributes for Aeneas's tactics say nothing to a reader.
        let start = whole.find(&excerpt.statement).unwrap_or_default();
        lean.push(whole[start..].to_owned());
    }
    let lean = lean.join("\n\n");
    let missing = lean.split_whitespace().any(|word| word == "sorry");
    let subject = Subject {
        name: item.rust.clone(),
        word: if item.is_type { "type" } else { "fn" }.into(),
        language: Language::Rust,
        module: item.path.trim_end_matches(".rs").replace('/', "."),
        path: item.path.clone(),
        line: item.lines[0],
        doc: (!doc.is_empty()).then_some(doc),
        statement: lines.first().copied().unwrap_or_default().to_owned(),
        source: Some(outdented(&lines)),
        repo: None,
        rev: None,
        toolchain: None,
        status: Status::Illustration,
        axioms: None,
    };
    let translated = Translated {
        name: item.lean.clone(),
        source: lean,
        notes: notes(item, missing),
    };
    let picture = translation(&subject, &translated)?;
    Ok(gm_author::scene(&subject, picture)?)
}

fn notes(item: &Item, missing: bool) -> Vec<Note> {
    let note = |name: &str, title: &str, say: &str| Note {
        name: name.into(),
        title: title.into(),
        say: say.into(),
    };
    let mut notes = Vec::new();
    if missing {
        notes.push(note(
            "missing",
            "Aeneas could not translate the body",
            "The word sorry stands for it, so nothing can be proved about this function yet.",
        ));
    }
    if item.can_fail {
        notes.push(note(
            "fail",
            "Its answer is a Result",
            "Rust stops when a number gets too large, a divisor is zero or an index is out of range. In Lean that is an answer too, so a theorem has to say when it does not happen.",
        ));
    }
    if item.can_diverge {
        notes.push(note(
            "diverge",
            "It might run forever",
            "Aeneas does not know that the function comes to an end. A theorem about its result has to show that.",
        ));
    }
    notes.push(note(
        "trust",
        "A theorem is about the translated function",
        "The translation is trusted and not proved. The compiled program is not part of the theorem.",
    ));
    notes
}

/// Lines without the indent that they share.
fn outdented(lines: &[&str]) -> String {
    let indent = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or_default();
    lines
        .iter()
        .map(|line| line.get(indent..).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_comment_above_belongs_to_the_item() {
        let text = "//! File.\n\n/// One.\n/// Two.\n#[inline]\nfn a() {}\n";
        assert_eq!(above(text, 6), (3, "One.\nTwo.".to_owned()));
        assert_eq!(above(text, 1), (1, String::new()));
        assert_eq!(outdented(&["    a", "", "      b"]), "a\n\n  b");
    }
}

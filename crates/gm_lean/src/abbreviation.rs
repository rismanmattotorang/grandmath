//! Unicode input: `\alpha` becomes `α` while typing. The list and the rules are those of
//! Lean's own editor support.

use std::collections::BTreeMap;
use std::sync::LazyLock;

/// From `leanprover/vscode-lean4`, `lean4-unicode-input`, at
/// `ae9dcd79a37a21bcda32ed8994532e06ce1253c9`, Apache-2.0.
const LIST: &str = include_str!("abbreviations.json");
/// Where the cursor goes inside a pair of brackets.
const CURSOR: &str = "$CURSOR";

static ABBREVIATIONS: LazyLock<BTreeMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(LIST).unwrap_or_default());

/// What to write in place of the last characters before the cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacement {
    /// How many characters before the cursor to replace.
    pub characters: usize,
    pub text: String,
    /// Where the cursor goes, in bytes from the start of `text`.
    pub cursor: usize,
}

/// Call this after each typed character with the line up to the cursor. An abbreviation is
/// replaced as soon as no longer one could be meant, or when a character ends it.
pub fn replacement(before: &str) -> Option<Replacement> {
    let start = before.rfind('\\')?;
    let typed = &before[start + 1..];
    let last = typed.chars().next_back()?;
    // Two backslashes write one.
    if start > 0 && before[..start].ends_with('\\') {
        return None;
    }
    let characters = typed.chars().count() + 1;
    if continues(typed).next().is_some() {
        let only = continues(typed).nth(1).is_none();
        let exact = ABBREVIATIONS.get(typed).filter(|_| only)?;
        return Some(make(exact, "", characters));
    }
    // The last character ended it, and stays.
    let kept = typed.len() - last.len_utf8();
    let name = &typed[..kept];
    if name.is_empty() {
        return None;
    }
    let shortest = continues(name).min_by_key(|(known, _)| known.chars().count())?;
    Some(make(shortest.1, &typed[kept..], characters))
}

fn continues(typed: &str) -> impl Iterator<Item = (&String, &String)> {
    ABBREVIATIONS
        .range(typed.to_owned()..)
        .take_while(move |(known, _)| known.starts_with(typed))
}

fn make(symbol: &str, kept: &str, characters: usize) -> Replacement {
    let (before, after) = symbol.split_once(CURSOR).unwrap_or((symbol, ""));
    // A character that ended the abbreviation of a bracket pair belongs between them.
    let inside = symbol.contains(CURSOR);
    let text = format!("{before}{kept}{after}");
    Replacement {
        characters,
        cursor: if inside {
            before.len() + kept.len()
        } else {
            text.len()
        },
        text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Types one character after the other, as the editor does.
    fn type_in(keys: &str) -> String {
        let (mut before, mut after) = (String::new(), String::new());
        for key in keys.chars() {
            before.push(key);
            if let Some(change) = replacement(&before) {
                for _ in 0..change.characters {
                    before.pop();
                }
                before.push_str(&change.text[..change.cursor]);
                after.insert_str(0, &change.text[change.cursor..]);
            }
        }
        format!("{before}|{after}")
    }

    #[test]
    fn symbols_appear_while_typing() {
        assert!(ABBREVIATIONS.len() > 1_800);
        for (keys, text) in [
            ("\\alpha x", "α x|"),
            ("\\a ", "α |"),
            ("\\to ", "→ |"),
            ("\\forall x", "∀ x|"),
            ("\\N)", "ℕ)|"),
            ("x\\_1 ", "x₁ |"),
            ("\\<>x", "⟨x|⟩"),
            ("fun x \\mapsto ", "fun x ↦ |"),
            ("a \\\\ b", "a \\\\ b|"),
            ("\\ ", "\\ |"),
            ("no slash", "no slash|"),
        ] {
            assert_eq!(type_in(keys), text, "{keys}");
        }
    }
}

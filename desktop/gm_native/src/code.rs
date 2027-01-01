//! Colours for source code in a picture. It knows words, comments, strings and numbers of
//! Lean and Rust, not their grammar. The editor beside the stage does that better.

use gm_scene::Role;

/// A piece of a line and its colour. The pieces of a line, put together, are the line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub length: usize,
    pub role: Role,
}

const LEAN: &[&str] = &[
    "abbrev",
    "axiom",
    "by",
    "calc",
    "case",
    "class",
    "def",
    "do",
    "else",
    "end",
    "example",
    "exact",
    "extends",
    "forall",
    "fun",
    "have",
    "if",
    "import",
    "in",
    "inductive",
    "instance",
    "intro",
    "lemma",
    "let",
    "match",
    "namespace",
    "open",
    "private",
    "return",
    "rfl",
    "rw",
    "section",
    "show",
    "simp",
    "sorry",
    "structure",
    "termination_by",
    "then",
    "theorem",
    "variable",
    "where",
    "with",
    "∀",
    "∃",
    "λ",
];
const RUST: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "false", "fn", "for", "if", "impl", "in",
    "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "static",
    "struct", "trait", "true", "type", "use", "where", "while",
];

/// The pieces of every line of `text`.
pub fn pieces(text: &str, language: &str) -> Vec<Vec<Piece>> {
    let (words, line_comment, open, close) = match language {
        "rust" => (RUST, "//", "/*", "*/"),
        "lean" => (LEAN, "--", "/-", "-/"),
        _ => (&[][..], "", "", ""),
    };
    let known = !words.is_empty();
    let mut comments = 0;
    text.lines()
        .map(|line| {
            let mut found: Vec<Piece> = Vec::new();
            let mut rest = line;
            while let Some(first) = rest.chars().next() {
                let (length, role) = if known && comments > 0 {
                    if rest.starts_with(close) {
                        comments -= 1;
                        (close.len(), Role::Muted)
                    } else if rest.starts_with(open) {
                        comments += 1;
                        (open.len(), Role::Muted)
                    } else {
                        (first.len_utf8(), Role::Muted)
                    }
                } else if known && rest.starts_with(open) {
                    comments += 1;
                    (open.len(), Role::Muted)
                } else if known && rest.starts_with(line_comment) {
                    (rest.len(), Role::Muted)
                } else if known && first == '"' {
                    (string(rest), Role::Teal)
                } else if first.is_alphanumeric() || first == '_' {
                    let length = rest
                        .find(|next: char| !next.is_alphanumeric() && !"_'!?".contains(next))
                        .unwrap_or(rest.len());
                    let role = if words.contains(&&rest[..length]) {
                        Role::Rust
                    } else if known && (first.is_uppercase() || first.is_ascii_digit()) {
                        Role::Teal
                    } else {
                        Role::Ink
                    };
                    (length, role)
                } else {
                    let length = first.len_utf8();
                    let role = if words.contains(&&rest[..length]) {
                        Role::Rust
                    } else {
                        Role::Ink
                    };
                    (length, role)
                };
                match found.last_mut() {
                    Some(last) if last.role == role => last.length += length,
                    _ => found.push(Piece { length, role }),
                }
                rest = &rest[length..];
            }
            found
        })
        .collect()
}

/// The length of the string literal that `text` starts with, up to the end of the line.
fn string(text: &str) -> usize {
    let mut escaped = false;
    for (at, character) in text.char_indices().skip(1) {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }
    text.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colours(text: &str, language: &str) -> Vec<(String, Role)> {
        pieces(text, language)
            .into_iter()
            .zip(text.lines())
            .flat_map(|(pieces, line)| {
                let mut at = 0;
                pieces
                    .into_iter()
                    .map(|piece| {
                        at += piece.length;
                        (line[at - piece.length..at].trim().to_owned(), piece.role)
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|(text, _)| !text.is_empty())
            .collect()
    }

    #[test]
    fn colours_lean() {
        let found = colours("/- a /- b -/\n c -/ theorem add' (n : Nat) -- why", "lean");
        let expected = [
            ("/- a /- b -/", Role::Muted),
            ("c -/", Role::Muted),
            ("theorem", Role::Rust),
            ("add' (n :", Role::Ink),
            ("Nat", Role::Teal),
            (")", Role::Ink),
            ("-- why", Role::Muted),
        ];
        assert_eq!(found, expected.map(|(text, role)| (text.to_owned(), role)));
    }

    #[test]
    fn a_string_hides_words_and_comments() {
        let found = colours(r#"let a = "fn \" // b"; x"#, "rust");
        assert_eq!(found[2], (r#""fn \" // b""#.to_owned(), Role::Teal));
    }

    #[test]
    fn other_languages_stay_plain() {
        assert_eq!(
            colours("if Then \"x", ""),
            [("if Then \"x".to_owned(), Role::Ink)]
        );
    }
}

//! Just enough of Lean's surface syntax to find the places that matter: what is code and
//! what is a comment or a string, where a `sorry` stands, and where a statement ends.

use std::ops::Range;

/// A `sorry` in a source file, the place a proof is wanted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hole {
    /// The bytes of the word.
    pub span: Range<usize>,
    /// Starts at 1.
    pub line: usize,
    /// Characters before it on its line.
    pub column: usize,
}

/// Replaces everything that is not code by spaces. Byte positions and line breaks stay.
pub fn code_only(source: &str) -> String {
    let bytes = source.as_bytes();
    let mut code = bytes.to_vec();
    let mut blank = |range: Range<usize>| {
        for byte in &mut code[range] {
            if *byte != b'\n' {
                *byte = b' ';
            }
        }
    };
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let length = if rest.starts_with(b"/-") {
            block_comment(rest)
        } else if rest.starts_with(b"--") {
            rest.iter()
                .position(|&byte| byte == b'\n')
                .unwrap_or(rest.len())
        } else if rest[0] == b'"' {
            string(rest)
        } else {
            at += 1;
            continue;
        };
        blank(at..at + length);
        at += length;
    }
    // Whole characters were replaced, byte by byte, so this is still UTF-8.
    String::from_utf8(code).unwrap_or_default()
}

fn block_comment(bytes: &[u8]) -> usize {
    let (mut depth, mut at) = (0, 0);
    while at < bytes.len() {
        if bytes[at..].starts_with(b"/-") {
            depth += 1;
            at += 2;
        } else if bytes[at..].starts_with(b"-/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    bytes.len()
}

fn string(bytes: &[u8]) -> usize {
    let mut at = 1;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => return at + 1,
            _ => at += 1,
        }
    }
    bytes.len()
}

/// Whether a character can be part of a Lean name.
pub fn is_name_character(character: char) -> bool {
    character.is_alphanumeric() || matches!(character, '_' | '\'' | '.' | '!' | '?' | '«' | '»')
}

/// The words of Lean code, with their byte positions. Dotted names count as one word.
pub fn words(source: &str) -> Vec<(usize, String)> {
    let code = code_only(source);
    let mut found = Vec::new();
    let mut start = None;
    for (at, character) in code.char_indices().chain([(code.len(), ' ')]) {
        match (is_name_character(character), start) {
            (true, None) => start = Some(at),
            (false, Some(begin)) => {
                found.push((begin, code[begin..at].to_owned()));
                start = None;
            }
            _ => {}
        }
    }
    found
}

/// Every `sorry` in the code, in order.
pub fn holes(source: &str) -> Vec<Hole> {
    words(source)
        .into_iter()
        .filter(|(_, word)| word == "sorry")
        .map(|(start, word)| {
            let before = &source[..start];
            let line_start = before.rfind('\n').map_or(0, |at| at + 1);
            Hole {
                span: start..start + word.len(),
                line: before.matches('\n').count() + 1,
                column: before[line_start..].chars().count(),
            }
        })
        .collect()
}

impl Hole {
    /// The source with `proof` in place of the `sorry`. Further lines of the proof are
    /// indented like its first.
    pub fn fill(&self, source: &str, proof: &str) -> String {
        let indent = format!("\n{}", " ".repeat(self.column));
        let proof = proof.trim().replace("\r\n", "\n").replace('\n', &indent);
        format!(
            "{}{proof}{}",
            &source[..self.span.start],
            &source[self.span.end..]
        )
    }
}

/// Words that begin a command. None of them belongs inside a statement or a proof.
const COMMANDS: [&str; 46] = [
    "abbrev",
    "add_decl_doc",
    "attribute",
    "axiom",
    "builtin_initialize",
    "class",
    "constant",
    "declare_syntax_cat",
    "def",
    "deriving",
    "elab",
    "elab_rules",
    "end",
    "example",
    "export",
    "import",
    "inductive",
    "infix",
    "infixl",
    "infixr",
    "initialize",
    "instance",
    "lemma",
    "local",
    "macro",
    "macro_rules",
    "mutual",
    "namespace",
    "noncomputable",
    "notation",
    "opaque",
    "partial",
    "postfix",
    "prefix",
    "private",
    "protected",
    "public",
    "run_cmd",
    "run_elab",
    "run_meta",
    "scoped",
    "section",
    "structure",
    "syntax",
    "theorem",
    "unsafe",
];

/// A statement: the part of a theorem between its name and `:=`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signature {
    /// `(n : Nat) (h : 0 < n)`, or nothing.
    pub binders: String,
    /// What is claimed.
    pub claim: String,
}

impl Signature {
    /// Splits `(n : Nat) : n = n`. Text without binders in front, such as `∀ n : Nat, n = n`,
    /// is a claim as a whole. Refuses anything that would end the statement early or
    /// start another command, which would let a statement smuggle in more code.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let code = code_only(text);
        if let Some(word) = command_word(text) {
            return Err(format!("a statement cannot contain the command `{word}`"));
        }
        if code.contains('#') {
            return Err("a statement cannot contain a `#` command".into());
        }
        let mut depth = 0_i32;
        let mut split = None;
        // Binders stand in brackets. Anything outside them belongs to the claim.
        let mut only_binders = true;
        let mut claimed = false;
        let characters: Vec<(usize, char)> = code.char_indices().collect();
        for (index, &(at, character)) in characters.iter().enumerate() {
            let next = characters.get(index + 1).map(|&(_, next)| next);
            match character {
                '(' | '[' | '{' | '⟨' | '⦃' => depth += 1,
                ')' | ']' | '}' | '⟩' | '⦄' => depth -= 1,
                ':' if depth == 0 && next == Some('=') => {
                    return Err("a statement ends before `:=`".into());
                }
                ':' if depth == 0 && split.is_none() => {
                    split = Some(at);
                    only_binders = !claimed;
                }
                other => claimed |= depth == 0 && !other.is_whitespace(),
            }
            if depth < 0 {
                return Err("the brackets do not match".into());
            }
        }
        if depth != 0 {
            return Err("the brackets do not match".into());
        }
        let split = match split.filter(|_| only_binders) {
            Some(split) => split,
            None if claimed => {
                return Ok(Self {
                    binders: String::new(),
                    claim: text.to_owned(),
                });
            }
            None => return Err("a statement needs a `:` before what it claims".into()),
        };
        let claim = text[split + 1..].trim();
        if claim.is_empty() {
            return Err("nothing is claimed after the `:`".into());
        }
        Ok(Self {
            binders: text[..split].trim().to_owned(),
            claim: claim.to_owned(),
        })
    }

    /// The statement as one closed proposition.
    pub fn closed(&self) -> String {
        if self.binders.is_empty() {
            self.claim.clone()
        } else {
            format!("∀ {}, {}", self.binders, self.claim)
        }
    }

    /// A theorem of this statement, with a hole for the proof.
    pub fn theorem(&self, name: &str) -> String {
        format!(
            "theorem {name} {} :\n    {} := by\n  sorry\n",
            self.binders, self.claim
        )
        .replace("  :\n", " :\n")
    }
}

/// The first word that starts a command, if there is one.
pub fn command_word(text: &str) -> Option<String> {
    words(text)
        .into_iter()
        .map(|(_, word)| word)
        .find(|word| COMMANDS.contains(&word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holes_are_found_only_in_code() {
        let source = "-- sorry\n/- a /- sorry -/ sorry -/\ndef s := \"sorry\"\ntheorem é : True := by\n  sorry\n";
        let holes = holes(source);
        assert_eq!(holes.len(), 1);
        assert_eq!((holes[0].line, holes[0].column), (5, 2));
        assert_eq!(
            holes[0].fill(source, "constructor\ntrivial"),
            source.replace("  sorry\n", "  constructor\n  trivial\n")
        );
    }

    #[test]
    fn a_name_that_contains_sorry_is_not_a_hole() {
        assert!(holes("exact not_sorry sorry' x.sorry").is_empty());
    }

    #[test]
    fn statements_are_split_at_the_outer_colon() {
        let signature = Signature::parse("(n : Nat) (h : 0 < n) : ∃ m : Nat, n = m + 1").unwrap();
        assert_eq!(signature.binders, "(n : Nat) (h : 0 < n)");
        assert_eq!(
            signature.closed(),
            "∀ (n : Nat) (h : 0 < n), ∃ m : Nat, n = m + 1"
        );
        assert_eq!(Signature::parse(": 1 = 1").unwrap().closed(), "1 = 1");
        for whole in [
            "∀ n : Nat, ∃ m : Nat, n < m",
            "1 + 1 = 2",
            "¬ (∃ n : Nat, n < 0)",
            "(2 : Int) + 1 = 3",
        ] {
            let signature = Signature::parse(whole).unwrap();
            assert_eq!(
                (signature.binders.as_str(), signature.claim.as_str()),
                ("", whole)
            );
        }
    }

    #[test]
    fn a_statement_cannot_smuggle_in_code() {
        for text in [
            ": True := trivial\ntheorem more : False",
            ": True\naxiom cheat : False",
            ": True\n#eval 1",
            ": True)",
            "(n : Nat)",
            "",
            "True := trivial",
            "∀ n : Nat, n = n\n#eval 1",
        ] {
            assert!(Signature::parse(text).is_err(), "{text}");
        }
    }
}

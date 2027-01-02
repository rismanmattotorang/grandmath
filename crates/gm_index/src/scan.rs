//! Reads one Lean file. This is a lexer that knows comments, strings and the commands that
//! open scopes or declare something. It does not know Lean's grammar.

use std::ops::Range;

/// What a declaration is, by the word that introduces it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Theorem,
    Lemma,
    Def,
    Abbrev,
    Structure,
    Class,
    Inductive,
    Instance,
    Axiom,
    Opaque,
}

impl Kind {
    pub const ALL: [Self; 10] = [
        Self::Theorem,
        Self::Lemma,
        Self::Def,
        Self::Abbrev,
        Self::Structure,
        Self::Class,
        Self::Inductive,
        Self::Instance,
        Self::Axiom,
        Self::Opaque,
    ];

    /// The Lean word.
    pub fn word(self) -> &'static str {
        match self {
            Self::Theorem => "theorem",
            Self::Lemma => "lemma",
            Self::Def => "def",
            Self::Abbrev => "abbrev",
            Self::Structure => "structure",
            Self::Class => "class",
            Self::Inductive => "inductive",
            Self::Instance => "instance",
            Self::Axiom => "axiom",
            Self::Opaque => "opaque",
        }
    }

    fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// States something that has a proof.
    pub fn is_theorem(self) -> bool {
        matches!(self, Self::Theorem | Self::Lemma)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Scanned {
    pub imports: Vec<String>,
    pub declarations: Vec<Found>,
    pub lines: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub name: String,
    pub kind: Kind,
    /// The line of the keyword, counted from 1.
    pub line: u32,
    /// The bytes of the documentation comment, without its marks.
    doc: Option<Range<usize>>,
    /// Where attributes and modifiers start.
    start: usize,
}

/// A declaration's own text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Excerpt {
    pub doc: Option<String>,
    /// From the keyword to where the value or proof starts.
    pub statement: String,
    /// The whole command, up to the next one.
    pub source: String,
}

enum Scope {
    Namespace(String),
    Other,
}

const MODIFIERS: [&str; 10] = [
    "private",
    "protected",
    "public",
    "noncomputable",
    "unsafe",
    "partial",
    "nonrec",
    "scoped",
    "local",
    "meta",
];

/// Reads the header exactly and finds the declarations.
pub fn scan(text: &str) -> Scanned {
    let mut reader = Reader::new(text);
    let imports = reader.imports();
    let mut declarations = Vec::new();
    let mut scopes: Vec<Scope> = Vec::new();
    while let Some(command) = reader.next_command() {
        match command.word {
            "namespace" => scopes.extend(
                components(reader.name())
                    .into_iter()
                    .map(|part| Scope::Namespace(part.to_owned())),
            ),
            "section" => {
                let parts = components(reader.name()).len().max(1);
                scopes.extend((0..parts).map(|_| Scope::Other));
            }
            "mutual" => scopes.push(Scope::Other),
            "end" => {
                let parts = components(reader.name()).len().max(1);
                scopes.truncate(scopes.len().saturating_sub(parts));
            }
            word => {
                let Some(mut kind) = Kind::from_word(word) else {
                    reader.skip_line();
                    continue;
                };
                let mut name = reader.name();
                if kind == Kind::Class && (name == "inductive" || name == "abbrev") {
                    kind = if name == "inductive" {
                        Kind::Inductive
                    } else {
                        Kind::Abbrev
                    };
                    name = reader.name();
                }
                // An instance may have no name. Lean then makes one up, which this cannot know.
                if !name.is_empty() {
                    declarations.push(Found {
                        name: full_name(&scopes, name),
                        kind,
                        line: reader.line_of(command.keyword),
                        doc: command.doc,
                        start: command.start,
                    });
                }
            }
        }
        reader.skip_line();
    }
    Scanned {
        imports,
        declarations,
        lines: reader.line_of(text.len()),
    }
}

/// The declaration that a reader means with the cursor on `line`: the one around it, which
/// starts with its comment and attributes, or else the one before. Above all of them it is
/// the first. Inside an `example`, which has no name, it is nothing.
pub fn declaration_at(text: &str, line: u32) -> Option<Found> {
    let mut reader = Reader::new(text);
    let mut found = scan(text).declarations;
    let before = found
        .iter()
        .take_while(|found| {
            let doc = found.doc.as_ref().map_or(found.start, |doc| doc.start);
            reader.line_of(doc.min(found.start)) <= line
        })
        .count();
    let mut commands = Reader::new(text);
    let mut last = "";
    while let Some(command) = commands.next_command() {
        if commands.line_of(command.start) > line {
            break;
        }
        last = command.word;
        commands.skip_line();
    }
    if last == "example" {
        return None;
    }
    (!found.is_empty()).then(|| found.swap_remove(before.saturating_sub(1)))
}

/// The text of the declaration that starts at `line`, as [`scan`] reported it.
pub fn excerpt(text: &str, line: u32) -> Option<Excerpt> {
    excerpts(text, &[line]).pop().flatten()
}

/// The texts of several declarations of one file, which is scanned once for all.
pub(crate) fn excerpts(text: &str, lines: &[u32]) -> Vec<Option<Excerpt>> {
    let scanned = scan(text);
    let one = |line: u32| {
        // In the order of the file, and the first of those on one line.
        let all = &scanned.declarations;
        let found = all.get(all.partition_point(|found| found.line < line))?;
        if found.line != line {
            return None;
        }
        let mut reader = Reader::new(text);
        reader.at = found.start;
        let command = reader.next_command()?;
        let statement_end = reader.end_of_statement();
        reader.at = command.keyword;
        reader.skip_line();
        let end = reader
            .next_command_start()
            .unwrap_or(text.len())
            .max(statement_end);
        Some(Excerpt {
            doc: found.doc.clone().map(|doc| text[doc].trim().to_owned()),
            statement: text[command.keyword..statement_end].trim_end().to_owned(),
            source: text[found.start..end].trim_end().to_owned(),
        })
    };
    lines.iter().map(|line| one(*line)).collect()
}

/// The pieces of code between comments and strings.
pub(crate) fn without_comments(text: &str) -> Vec<&str> {
    let mut reader = Reader::new(text);
    let mut pieces = Vec::new();
    let mut start = reader.at;
    while reader.at < text.len() {
        let before = reader.at;
        reader.skip_one();
        if reader.at > before + 1 {
            pieces.push(&text[start..before]);
            start = reader.at;
        }
    }
    pieces.push(&text[start..]);
    pieces
}

fn full_name(scopes: &[Scope], name: &str) -> String {
    if let Some(absolute) = name.strip_prefix("_root_.") {
        return absolute.to_owned();
    }
    let mut full = String::new();
    for scope in scopes {
        if let Scope::Namespace(part) = scope {
            full.push_str(part);
            full.push('.');
        }
    }
    full.push_str(name);
    full
}

/// Splits at dots that are not inside `«»`.
fn components(name: &str) -> Vec<&str> {
    let mut quoted = false;
    name.split(|character| {
        match character {
            '«' => quoted = true,
            '»' => quoted = false,
            _ => {}
        }
        character == '.' && !quoted
    })
    .filter(|part| !part.is_empty())
    .collect()
}

struct Command<'a> {
    word: &'a str,
    /// Where the word starts.
    keyword: usize,
    /// Where attributes and modifiers start.
    start: usize,
    doc: Option<Range<usize>>,
}

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    /// The last position whose line was asked for, and that line.
    counted: (usize, u32),
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        let at = if text.starts_with('\u{feff}') { 3 } else { 0 };
        Self {
            text,
            bytes: text.as_bytes(),
            at,
            counted: (0, 1),
        }
    }

    fn starts_with(&self, prefix: &str) -> bool {
        self.bytes[self.at..].starts_with(prefix.as_bytes())
    }

    fn line_of(&mut self, position: usize) -> u32 {
        let (from, line) = if position >= self.counted.0 {
            self.counted
        } else {
            (0, 1)
        };
        let breaks = memchr::memchr_iter(b'\n', &self.bytes[from..position]).count();
        self.counted = (
            position,
            line.saturating_add(u32::try_from(breaks).unwrap_or(u32::MAX)),
        );
        self.counted.1
    }

    /// Imports may only come first, after comments, `module` and `prelude`.
    fn imports(&mut self) -> Vec<String> {
        let mut imports = Vec::new();
        loop {
            // The comment before the first command belongs to that command.
            let before = self.at;
            self.skip_space_and_comments();
            let mut word = self.word();
            while matches!(word, "public" | "private" | "meta") {
                self.skip_space_and_comments();
                word = self.word();
            }
            match word {
                "module" | "prelude" => {}
                "import" => {
                    self.skip_space_and_comments();
                    let mut name = self.name();
                    if name == "all" {
                        name = self.name();
                    }
                    imports.push(name.replace(['«', '»'], ""));
                }
                _ => {
                    self.at = before;
                    return imports;
                }
            }
        }
    }

    /// Goes to the next command that starts a line and reads up to its keyword.
    fn next_command(&mut self) -> Option<Command<'a>> {
        let mut doc = None;
        loop {
            self.at = self.next_line_start()?;
            if self.starts_with("/-") {
                let from = self.at;
                let is_doc = self.starts_with("/--");
                self.skip_block_comment();
                doc = is_doc.then(|| from + 3..self.at.saturating_sub(2).max(from + 3));
                self.skip_space_and_comments();
                if self.at >= self.bytes.len() {
                    return None;
                }
                // The comment belongs to what follows it, even on the same line.
                if self.starts_with("/-") {
                    continue;
                }
            }
            let start = self.at;
            while self.starts_with("@[") {
                self.at += 1;
                self.skip_brackets();
                self.skip_space_and_comments();
            }
            let mut keyword = self.at;
            let mut word = self.word();
            while MODIFIERS.contains(&word) {
                self.skip_space_and_comments();
                keyword = self.at;
                word = self.word();
            }
            if word.is_empty() {
                self.skip_line();
                doc = None;
                continue;
            }
            return Some(Command {
                word,
                keyword,
                start,
                doc,
            });
        }
    }

    /// The start of the next line that begins with something at its first column, without
    /// moving there.
    fn next_command_start(&self) -> Option<usize> {
        let mut ahead = Reader {
            at: self.at,
            ..Reader::new(self.text)
        };
        ahead.next_line_start()
    }

    /// Stays here if this is such a line already.
    fn next_line_start(&mut self) -> Option<usize> {
        while self.at < self.bytes.len() {
            let at_start = self.at == 0 || self.bytes[self.at - 1] == b'\n' || self.after_comment();
            match self.bytes[self.at] {
                b' ' | b'\t' | b'\n' | b'\r' => self.skip_line(),
                _ if !at_start || self.starts_with("--") => self.skip_line(),
                _ => return Some(self.at),
            }
        }
        None
    }

    fn after_comment(&self) -> bool {
        self.bytes[..self.at].trim_ascii_end().ends_with(b"-/")
    }

    /// To the start of the next line, over comments and strings that cross lines.
    fn skip_line(&mut self) {
        while self.at < self.bytes.len() {
            if self.bytes[self.at] == b'\n' {
                self.at += 1;
                return;
            }
            self.skip_one();
        }
    }

    /// One byte of code, or one comment, string or character.
    fn skip_one(&mut self) {
        match self.bytes[self.at] {
            b'-' if self.starts_with("--") => {
                self.at = memchr::memchr(b'\n', &self.bytes[self.at..])
                    .map_or(self.bytes.len(), |length| self.at + length);
            }
            b'/' if self.starts_with("/-") => self.skip_block_comment(),
            b'"' => self.skip_string(),
            b'r' if !self.follows_letter() => self.skip_raw_string(),
            b'\'' if !self.follows_letter() => {
                // A character such as '"'. Anything longer is not a character.
                let rest = &self.text[self.at + 1..];
                let mut characters = rest.char_indices();
                let end = match characters.next() {
                    Some((_, '\\')) => rest
                        .bytes()
                        .skip(2)
                        .take(8)
                        .position(|byte| byte == b'\'')
                        .map(|length| length + 3),
                    Some(_) => characters
                        .next()
                        .filter(|(_, close)| *close == '\'')
                        .map(|(at, _)| at + 1),
                    None => None,
                };
                self.at += 1 + end.unwrap_or(0);
            }
            _ => self.at += 1,
        }
    }

    fn follows_letter(&self) -> bool {
        self.text[..self.at]
            .chars()
            .next_back()
            .is_some_and(|before| before.is_alphanumeric() || matches!(before, '_' | '\''))
    }

    fn skip_string(&mut self) {
        self.at += 1;
        while let Some(length) = memchr::memchr2(b'"', b'\\', &self.bytes[self.at..]) {
            self.at += length;
            if self.bytes[self.at] == b'"' {
                self.at += 1;
                return;
            }
            self.at = (self.at + 2).min(self.bytes.len());
        }
        self.at = self.bytes.len();
    }

    /// `r"…"` or `r#"…"#`; any other `r` is one letter.
    fn skip_raw_string(&mut self) {
        let hashes = self.bytes[self.at + 1..]
            .iter()
            .take_while(|byte| **byte == b'#')
            .count();
        let quote = self.at + 1 + hashes;
        self.at += 1;
        if self.bytes.get(quote) != Some(&b'"') {
            return;
        }
        let close = format!("\"{}", "#".repeat(hashes));
        self.at = memchr::memmem::find(&self.bytes[quote + 1..], close.as_bytes())
            .map_or(self.bytes.len(), |length| quote + 1 + length + close.len());
    }

    /// Block comments nest.
    fn skip_block_comment(&mut self) {
        let mut depth = 0_usize;
        while self.at < self.bytes.len() {
            if self.starts_with("/-") {
                depth += 1;
                self.at += 2;
            } else if self.starts_with("-/") {
                depth -= 1;
                self.at += 2;
                if depth == 0 {
                    return;
                }
            } else {
                self.at += 1;
                self.at += memchr::memchr2(b'/', b'-', &self.bytes[self.at..])
                    .unwrap_or(self.bytes.len() - self.at);
            }
        }
    }

    fn skip_space_and_comments(&mut self) {
        while self.at < self.bytes.len() {
            if self.bytes[self.at].is_ascii_whitespace() {
                self.at += 1;
            } else if self.starts_with("--") || self.starts_with("/-") {
                self.skip_one();
            } else {
                return;
            }
        }
    }

    /// From an opening bracket to after the one that closes it.
    fn skip_brackets(&mut self) {
        let mut depth = 0_usize;
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b'(' | b'[' | b'{' => {
                    depth += 1;
                    self.at += 1;
                }
                b')' | b']' | b'}' => {
                    depth = depth.saturating_sub(1);
                    self.at += 1;
                    if depth == 0 {
                        return;
                    }
                }
                _ => self.skip_one(),
            }
        }
    }

    fn word(&mut self) -> &'a str {
        let start = self.at;
        while self
            .bytes
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
        {
            self.at += 1;
        }
        &self.text[start..self.at]
    }

    /// The name after the keyword on the same or the next line, or nothing.
    fn name(&mut self) -> &'a str {
        let before = self.at;
        while self
            .bytes
            .get(self.at)
            .is_some_and(|byte| matches!(byte, b' ' | b'\t'))
        {
            self.at += 1;
        }
        // A long name may stand on the next line, indented.
        if self.bytes[self.at..].starts_with(b"\n ") {
            self.skip_space_and_comments();
        }
        let start = self.at;
        let mut quoted = false;
        for (offset, character) in self.text[start..].char_indices() {
            let ends = match character {
                '«' => {
                    quoted = true;
                    false
                }
                '»' => {
                    quoted = false;
                    false
                }
                _ if quoted => character == '\n',
                '.' => self.text[start + offset + 1..].starts_with('{'),
                _ => {
                    character.is_whitespace()
                        || matches!(
                            character,
                            '(' | ')' | '[' | ']' | '{' | '}' | '⦃' | ':' | '|' | ',' | '"' | '@'
                        )
                }
            };
            if ends {
                self.at = start + offset;
                break;
            }
            self.at = start + offset + character.len_utf8();
        }
        let name = &self.text[start..self.at];
        if name.is_empty() {
            self.at = before;
        }
        name
    }

    /// From after the keyword to `:=`, `where`, or the first alternative.
    fn end_of_statement(&mut self) -> usize {
        let mut depth = 0_usize;
        while self.at < self.bytes.len() {
            match self.bytes[self.at] {
                b'(' | b'[' | b'{' => {
                    depth += 1;
                    self.at += 1;
                }
                b')' | b']' | b'}' => {
                    depth = depth.saturating_sub(1);
                    self.at += 1;
                }
                b':' if depth == 0 && self.starts_with(":=") => return self.at,
                b'w' if depth == 0 && !self.follows_letter() && self.starts_with("where") => {
                    return self.at;
                }
                b'\n' => {
                    let next = &self.bytes[self.at + 1..];
                    let indent = next
                        .iter()
                        .take_while(|byte| matches!(byte, b' ' | b'\t'))
                        .count();
                    let starts_something =
                        indent == 0 && next.first().is_some_and(|byte| !byte.is_ascii_whitespace());
                    if depth == 0 && (starts_something || next.get(indent) == Some(&b'|')) {
                        return self.at;
                    }
                    self.at += 1;
                }
                _ => self.skip_one(),
            }
        }
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(text: &str) -> Vec<(String, Kind, u32)> {
        scan(text)
            .declarations
            .into_iter()
            .map(|found| (found.name, found.kind, found.line))
            .collect()
    }

    #[test]
    fn the_cursor_means_the_declaration_around_it() {
        let text = "import A\n\n/-- One.\nMore. -/\n@[simp]\ntheorem a : 1 = 1 := by\n  rfl\n\n/-- Two. -/\ndef b := 1\n";
        let names: Vec<String> = (1..=11)
            .map(|line| declaration_at(text, line).unwrap().name)
            .collect();
        assert_eq!(names.concat(), "aaaaaaaabbb");
        assert!(declaration_at("-- nothing", 1).is_none());
        let text = "def b := 1\n\nexample : b = 1 := by\n  rfl\n\ndef c := 1\n";
        assert!(declaration_at(text, 4).is_none());
        assert_eq!(declaration_at(text, 6).unwrap().name, "c");
    }

    #[test]
    fn reads_the_header_exactly() {
        let text = "/- a /- nested -/ import No -/\nmodule\n\nprelude -- import No\npublic import A.B\nimport all C\nmeta import D.«E F»\n\nimport_something\ndef x := 1\nimport No\n";
        assert_eq!(scan(text).imports, ["A.B", "C", "D.E F"]);
    }

    #[test]
    fn names_follow_namespaces_and_sections() {
        let text = "namespace A.B\nsection\ntheorem one : True := trivial\nend\nsection S\n@[simp, to_additive (attr := simp)]\nprotected lemma\n    two.three : True := trivial\nend S\nend B\ndef four.{u} (x : Type u) := x\ndef _root_.five := 5\nend A\nnoncomputable instance : Inhabited Nat := ⟨0⟩\ninstance named : Inhabited Nat := ⟨0⟩\n";
        assert_eq!(
            names(text),
            [
                ("A.B.one".into(), Kind::Theorem, 3),
                ("A.B.two.three".into(), Kind::Lemma, 7),
                ("A.four".into(), Kind::Def, 11),
                ("five".into(), Kind::Def, 12),
                ("named".into(), Kind::Instance, 15),
            ]
        );
    }

    #[test]
    fn comments_strings_and_characters_hide_commands() {
        let text = "def a := \"\ntheorem no\n\"\n/-\ntheorem no\n-/\ndef b := '\"'\ndef c' := r#\"\"\ndef no\n\"#\ndef d := 1\n";
        let names: Vec<String> = names(text).into_iter().map(|found| found.0).collect();
        assert_eq!(names, ["a", "b", "c'", "d"]);
    }

    #[test]
    fn an_excerpt_has_the_comment_the_statement_and_the_source() {
        let text = "/-- The **sum**. -/\n@[simp]\ntheorem add (m : Nat := 0) :\n    m + 0 = m := by\n  simp\n\n/-- A tree. -/\ninductive Tree\n  | leaf\n  | node (l r : Tree)\n\nstructure P where\n  x : Nat\n";
        let first = excerpt(text, 3).unwrap();
        assert_eq!(first.doc.as_deref(), Some("The **sum**."));
        assert_eq!(
            first.statement,
            "theorem add (m : Nat := 0) :\n    m + 0 = m"
        );
        assert!(first.source.starts_with("@[simp]") && first.source.ends_with("simp"));
        let tree = excerpt(text, 8).unwrap();
        assert_eq!(tree.statement, "inductive Tree");
        assert!(tree.source.ends_with("| node (l r : Tree)"));
        assert_eq!(excerpt(text, 12).unwrap().statement, "structure P");
        assert_eq!(excerpt(text, 4), None);
    }

    #[test]
    fn never_panics_on_broken_text() {
        let text = "/-- α\n@[x\ndef «a b».c' : '\\\nend end\n'\"r#\"\nnamespace";
        for end in 0..=text.len() {
            if let Some(part) = text.get(..end) {
                for found in scan(part).declarations {
                    excerpt(part, found.line);
                }
            }
        }
    }
}

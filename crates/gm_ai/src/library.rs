//! The library the assistant looks things up in.
//!
//! [`Library`] is what it needs. `gm_index` will implement it over its database. Until then
//! [`Folder`] reads the source files of one folder.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use gm_scene::Status;
use gm_verify::text::{code_only, is_name_character, words};
use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Declaration {
    pub name: String,
    pub kind: String,
    pub module: String,
    /// Relative to the repository.
    pub path: String,
    pub line: usize,
    pub statement: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc: Option<String>,
    pub status: Status,
}

/// Where the declarations come from (`GM-AGT-7`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub repository: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Dependencies {
    pub uses: Vec<String>,
    pub used_by: Vec<String>,
    /// False when they were guessed from the text instead of read from Lean.
    pub exact: bool,
}

/// A group of declarations that belong together, found by code.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Topic {
    pub declarations: usize,
    /// What mathematicians would say it is about.
    pub ideas: Vec<String>,
    /// The declarations that the others in it use most.
    pub central: Vec<String>,
}

pub trait Library: Send + Sync {
    fn origin(&self) -> Origin;
    /// The best matches first.
    fn search(&self, text: &str, limit: usize) -> Vec<Declaration>;
    /// Theorems that could help to prove a goal, written in Lean.
    fn for_goal(&self, goal: &str, limit: usize) -> Vec<Declaration> {
        self.search(goal, limit)
    }
    fn declaration(&self, name: &str) -> Option<Declaration>;
    fn dependencies(&self, name: &str) -> Option<Dependencies>;
    /// What the library is about, the largest topics first. Empty when that is not known.
    fn topics(&self, _limit: usize) -> Vec<Topic> {
        Vec::new()
    }
    /// Lines of a file of this library, from 1, both ends included. Nothing outside of it.
    fn source(&self, path: &str, first: usize, last: usize) -> Option<String>;
}

/// What to say about a name that the library does not have. People often leave out the
/// namespace, or write another one.
pub fn not_here(library: &dyn Library, name: &str) -> String {
    let mut text = format!("{name} is not in this library.");
    let similar: Vec<String> = library
        .search(name.rsplit('.').next().unwrap_or(name), 3)
        .into_iter()
        .map(|found| found.name)
        .collect();
    if !similar.is_empty() {
        text.push_str(&format!(" Similar names: {}.", similar.join(", ")));
    }
    text
}

/// Names that the library has, for the unknown ones in what Lean says. A model often nearly
/// remembers a name, and searching for it costs a small one a whole turn.
pub(crate) fn hints(library: &dyn Library, said: &str) -> String {
    let mut asked: Vec<&str> = Vec::new();
    for rest in said.split("nknown ").skip(1) {
        let mut quoted = rest.split('`');
        let what = quoted.next().unwrap_or_default();
        if let Some(name) = quoted.next()
            && (what.starts_with("identifier") || what.starts_with("constant"))
            && !asked.contains(&name)
        {
            asked.push(name);
        }
    }
    let mut text = String::new();
    for name in asked.into_iter().take(3) {
        let similar: Vec<String> = library
            .search(name, 4)
            .into_iter()
            .map(|found| found.name)
            .collect();
        if !similar.is_empty() {
            text += &format!(
                "There is no `{name}`. The library has {}.\n",
                similar.join(", ")
            );
        }
    }
    text
}

/// The Lean files of a folder, read as text. Names, kinds and places are close to right;
/// what Lean makes of them is not known (`GM-IDX-2`).
#[derive(Debug)]
pub struct Folder {
    origin: Origin,
    files: BTreeMap<String, String>,
    declarations: BTreeMap<String, Declaration>,
}

/// Enough for a project. A whole pilot needs `gm_index`.
const MOST_FILES: usize = 20_000;
const KINDS: [&str; 10] = [
    "theorem",
    "lemma",
    "def",
    "abbrev",
    "structure",
    "inductive",
    "class",
    "instance",
    "axiom",
    "opaque",
];
const LONGEST_STATEMENT: usize = 1_500;

impl Folder {
    pub fn read(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let mut paths = Vec::new();
        collect(&root, &mut paths)?;
        if paths.len() > MOST_FILES {
            return Err(io::Error::other(format!(
                "{} has more than {MOST_FILES} Lean files",
                root.display()
            )));
        }
        let mut files = BTreeMap::new();
        for path in paths {
            let Ok(relative) = path.strip_prefix(&root) else {
                continue;
            };
            let relative = relative.to_string_lossy().replace('\\', "/");
            files.insert(
                relative,
                String::from_utf8_lossy(&std::fs::read(&path)?).into_owned(),
            );
        }
        let name = root
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Ok(Self::from_files(
            Origin {
                repository: name,
                revision: None,
            },
            files,
        ))
    }

    pub fn from_files(origin: Origin, files: BTreeMap<String, String>) -> Self {
        let declarations = files
            .iter()
            .flat_map(|(path, source)| scan(path, source))
            .map(|declaration| (declaration.name.clone(), declaration))
            .collect();
        Self {
            origin,
            files,
            declarations,
        }
    }

    pub fn declarations(&self) -> impl Iterator<Item = &Declaration> {
        self.declarations.values()
    }
}

fn collect(folder: &Path, paths: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        // A link could lead out of the folder.
        let kind = entry.file_type()?;
        let hidden = entry.file_name().to_string_lossy().starts_with('.');
        if kind.is_dir() && !hidden {
            collect(&entry.path(), paths)?;
        } else if kind.is_file()
            && entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "lean")
        {
            paths.push(entry.path());
        }
    }
    Ok(())
}

/// The declarations of a file, as far as its text shows them.
pub fn scan(path: &str, source: &str) -> Vec<Declaration> {
    let code = code_only(source);
    let module = path.trim_end_matches(".lean").replace('/', ".");
    let mut scopes: Vec<Option<String>> = Vec::new();
    let mut found = Vec::new();
    let mut at = 0;
    for (index, line) in code.split('\n').enumerate() {
        let start = at;
        at += line.len() + 1;
        let mut words = line.split_whitespace();
        let mut word = words.next();
        // `@[simp] private theorem` is still a theorem.
        while let Some(text) = word {
            let modifier = text.starts_with("@[")
                || text.ends_with(']')
                || matches!(
                    text,
                    "private"
                        | "protected"
                        | "noncomputable"
                        | "public"
                        | "partial"
                        | "unsafe"
                        | "scoped"
                        | "local"
                );
            if !modifier {
                break;
            }
            word = words.next();
        }
        match word {
            Some("namespace") => scopes.push(words.next().map(str::to_owned)),
            Some("section") => scopes.push(None),
            Some("end") => {
                scopes.pop();
            }
            Some(kind) if KINDS.contains(&kind) => {
                let Some(name) = words.next() else { continue };
                let name: String = name
                    .chars()
                    .take_while(|&character| is_name_character(character))
                    .collect();
                if name.is_empty() {
                    continue;
                }
                let prefix: Vec<&str> = scopes.iter().flatten().map(String::as_str).collect();
                let full = match name.strip_prefix("_root_.") {
                    Some(root) => root.to_owned(),
                    None if prefix.is_empty() => name.clone(),
                    None => format!("{}.{name}", prefix.join(".")),
                };
                let begin = start + line.find(&name).unwrap_or(0);
                found.push(Declaration {
                    name: full,
                    kind: kind.to_owned(),
                    module: module.clone(),
                    path: path.to_owned(),
                    line: index + 1,
                    statement: source[begin..statement_end(&code, begin)].trim().to_owned(),
                    doc: doc_before(&source[..start]),
                    status: Status::Claimed,
                });
            }
            _ => {}
        }
    }
    found
}

/// Where the statement that starts at `begin` ends: before `:=`, `where`, a `|` that starts
/// a line, or an empty line.
fn statement_end(code: &str, begin: usize) -> usize {
    let text = &code[begin..];
    let mut end = text.len().min(LONGEST_STATEMENT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let mut depth = 0_i32;
    for (at, character) in text[..end].char_indices() {
        match character {
            '(' | '[' | '{' | '⟨' => depth += 1,
            ')' | ']' | '}' | '⟩' => depth -= 1,
            ':' if depth == 0 && text[at..].starts_with(":=") => return begin + at,
            '\n' if depth == 0 => {
                let next = text[at + 1..].trim_start_matches(' ');
                if next.starts_with(['|', '\n']) || next.starts_with("where") || next.is_empty() {
                    return begin + at;
                }
            }
            'w' if depth == 0 && text[at..].starts_with("where\n") => return begin + at,
            _ => {}
        }
    }
    begin + end
}

fn doc_before(source: &str) -> Option<String> {
    let before = source.trim_end();
    // Attributes may stand between the comment and the declaration.
    let before = before
        .rsplit_once('\n')
        .filter(|(_, last)| last.starts_with("@["))
        .map_or(before, |(rest, _)| rest.trim_end());
    let inner = before.strip_suffix("-/")?;
    let start = inner.rfind("/-")?;
    inner[start..]
        .strip_prefix("/--")
        .map(|doc| doc.trim().to_owned())
}

impl Library for Folder {
    fn origin(&self) -> Origin {
        self.origin.clone()
    }

    fn search(&self, text: &str, limit: usize) -> Vec<Declaration> {
        let wanted: BTreeSet<String> = text
            .split(|character: char| !is_name_character(character))
            .filter(|word| word.chars().count() > 1)
            .map(str::to_lowercase)
            .collect();
        let mut ranked: Vec<(usize, &Declaration)> = self
            .declarations
            .values()
            .filter_map(|declaration| {
                let name = declaration.name.to_lowercase();
                let doc = declaration
                    .doc
                    .as_deref()
                    .unwrap_or_default()
                    .to_lowercase();
                let statement = declaration.statement.to_lowercase();
                let score: usize = wanted
                    .iter()
                    .map(|word| {
                        10 * usize::from(name == *word || name.ends_with(&format!(".{word}")))
                            + 4 * usize::from(name.contains(word.as_str()))
                            + 2 * usize::from(doc.contains(word.as_str()))
                            + usize::from(statement.contains(word.as_str()))
                    })
                    .sum();
                (score > 0).then_some((score, declaration))
            })
            .collect();
        ranked.sort_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.name.cmp(&right.name)));
        ranked
            .into_iter()
            .take(limit)
            .map(|(_, declaration)| declaration.clone())
            .collect()
    }

    fn declaration(&self, name: &str) -> Option<Declaration> {
        self.declarations.get(name).cloned()
    }

    fn dependencies(&self, name: &str) -> Option<Dependencies> {
        let body = |declaration: &Declaration| -> BTreeSet<String> {
            let Some(source) = self.files.get(&declaration.path) else {
                return BTreeSet::new();
            };
            let next = self
                .declarations
                .values()
                .filter(|other| other.path == declaration.path && other.line > declaration.line)
                .map(|other| other.line)
                .min()
                .unwrap_or(usize::MAX);
            let text: Vec<&str> = source
                .lines()
                .skip(declaration.line - 1)
                .take(next - declaration.line)
                .collect();
            words(&text.join("\n"))
                .into_iter()
                .map(|(_, word)| word)
                .collect()
        };
        let declaration = self.declarations.get(name)?;
        let scope = name.rsplit_once('.').map_or("", |(scope, _)| scope);
        let uses = body(declaration)
            .into_iter()
            .filter_map(|word| {
                [word.clone(), format!("{scope}.{word}")]
                    .into_iter()
                    .find(|name| self.declarations.contains_key(name))
            })
            .filter(|found| found != name)
            .collect();
        let short = name.rsplit('.').next().unwrap_or(name);
        let used_by = self
            .declarations
            .values()
            .filter(|other| other.name != name)
            .filter(|other| body(other).iter().any(|word| word == name || word == short))
            .map(|other| other.name.clone())
            .collect();
        Some(Dependencies {
            uses,
            used_by,
            exact: false,
        })
    }

    fn source(&self, path: &str, first: usize, last: usize) -> Option<String> {
        let lines: Vec<&str> = self.files.get(path)?.lines().collect();
        let last = last.min(lines.len());
        (first >= 1 && first <= last).then(|| lines[first - 1..last].join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOURCE: &str = "\
namespace Shop
/-- Twice a number. -/
@[simp]
def double (n : Nat) : Nat := n + n

-- theorem ghost : False
/-- Doubling is multiplying by two. -/
theorem double_eq (n : Nat) :
    double n = 2 * n := by
  unfold double; omega
section
private theorem _root_.top : True := trivial
end
end Shop
theorem last : Shop.double 1 = 2 := Shop.double_eq 1
";

    fn folder() -> Folder {
        Folder::from_files(
            Origin::default(),
            BTreeMap::from([("Shop/Basic.lean".into(), SOURCE.into())]),
        )
    }

    #[test]
    fn declarations_get_their_full_names() {
        let folder = folder();
        let names: Vec<&str> = folder
            .declarations()
            .map(|declaration| declaration.name.as_str())
            .collect();
        assert_eq!(names, ["Shop.double", "Shop.double_eq", "last", "top"]);
        let found = folder.declaration("Shop.double_eq").unwrap();
        assert_eq!((found.line, found.module.as_str()), (8, "Shop.Basic"));
        assert_eq!(
            found.statement,
            "double_eq (n : Nat) :\n    double n = 2 * n"
        );
        assert_eq!(
            found.doc.as_deref(),
            Some("Doubling is multiplying by two.")
        );
        assert_eq!(
            folder.declaration("Shop.double").unwrap().doc.as_deref(),
            Some("Twice a number.")
        );
    }

    #[test]
    fn unknown_names_bring_similar_ones() {
        let said = "unknown identifier `Shop.doubleEq`\nUnknown constant `zzz`\nunknown option `x`";
        let hints = hints(&folder(), &said.replace("doubleEq", "double"));
        assert!(hints.contains("double_eq"), "{hints}");
        assert!(!hints.contains("zzz") && !hints.contains('x'), "{hints}");
    }

    #[test]
    fn search_dependencies_and_lines() {
        let folder = folder();
        assert_eq!(
            folder.search("multiplying by two", 1)[0].name,
            "Shop.double_eq"
        );
        let dependencies = folder.dependencies("Shop.double_eq").unwrap();
        assert_eq!(dependencies.uses, ["Shop.double"]);
        assert_eq!(dependencies.used_by, ["last"]);
        assert_eq!(
            folder.source("Shop/Basic.lean", 1, 1).as_deref(),
            Some("namespace Shop")
        );
        assert_eq!(folder.source("../secret", 1, 1), None);
    }
}

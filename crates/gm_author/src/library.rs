//! From an indexed library to a scene.

use std::collections::{HashMap, HashSet};

use gm_index::{Declaration, Library, Uses};
use gm_scene::{Scene, Status};

use crate::proof::{Dependencies, Dependency, proof};
use crate::recursion::{Trace, recursion};
use crate::statement::{is_theorem, last_part, statement};
use crate::storyboard::scene;
use crate::{AuthorError, Language, Picture, Subject};

/// Where a library comes from, as the registry of repositories says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Provenance {
    pub repo: Option<String>,
    pub rev: Option<String>,
    pub toolchain: Option<String>,
    /// From the repository's folder to the library's, such as `lean`. Empty if they are the
    /// same.
    pub folder: String,
}

const MOST_ITEMS: usize = 16;
const DIRECT: usize = 9;
const LEVELS: usize = 3;

/// The scene of a declaration: `T-proof` for a theorem whose text names others, and
/// `T-statement` for everything else (`GM-AUT-1`).
pub fn declaration_scene(
    library: &Library,
    declaration: &Declaration,
    from: &Provenance,
) -> Result<Scene, AuthorError> {
    let (subject, picture) = declaration_picture(library, declaration, from, None)?;
    scene(&subject, picture)
}

/// The same before it has words, for a storyboard. `wanted` names the template; without it
/// the one that fits is taken.
pub fn declaration_picture(
    library: &Library,
    declaration: &Declaration,
    from: &Provenance,
    wanted: Option<Template>,
) -> Result<(Subject, Picture), AuthorError> {
    let uses = library
        .uses(std::slice::from_ref(declaration))?
        .pop()
        .flatten()
        .ok_or_else(|| AuthorError::Changed(declaration.name.clone()))?;
    let subject = subject(library, declaration, &uses, from);
    let fits = is_theorem(&subject.word) && uses.in_statement.len() + uses.in_value.len() > 0;
    let template = wanted.unwrap_or(if fits {
        Template::Proof
    } else {
        Template::Statement
    });
    let picture = match template {
        Template::Proof => proof(&subject, &dependencies(library, declaration, uses)?)?,
        Template::Statement => statement(&subject)?,
    };
    Ok((subject, picture))
}

/// The templates that need nothing but the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Template {
    Statement,
    Proof,
}

/// The scene of the declaration at a line of a text that belongs to no library. Nothing if
/// there is none.
pub fn text_scene(text: &str, path: &str, line: u32) -> Option<Result<Scene, AuthorError>> {
    let about = text_subject(text, path, line)?;
    Some(statement(&about).and_then(|picture| scene(&about, picture)))
}

/// The scene of the calls that the function at a line of a text made (`T-recursion`).
pub fn calls_scene(
    text: &str,
    path: &str,
    line: u32,
    trace: &Trace,
) -> Option<Result<Scene, AuthorError>> {
    let about = text_subject(text, path, line)?;
    let code = about.source.as_deref()?;
    Some(recursion(&about, code, trace).and_then(|picture| scene(&about, picture)))
}

/// The function at a line of a text, if it uses its own name.
pub fn calls_itself(text: &str, line: u32) -> Option<String> {
    let found = gm_index::declaration_at(text, line)?;
    if found.kind.is_theorem() {
        return None;
    }
    let excerpt = gm_index::excerpt(text, found.line)?;
    let code = without_comments(&excerpt.source);
    let body = code
        .split_whitespace()
        .skip(1)
        .collect::<Vec<_>>()
        .join(" ");
    let name = last_part(&found.name);
    let part_of_name = |c: char| c.is_alphanumeric() || matches!(c, '_' | '\'' | '!' | '?');
    let used = body
        .split(|c: char| !part_of_name(c))
        .filter(|word| *word == name)
        .count();
    // The first use is the one that gives it its name.
    (used > 1).then_some(found.name)
}

/// Code without the comments to the end of a line.
fn without_comments(code: &str) -> String {
    let lines = code.lines();
    lines
        .map(|line| line.split("--").next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

fn text_subject(text: &str, path: &str, line: u32) -> Option<Subject> {
    let found = gm_index::declaration_at(text, line)?;
    let excerpt = gm_index::excerpt(text, found.line)?;
    Some(Subject {
        name: found.name.clone(),
        word: found.kind.word().to_owned(),
        language: Language::Lean,
        module: path.trim_end_matches(".lean").replace('/', "."),
        path: path.to_owned(),
        line: found.line,
        doc: excerpt.doc,
        source: (!found.kind.is_theorem()).then_some(excerpt.source),
        statement: excerpt.statement,
        repo: None,
        rev: None,
        toolchain: None,
        status: Status::Illustration,
        axioms: None,
    })
}

/// What the index knows about a declaration. Its status is at most "claimed by the
/// repository": the index has read text and proved nothing (`GM-IDX-2`).
pub fn subject(
    library: &Library,
    declaration: &Declaration,
    uses: &Uses,
    from: &Provenance,
) -> Subject {
    let path = library.module_path(declaration.module);
    let claimed = declaration.kind.is_theorem() && from.repo.is_some();
    Subject {
        name: declaration.name.clone(),
        word: declaration.kind.word().to_owned(),
        language: Language::Lean,
        module: library.module_name(declaration.module).to_owned(),
        path: if from.folder.is_empty() {
            path.to_owned()
        } else {
            format!("{}/{path}", from.folder)
        },
        line: declaration.line,
        doc: uses.excerpt.doc.clone(),
        statement: uses.excerpt.statement.clone(),
        source: (!declaration.kind.is_theorem()).then(|| uses.excerpt.source.clone()),
        repo: from.repo.clone(),
        rev: from.rev.clone(),
        toolchain: from.toolchain.clone(),
        status: if claimed {
            Status::Claimed
        } else {
            Status::Illustration
        },
        axioms: None,
    }
}

/// Follows names level by level, the direct ones first, until enough are found.
fn dependencies(
    library: &Library,
    declaration: &Declaration,
    uses: Uses,
) -> Result<Dependencies, AuthorError> {
    let place = |found: &Declaration| (found.module, found.line);
    let mut items = vec![(declaration.clone(), Some(uses))];
    let mut numbers = HashMap::from([(place(declaration), 0)]);
    let mut hidden: HashSet<(gm_index::ModuleId, u32)> = HashSet::new();
    let mut links: Vec<Vec<usize>> = Vec::new();
    let mut level = 0..1;
    for depth in 0..LEVELS {
        let room = if depth == 0 { DIRECT + 1 } else { MOST_ITEMS };
        let mut found: Vec<Declaration> = Vec::new();
        for item in level.clone() {
            let mut used = Vec::new();
            if let Some(uses) = &items[item].1 {
                // A theorem that the proof names says more than a word of the statement.
                for target in uses.in_value.iter().chain(&uses.in_statement) {
                    let number = match numbers.get(&place(target)) {
                        Some(number) => *number,
                        None if items.len() + found.len() < room => {
                            let number = items.len() + found.len();
                            numbers.insert(place(target), number);
                            found.push(target.clone());
                            number
                        }
                        None => {
                            hidden.insert(place(target));
                            continue;
                        }
                    };
                    used.push(number);
                }
            }
            links.push(used);
        }
        if found.is_empty() {
            break;
        }
        level = items.len()..items.len() + found.len();
        let uses = library.uses(&found)?;
        items.extend(found.into_iter().zip(uses));
    }
    // The last level is shown without what it uses itself, except for what is there already.
    for (_, uses) in &items[links.len()..] {
        let uses = uses
            .iter()
            .flat_map(|uses| uses.in_value.iter().chain(&uses.in_statement));
        links.push(
            uses.filter_map(|target| numbers.get(&place(target)).copied())
                .collect(),
        );
    }
    Ok(Dependencies {
        items: items
            .into_iter()
            .zip(links)
            .map(|((found, uses), links)| Dependency {
                name: found.name,
                word: found.kind.word().to_owned(),
                doc: uses.and_then(|uses| uses.excerpt.doc),
                uses: links,
            })
            .collect(),
        hidden: hidden.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_function_that_calls_itself() {
        let text = "namespace A\n\ndef fib : Nat → Nat\n  | 0 => 0\n  | n + 2 => fib n + fib (n + 1)\n\ndef twice (n : Nat) := n + n -- twice\n\ntheorem t : fib 0 = fib 0 := rfl\n";
        assert_eq!(calls_itself(text, 4).as_deref(), Some("A.fib"));
        assert_eq!(calls_itself(text, 7), None);
        assert_eq!(calls_itself(text, 9), None);
    }
}

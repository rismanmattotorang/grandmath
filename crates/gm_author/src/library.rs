//! From an indexed library to a scene.

use std::collections::{HashMap, HashSet};

use gm_index::{Declaration, Library, Uses};
use gm_scene::{Scene, Status};

use crate::proof::{Dependencies, Dependency, proof};
use crate::statement::{is_theorem, statement};
use crate::storyboard::scene;
use crate::{AuthorError, Language, Subject};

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
    let uses = library
        .uses(std::slice::from_ref(declaration))?
        .pop()
        .flatten()
        .ok_or_else(|| AuthorError::Changed(declaration.name.clone()))?;
    let subject = subject(library, declaration, &uses, from);
    if is_theorem(&subject.word) && uses.in_statement.len() + uses.in_value.len() > 0 {
        let dependencies = dependencies(library, declaration, uses)?;
        return scene(&subject, proof(&subject, &dependencies)?);
    }
    scene(&subject, statement(&subject)?)
}

/// The scene of the declaration at a line of a text that belongs to no library. Nothing if
/// there is none.
pub fn text_scene(text: &str, path: &str, line: u32) -> Option<Result<Scene, AuthorError>> {
    let scanned = gm_index::scan(text);
    let found = scanned
        .declarations
        .iter()
        .take_while(|found| found.line <= line)
        .last()?;
    let excerpt = gm_index::excerpt(text, found.line)?;
    let about = Subject {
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
    };
    Some(statement(&about).and_then(|picture| scene(&about, picture)))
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

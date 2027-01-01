//! Which declarations of the library a declaration's text names. Found by name and not by
//! Lean: dot notation on a variable, notations and `simp` sets stay unseen, so the result is
//! labelled "from source text" like everything of tier S (`GM-IDX-2`).

use std::collections::{HashMap, HashSet};

use rayon::prelude::*;

use crate::library::{Declaration, Library, ModuleId};
use crate::scan::{self, Excerpt};
use crate::{IndexError, files};

/// A declaration's text and what it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Uses {
    pub excerpt: Excerpt,
    /// Named in the statement, in order of first appearance.
    pub in_statement: Vec<Declaration>,
    /// Named only after the statement: in the proof or the value.
    pub in_value: Vec<Declaration>,
}

/// A name as written, and the full names it could stand for, the most likely first.
struct Written {
    candidates: Vec<String>,
    in_statement: bool,
}

impl Library {
    /// Reads each declaration's text and finds the declarations of this library that it
    /// names. Only modules that it can see through its imports count. Nothing for one whose
    /// file has changed since the index was made.
    pub fn uses(&self, declarations: &[Declaration]) -> Result<Vec<Option<Uses>>, IndexError> {
        // Together by module, so that each file is read and scanned once.
        let mut modules: HashMap<ModuleId, Vec<usize>> = HashMap::new();
        for (at, declaration) in declarations.iter().enumerate() {
            modules.entry(declaration.module).or_default().push(at);
        }
        let modules: Vec<(ModuleId, Vec<usize>)> = modules.into_iter().collect();
        let read = modules
            .par_iter()
            .map(|(module, places)| {
                let text = files::read(self.folder(), self.module_path(*module))?;
                let lines: Vec<u32> = places.iter().map(|at| declarations[*at].line).collect();
                let excerpts = scan::excerpts(&text, &lines);
                let texts = places.iter().zip(excerpts).map(|(at, excerpt)| {
                    let declaration = &declarations[*at];
                    let text = excerpt.map(|excerpt| {
                        let opened = opened_before(&text, declaration.line);
                        let written = written(&declaration.name, &excerpt, &opened);
                        (excerpt, written)
                    });
                    (*at, text)
                });
                Ok(texts.collect())
            })
            .collect::<Result<Vec<Vec<_>>, IndexError>>()?;
        let mut texts: Vec<Option<(Excerpt, Vec<Written>)>> = Vec::new();
        texts.resize_with(declarations.len(), || None);
        for (at, text) in read.into_iter().flatten() {
            texts[at] = text;
        }
        let wanted: HashSet<&str> = texts
            .iter()
            .flatten()
            .flat_map(|(_, written)| written)
            .flat_map(|written| &written.candidates)
            .map(String::as_str)
            .collect();
        let found = self.names.find_all(&wanted);
        // One search through the whole library answers for all; what differs is what each
        // module can see.
        let visible: HashMap<ModuleId, HashSet<ModuleId>> = modules
            .par_iter()
            .map(|(module, _)| (*module, self.closure(*module)))
            .collect();
        let mut result = Vec::with_capacity(texts.len());
        for (declaration, text) in declarations.iter().zip(&texts) {
            let Some((excerpt, written)) = text else {
                result.push(None);
                continue;
            };
            let visible = &visible[&declaration.module];
            let mut uses = Uses {
                excerpt: excerpt.clone(),
                in_statement: Vec::new(),
                in_value: Vec::new(),
            };
            let mut seen = HashSet::new();
            for written in written {
                let hit = written
                    .candidates
                    .iter()
                    .filter_map(|candidate| found.get(candidate.as_str()))
                    .find_map(|places| {
                        places
                            .iter()
                            .map(|at| self.declaration_at(*at))
                            .find(|target| {
                                visible.contains(&target.module)
                                    && (target.module != declaration.module
                                        || target.line < declaration.line)
                            })
                    });
                if let Some(target) = hit
                    && seen.insert((target.module, target.line))
                {
                    if written.in_statement {
                        uses.in_statement.push(target);
                    } else {
                        uses.in_value.push(target);
                    }
                }
            }
            result.push(Some(uses));
        }
        Ok(result)
    }

    /// The module itself and everything it imports, directly or not.
    fn closure(&self, module: ModuleId) -> HashSet<ModuleId> {
        let mut seen = HashSet::from([module]);
        let mut open = vec![module];
        while let Some(module) = open.pop() {
            open.extend(self.imports(module).filter(|import| seen.insert(*import)));
        }
        seen
    }
}

fn written(own: &str, excerpt: &Excerpt, opened: &[String]) -> Vec<Written> {
    let statement = names(&excerpt.statement);
    let all = names(&excerpt.source);
    let mut seen: HashSet<&str> = HashSet::new();
    let mut written = Vec::new();
    for (in_statement, names) in [(true, statement), (false, all)] {
        for name in names {
            // One letter is a variable, and the longest name that ends the own name is the
            // declaration itself.
            if name.chars().count() < 2 || own.ends_with(name) || !seen.insert(name) {
                continue;
            }
            let name = name.strip_prefix("_root_.").unwrap_or(name);
            let mut candidates = Vec::new();
            let mut space = own;
            while let Some(dot) = space.rfind('.') {
                space = &space[..dot];
                candidates.push(format!("{space}.{name}"));
                candidates.extend(opened.iter().map(|open| format!("{space}.{open}.{name}")));
            }
            candidates.extend(opened.iter().map(|open| format!("{open}.{name}")));
            candidates.push(name.to_owned());
            written.push(Written {
                candidates,
                in_statement,
            });
        }
    }
    written
}

/// The identifiers in code, in order, without comments and strings.
fn names(code: &str) -> Vec<&str> {
    let mut names = Vec::new();
    for part in scan::without_comments(code) {
        let inside = |character: char| {
            character.is_alphanumeric() || matches!(character, '_' | '\'' | '!' | '?' | '.')
        };
        names.extend(
            part.split(|character| !inside(character))
                .map(|name| name.trim_matches(|end| matches!(end, '.' | '?' | '!')))
                .filter(|name| {
                    name.chars()
                        .next()
                        .is_some_and(|first| first.is_alphabetic() || first == '_')
                }),
        );
    }
    names
}

/// The namespaces named by `open` above a line. Where a section closes them again is not
/// followed, because a name too many is only tried in vain.
fn opened_before(text: &str, line: u32) -> Vec<String> {
    let mut opened: Vec<String> = Vec::new();
    for line in text.lines().take(line as usize) {
        let Some(rest) = line.trim_start().strip_prefix("open ") else {
            continue;
        };
        for word in rest.split_whitespace() {
            if word == "in" || word.starts_with(['(', '-']) {
                break;
            }
            if word != "scoped" && !opened.iter().any(|known| known == word) {
                opened.push(word.to_owned());
            }
        }
    }
    opened
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_leave_out_comments_strings_and_numbers() {
        let found = names("foo.bar' (x₁ : Nat) /- no -/ \"never\" 12 h.1. -- not");
        assert_eq!(found, ["foo.bar'", "x₁", "Nat", "h.1"]);
    }

    #[test]
    fn open_names_namespaces() {
        let text = "open Nat Foo.Bar\nopen scoped Real\nopen Set (union) in\ntheorem a : b := c";
        assert_eq!(opened_before(text, 4), ["Nat", "Foo.Bar", "Real", "Set"]);
    }
}

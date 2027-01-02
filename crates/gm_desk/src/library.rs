//! The index as the assistant's library.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use gm_ai::library::{Declaration, Dependencies, Folder, Library, Origin};
use gm_author::Provenance;
use gm_index::IndexError;
use gm_scene::Status;

/// Up to this many modules the assistant also searches what documentation and statements
/// say. Beyond it that would mean reading gigabytes for each question.
const READ_IN_FULL: usize = 2_000;
/// How many declarations are read to find out what uses a name in a larger library.
const MOST_READ: usize = 400;

pub struct Indexed {
    pub index: Arc<gm_index::Library>,
    pub from: Provenance,
    /// The whole text of a small library.
    text: Option<Folder>,
}

impl Indexed {
    /// Reads and indexes a folder.
    pub fn read(folder: &Path, from: Provenance) -> Result<Self, IndexError> {
        Ok(Self::new(Arc::new(gm_index::Library::scan(folder)?), from))
    }

    pub fn new(index: Arc<gm_index::Library>, from: Provenance) -> Self {
        let small = index.modules().len() <= READ_IN_FULL;
        let text = small.then(|| {
            let files: BTreeMap<String, String> = index
                .modules()
                .filter_map(|(module, _)| {
                    let path = index.module_path(module);
                    let text = std::fs::read(index.folder().join(path)).ok()?;
                    Some((path.to_owned(), String::from_utf8_lossy(&text).into_owned()))
                })
                .collect();
            Folder::from_files(Origin::default(), files)
        });
        Self { index, from, text }
    }

    /// A declaration of the index by its full name.
    pub fn find(&self, name: &str) -> Option<gm_index::Declaration> {
        self.index.declarations_named(name).into_iter().next()
    }

    /// A path as scenes write it, from the folder of the repository.
    fn outer(&self, path: &str) -> String {
        if self.from.folder.is_empty() {
            path.to_owned()
        } else {
            format!("{}/{path}", self.from.folder)
        }
    }

    fn inner<'a>(&self, path: &'a str) -> &'a str {
        path.strip_prefix(self.from.folder.as_str())
            .and_then(|path| path.strip_prefix('/'))
            .filter(|_| !self.from.folder.is_empty())
            .unwrap_or(path)
    }

    fn described(&self, found: &gm_index::Declaration) -> Option<Declaration> {
        let excerpt = self.index.excerpt(found).ok().flatten()?;
        // The index has read text and proved nothing (GM-IDX-2).
        let claimed = found.kind.is_theorem() && self.from.repo.is_some();
        Some(Declaration {
            name: found.name.clone(),
            kind: found.kind.word().to_owned(),
            module: self.index.module_name(found.module).to_owned(),
            path: self.outer(self.index.module_path(found.module)),
            line: found.line as usize,
            statement: excerpt.statement,
            doc: excerpt.doc,
            status: if claimed {
                Status::Claimed
            } else {
                Status::Illustration
            },
        })
    }
}

impl Library for Indexed {
    fn origin(&self) -> Origin {
        let folder = self.index.folder().file_name();
        let name = folder.map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Origin {
            repository: self.from.repo.clone().unwrap_or(name),
            revision: self.from.rev.clone(),
        }
    }

    fn search(&self, text: &str, limit: usize) -> Vec<Declaration> {
        let mut seen = HashSet::new();
        let mut found = Vec::new();
        let mut keep = |more: Vec<gm_index::Declaration>| {
            for declaration in more {
                if found.len() < limit && seen.insert(declaration.name.clone()) {
                    found.extend(self.described(&declaration));
                }
            }
        };
        // A name that holds every word is the best answer.
        keep(self.index.search(text, limit));
        if let Some(folder) = &self.text {
            let more = folder.search(text, limit);
            keep(more.iter().filter_map(|it| self.find(&it.name)).collect());
        }
        // Otherwise names with the longest words, which say the most.
        let mut words: Vec<&str> = text.split_whitespace().collect();
        words.retain(|word| word.chars().count() > 3);
        words.sort_by_key(|word| std::cmp::Reverse(word.chars().count()));
        for word in words.into_iter().take(3) {
            keep(self.index.search(word, limit.div_ceil(2)));
        }
        found
    }

    fn declaration(&self, name: &str) -> Option<Declaration> {
        self.described(&self.find(name)?)
    }

    fn dependencies(&self, name: &str) -> Option<Dependencies> {
        let declaration = self.find(name)?;
        let named = |uses: gm_index::Uses| -> Vec<String> {
            let all = uses.in_statement.into_iter().chain(uses.in_value);
            all.map(|found| found.name).collect()
        };
        let own = self.index.uses(std::slice::from_ref(&declaration));
        let uses = own.ok()?.pop().flatten().map(named).unwrap_or_default();
        let home = declaration.module;
        let importers = self
            .index
            .modules()
            .map(|(module, _)| module)
            .filter(|module| self.index.imports(*module).any(|import| import == home));
        let near: Vec<gm_index::Declaration> = std::iter::once(home)
            .chain(importers)
            .flat_map(|module| self.index.declarations(module))
            .filter(|other| other.name != declaration.name)
            .take(MOST_READ)
            .collect();
        let used = self.index.uses(&near).unwrap_or_default();
        let used_by = near
            .iter()
            .zip(used)
            .filter(|(_, uses)| {
                let uses = uses.clone().map(named).unwrap_or_default();
                uses.contains(&declaration.name)
            })
            .map(|(other, _)| other.name.clone())
            .collect();
        Some(Dependencies {
            uses,
            used_by,
            exact: false,
        })
    }

    fn source(&self, path: &str, first: usize, last: usize) -> Option<String> {
        // Only files that the index lists, so no path can lead out of the library.
        let module = self.index.module_at(self.inner(path))?;
        let file = self.index.folder().join(self.index.module_path(module));
        let text = String::from_utf8_lossy(&std::fs::read(file).ok()?).into_owned();
        let lines: Vec<&str> = text.lines().collect();
        let last = last.min(lines.len());
        (first >= 1 && first <= last).then(|| lines[first - 1..last].join("\n"))
    }
}

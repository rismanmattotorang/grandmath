//! The index as the assistant's library.

use std::collections::HashSet;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use gm_ai::library::{Declaration, Dependencies, Library, Origin, Topic};
use gm_author::Provenance;
use gm_graph::Graph;
use gm_index::IndexError;
use gm_scene::Status;

/// Up to this many modules the assistant also searches what documentation and statements
/// say, and follows what proofs use. Beyond it that would take minutes before the first
/// answer, so that only names are searched.
const READ_IN_FULL: usize = 2_000;
/// How many declarations are read to find out what uses a name in a larger library.
const MOST_READ: usize = 400;

pub struct Indexed {
    pub index: Arc<gm_index::Library>,
    pub from: Provenance,
    /// What belongs together, made when it is first needed.
    graph: OnceLock<Graph>,
}

impl Indexed {
    /// Reads and indexes a folder.
    pub fn read(folder: &Path, from: Provenance) -> Result<Self, IndexError> {
        Ok(Self::new(Arc::new(gm_index::Library::scan(folder)?), from))
    }

    pub fn new(index: Arc<gm_index::Library>, from: Provenance) -> Self {
        Self {
            index,
            from,
            graph: OnceLock::new(),
        }
    }

    /// The graph of the library. Takes about a second for 30,000 declarations.
    pub fn graph(&self) -> &Graph {
        self.graph.get_or_init(|| {
            let whole = self.index.modules().len() <= READ_IN_FULL;
            let read = whole.then(|| Graph::of(&self.index).ok()).flatten();
            // A file that went away since leaves the names, which are in memory.
            read.unwrap_or_else(|| Graph::of_names(&self.index))
        })
    }

    fn shown(&self, found: &[gm_graph::Found]) -> Vec<gm_index::Declaration> {
        let nodes = found.iter().filter_map(|it| self.graph().node(it.node));
        nodes.map(|node| node.declaration.clone()).collect()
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
        let mut found_so_far = Vec::new();
        let mut keep = |more: Vec<gm_index::Declaration>| {
            for declaration in more {
                if found_so_far.len() < limit && seen.insert(declaration.name.clone()) {
                    found_so_far.extend(self.described(&declaration));
                }
            }
        };
        // Somebody who writes a whole name means it.
        keep(self.index.declarations_named(text.trim()));
        let found = self.graph().search(text, true, limit * 3);
        let found = self.graph().without_copies(text, found);
        // A name that holds every word is a good answer, but there may be hundreds.
        if !text.trim().contains(' ') {
            keep(self.index.search(text, limit.div_ceil(2)));
        }
        keep(self.shown(&found));
        keep(self.index.search(text, limit));
        found_so_far
    }

    fn for_goal(&self, goal: &str, limit: usize) -> Vec<Declaration> {
        // Names that stand in the goal are where its theorems are found.
        let names: Vec<&str> = goal
            .split(|sign: char| !(sign.is_alphanumeric() || "._'".contains(sign)))
            .filter(|name| self.graph().at(name).is_some())
            .collect();
        let found = self.graph().for_goal(goal, &names, None, true, limit * 3);
        let mut found = self.graph().without_copies(goal, found);
        found.truncate(limit);
        let found = self.shown(&found);
        found.iter().filter_map(|it| self.described(it)).collect()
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

    fn topics(&self, limit: usize) -> Vec<Topic> {
        let graph = self.graph();
        let topics = graph.topics(limit, 5).into_iter();
        topics
            .map(|topic| {
                let central = topic.central.iter().filter_map(|at| graph.node(*at));
                Topic {
                    declarations: topic.size,
                    ideas: topic.ideas.into_iter().map(str::to_owned).collect(),
                    central: central.map(|node| node.declaration.name.clone()).collect(),
                }
            })
            .collect()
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

//! What can be shown of a library, whatever its size: all declarations, those near one, or
//! the modules.

use std::collections::HashMap;
use std::sync::Arc;

use gm_index::{Declaration, IndexError, Library, ModuleId};

use crate::{About, Graph, Modules, View, Web};

/// A library with more modules is not read while somebody waits (`GM-KG-5`).
pub const READ_IN_FULL: usize = 2_600;
/// Then these many modules around a declaration are.
const READ_NEAR: usize = 400;

#[derive(Debug)]
pub enum Scope {
    Declarations {
        graph: Box<Graph>,
        /// Whether these are only the ones near one.
        part: bool,
    },
    Modules(Modules),
}

impl Scope {
    /// What is needed for a picture of the library, or of one declaration.
    pub fn of(library: &Arc<Library>, about: Option<&Declaration>) -> Result<Self, IndexError> {
        let part = library.modules().len() > READ_IN_FULL;
        let graph = match about {
            _ if !part => Graph::of(library)?,
            Some(about) => Graph::near(library, about.module, READ_NEAR)?,
            None => return Ok(Self::Modules(Modules::of(library.clone()))),
        };
        // Here and not when the first picture is drawn.
        graph.importance();
        Ok(Self::Declarations {
            graph: Box::new(graph),
            part,
        })
    }

    /// Whether it can show what the whole library rests on.
    pub fn is_whole(&self) -> bool {
        !matches!(self, Self::Declarations { part: true, .. })
    }

    /// The node of a declaration, if it was read.
    pub fn find(&self, about: &Declaration) -> Option<u32> {
        let Self::Declarations { graph, .. } = self else {
            return None;
        };
        let same = |at: &u32| {
            graph
                .node(*at)
                .is_some_and(|node| node.declaration == *about)
        };
        // Several modules may declare one name.
        graph.at(&about.name).filter(same).or_else(|| {
            let all = graph.nodes().iter();
            (0..)
                .zip(all)
                .find_map(|(at, node)| (node.declaration == *about).then_some(at))
        })
    }

    pub fn name(&self, at: u32) -> &str {
        match self {
            Self::Declarations { graph, .. } => graph
                .node(at)
                .map_or("", |node| node.declaration.name.as_str()),
            Self::Modules(modules) => modules.library().module_name(ModuleId(at)),
        }
    }

    /// The declaration of a node, unless the nodes are modules.
    pub fn declaration(&self, at: u32) -> Option<&Declaration> {
        match self {
            Self::Declarations { graph, .. } => graph.node(at).map(|node| &node.declaration),
            Self::Modules(_) => None,
        }
    }

    /// The module of a node, and the line where it begins.
    pub fn place(&self, at: u32) -> Option<(ModuleId, u32)> {
        match self {
            Self::Declarations { graph, .. } => graph
                .node(at)
                .map(|node| (node.declaration.module, node.declaration.line)),
            Self::Modules(modules) => {
                ((at as usize) < modules.web().len()).then_some((ModuleId(at), 1))
            }
        }
    }

    pub fn web(&self) -> &Web {
        match self {
            Self::Declarations { graph, .. } => graph.web(),
            Self::Modules(modules) => modules.web(),
        }
    }

    pub fn view(&self, about: About, most: usize, seen: &HashMap<u32, [i32; 2]>) -> View {
        match self {
            Self::Declarations { graph, .. } => graph.view(about, most, seen),
            Self::Modules(modules) => modules.view(about, most, seen),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_two_with_one_name_the_right_one_is_found() {
        let folder = tempfile::tempdir().unwrap();
        let text = "theorem Num.swap : x := y\ntheorem Num.swap_all : x := Num.swap\n";
        std::fs::write(folder.path().join("A.lean"), text).unwrap();
        std::fs::write(folder.path().join("B.lean"), "theorem Num.swap : z := y\n").unwrap();
        let library = Arc::new(Library::scan(folder.path()).unwrap());
        let scope = Scope::of(&library, None).unwrap();
        assert!(scope.is_whole());
        for declaration in library.declarations_named("Num.swap") {
            let at = scope.find(&declaration).unwrap();
            assert_eq!(scope.declaration(at), Some(&declaration));
            assert_eq!(scope.place(at), Some((declaration.module, 1)));
        }
    }
}

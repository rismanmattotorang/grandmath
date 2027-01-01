//! From declaration to scene (`SPECS.md`, section 7.4). Each template is a function of
//! typed parameters: the same input gives the same bytes (`GM-AUT-2`), and every picture
//! passes the layout check (`GM-AGT-22`).

mod library;
mod listing;
mod look;
mod map;
mod measure;
mod picture;
mod proof;
mod reading;
mod recursion;
mod statement;
mod storyboard;
mod translation;

pub use library::{
    Provenance, Template, calls_itself, calls_scene, declaration_picture, declaration_scene,
    subject, text_scene,
};
pub use look::{Problem, Trouble, check_layout};
pub use map::{Map, Place, clusters, library_map, start};
pub use measure::{formula_size, text_width};
pub use picture::{Moment, Picture};
pub use proof::{Dependencies, Dependency, proof};
pub use reading::{Given, Reading, read};
pub use recursion::{Call, Trace, recursion};
pub use statement::statement;
pub use storyboard::{StoryStep, moments, scene, told};
pub use translation::{Note, Translated, translation};

use gm_scene::{SceneError, Status};

/// What a scene is about. Everything here comes from the host: the index, the extractor
/// and the record of checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Subject {
    /// The full name.
    pub name: String,
    /// The word that introduces it, such as `theorem`.
    pub word: String,
    pub language: Language,
    pub module: String,
    /// The file, below the folder of the repository.
    pub path: String,
    pub line: u32,
    pub doc: Option<String>,
    /// From the keyword to where the value or proof starts.
    pub statement: String,
    /// The whole declaration, for those whose value says what they are. A proof is left out.
    pub source: Option<String>,
    pub repo: Option<String>,
    pub rev: Option<String>,
    pub toolchain: Option<String>,
    pub status: Status,
    pub axioms: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Lean,
    Rust,
}

impl Language {
    fn name(self) -> &'static str {
        match self {
            Self::Lean => "lean",
            Self::Rust => "rust",
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AuthorError {
    #[error("the picture is not a valid scene: {0}")]
    Scene(SceneError),
    #[error(transparent)]
    Index(#[from] gm_index::IndexError),
    #[error("the file of {0} has changed since the index was made")]
    Changed(String),
    #[error("{0} has nothing to show")]
    Empty(&'static str),
    #[error("the picture has no moment called {found:?}; it has {known}")]
    UnknownMoment { found: String, known: String },
    #[error("step {0} comes before the step above it")]
    Order(usize),
}

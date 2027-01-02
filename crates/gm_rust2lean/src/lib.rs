//! From Rust to Lean (`SPECS.md`, section 7.3): Charon reads a crate, and Aeneas writes it
//! as Lean functions. Neither is part of GrandMath. What comes out is trusted, not proved:
//! a theorem about it is a theorem about the translated function (`GM-R2L-3`).

mod concerns;
mod project;
mod scene;
mod tools;

use std::path::PathBuf;

pub use concerns::{Concern, Reason, concerns, concerns_in};
pub use project::{Consent, Item, PROOFS, Project, TRANSLATED, Translation};
pub use scene::translated_scene;
pub use tools::{AENEAS, CHARON, RUST, Tools};

#[derive(Debug, thiserror::Error)]
pub enum TranslateError {
    #[error("{0} is not a Rust package: it has no Cargo.toml")]
    NotAPackage(PathBuf),
    #[error("this is not the package that you allowed to run")]
    NoConsent,
    #[error("Charon and Aeneas are not installed here")]
    NoTools,
    /// `GM-R2L-1`.
    #[error("{program} is version {found:?}, but this GrandMath needs {wanted}")]
    Version {
        program: &'static str,
        found: String,
        wanted: &'static str,
    },
    #[error("there is no version of Charon and Aeneas for this computer")]
    NoRelease,
    #[error("the download is not the file that was expected, so it was not used")]
    Checksum,
    #[error("the download failed: {0}")]
    Download(#[from] reqwest::Error),
    #[error("stopped")]
    Stopped,
    #[error("{program} could not translate this: {said}")]
    Refused { program: &'static str, said: String },
    #[error("{program} could not be started: {source}")]
    Start {
        program: String,
        source: std::io::Error,
    },
    #[error("cannot read or write {path}: {source}")]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("the translation has an unexpected form: {0}")]
    Format(#[from] serde_json::Error),
    #[error("there is no translated function or type at this place")]
    Nothing,
    #[error(transparent)]
    Author(#[from] gm_author::AuthorError),
}

pub(crate) fn at(path: impl Into<PathBuf>) -> impl FnOnce(std::io::Error) -> TranslateError {
    let path = path.into();
    move |source| TranslateError::File { path, source }
}

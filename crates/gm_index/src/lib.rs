//! Tier S of `SPECS.md` section 7.1: what the text of a Lean library says, without
//! building it. Imports are exact. Declarations are found by their form, so results are
//! labelled "from source text" and never prove anything (`GM-IDX-2`).

mod claims;
mod files;
mod library;
mod scan;
mod search;
mod store;
mod uses;

pub use files::source_roots;
pub use library::{Declaration, Library, ModuleId, Statistics};
pub use scan::{Excerpt, Found, Kind, Scanned, declaration_at, excerpt, scan};
pub use uses::Uses;

use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("{0} has no Lean files")]
    Empty(PathBuf),
    #[error("{path} is not an index that this version can read: {problem}")]
    Format {
        path: PathBuf,
        problem: &'static str,
    },
    #[error("the library is too large for an index")]
    TooLarge,
}

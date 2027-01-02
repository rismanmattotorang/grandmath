//! Repositories of mathematics (`SPECS.md`, section 9). The registry names them; the store
//! keeps one verified revision of each. Readers follow a pointer file that is replaced in
//! one step, so a failed or interrupted update leaves the old revision in use
//! (`GM-REPO-1`; modelled by `sync_atomic` in `proofs/GrandMath/Pipeline.lean`).

mod address;
mod git;
mod registry;
mod store;

pub use address::Address;
pub use registry::{Registry, Repository, Track, Trust};
pub use store::{ChangedFile, Found, Store, Updates, inspect};

use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("{url:?} cannot be used: {problem}")]
    Address { url: String, problem: &'static str },
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("the list of repositories in {path} has a mistake: {problem}")]
    Registry { path: PathBuf, problem: String },
    #[error("there is already a repository called {0}")]
    Exists(String),
    #[error("git could not be started: {0}. Install git and try again")]
    NoGit(io::Error),
    #[error("git could not {step}: {message}")]
    Git { step: &'static str, message: String },
    #[error("stopped")]
    Stopped,
    #[error("the new copy is not what was asked for: {0}. The old one stays in use")]
    Verify(String),
    #[error("{0} is attached from your own folder, and GrandMath never changes that")]
    Attached(String),
    #[error("{0} is not a folder")]
    NoFolder(PathBuf),
}

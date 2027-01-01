//! Updates of the desktop app (`SPECS.md`, section 4.4). Nothing here starts by itself: the
//! app asks for the newest release only when the learner chooses that (`GM-UPD-1`).

mod place;
mod release;

pub use place::{Place, Waiting};
pub use release::{Package, Release, newest};

use std::path::{Path, PathBuf};

/// Where the releases of GrandMath are.
pub const RELEASES: &str =
    "https://api.github.com/repos/rismanmattotorang/grandmath/releases/latest";

/// Why an update was not found or not installed. What was installed still is, in every case.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error(
        "This GrandMath was built from its source code or installed by your system, so it cannot update itself."
    )]
    NotAPackage,
    #[error("The newest version could not be looked up. Are you online?\n{0}")]
    Network(#[from] reqwest::Error),
    #[error("There is no release of GrandMath to download yet.")]
    NoRelease,
    #[error("The answer about the newest version could not be understood.")]
    Answer,
    #[error("The release has no download with a checksum for this computer.")]
    NoDownload,
    #[error("The download is damaged, so it was not installed.")]
    Checksum,
    #[error("The download is not a copy of GrandMath, so it was not installed.")]
    Contents,
    #[error("The update was stopped.")]
    Stopped,
    #[error("{}: {source}", path.display())]
    File {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub(crate) fn at(path: impl AsRef<Path>) -> impl FnOnce(std::io::Error) -> UpdateError {
    let path = path.as_ref().to_path_buf();
    move |source| UpdateError::File { path, source }
}

//! Where a repository keeps its Lean toolchain and its compiled libraries.

use std::fmt;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// A folder whose Lean code can be used. Reading it runs none of its code: the library
/// folders are found by convention instead of by asking Lake, which would run the lakefile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The folder of the toolchain, which holds `bin/lean`.
    pub toolchain: PathBuf,
    /// Folders with compiled modules, the project's own first.
    pub libraries: Vec<PathBuf>,
}

#[derive(Debug)]
pub enum ProjectError {
    /// The folder has no `lean-toolchain` file.
    NoToolchainFile(PathBuf),
    /// The toolchain that the project asks for is not on this computer.
    ToolchainMissing(String),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoToolchainFile(root) => {
                write!(formatter, "{} has no lean-toolchain file", root.display())
            }
            Self::ToolchainMissing(name) => {
                write!(formatter, "the Lean toolchain {name} is not installed")
            }
        }
    }
}

impl std::error::Error for ProjectError {}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Manifest {
    packages_dir: Option<PathBuf>,
}

impl Project {
    /// Finds the toolchain that `root` names, and the libraries that have been built there.
    pub fn open(root: &Path) -> Result<Self, ProjectError> {
        let file = root.join("lean-toolchain");
        let name = std::fs::read_to_string(&file)
            .map_err(|_| ProjectError::NoToolchainFile(root.to_path_buf()))?;
        let name = name.trim();
        let toolchain =
            installed(name).ok_or_else(|| ProjectError::ToolchainMissing(name.to_owned()))?;
        Ok(Self {
            toolchain,
            libraries: libraries(root),
        })
    }

    /// A toolchain without a project, for code that needs only Lean's own library.
    pub fn plain(toolchain: impl Into<PathBuf>) -> Self {
        Self {
            toolchain: toolchain.into(),
            libraries: Vec::new(),
        }
    }
}

/// The folder where elan keeps a toolchain, if it is there. Going around elan's own `lean`
/// command keeps it from downloading anything.
fn installed(name: &str) -> Option<PathBuf> {
    let elan = std::env::var_os("ELAN_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
            Some(PathBuf::from(home).join(".elan"))
        })?;
    if name.contains("..") {
        return None;
    }
    let folder = elan
        .join("toolchains")
        .join(name.replace('/', "--").replace(':', "---"));
    let folder = folder.canonicalize().ok()?;
    folder.join("bin").is_dir().then_some(folder)
}

fn libraries(root: &Path) -> Vec<PathBuf> {
    const BUILT: &str = ".lake/build/lib/lean";
    let manifest: Manifest = std::fs::read(root.join("lake-manifest.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let packages = root.join(
        manifest
            .packages_dir
            .unwrap_or_else(|| ".lake/packages".into()),
    );
    let mut packages: Vec<PathBuf> = std::fs::read_dir(packages)
        .map(|entries| entries.flatten().map(|entry| entry.path()).collect())
        .unwrap_or_default();
    packages.sort();
    std::iter::once(root.to_path_buf())
        .chain(packages)
        .filter_map(|package| package.join(BUILT).canonicalize().ok())
        .collect()
}

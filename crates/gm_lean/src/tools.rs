//! Finds Lean for a folder. GrandMath installs nothing by itself: elan would fetch a
//! missing version of more than a gigabyte without asking.

use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Readiness {
    /// The program to run: `lake`.
    Ready(PathBuf),
    NoLean,
    /// elan is here, but not the version that the folder asks for.
    NoVersion(String),
}

impl Readiness {
    /// What the learner can do about it.
    pub fn advice(&self) -> Option<String> {
        match self {
            Self::Ready(_) => None,
            Self::NoLean => Some(
                "Lean is not on this computer. Install it from https://lean-lang.org/install, then open the file again."
                    .into(),
            ),
            Self::NoVersion(version) => Some(format!(
                "This project needs Lean {version}, which is not on this computer. Run this in a terminal, then open the file again: elan toolchain install {version}"
            )),
        }
    }
}

/// The folder with the lakefile that a file or folder belongs to.
pub fn project(inside: &Path) -> Option<&Path> {
    inside.ancestors().find(|folder| has_lakefile(folder))
}

pub(crate) fn has_lakefile(folder: &Path) -> bool {
    folder.join("lakefile.toml").is_file() || folder.join("lakefile.lean").is_file()
}

/// Whether Lean can run for `folder`. `on_path` is the `lake` that a shell would find.
pub fn readiness(folder: &Path, on_path: Option<&Path>, home: &Path) -> Readiness {
    let name = if cfg!(windows) { "lake.exe" } else { "lake" };
    let elan = home.join(".elan");
    let lake = match on_path {
        Some(lake) => lake.to_path_buf(),
        None => elan.join("bin").join(name),
    };
    if !lake.is_file() {
        return Readiness::NoLean;
    }
    // Only elan's `lake` chooses a version. Any other one is the version that it is.
    if !lake.starts_with(&elan) {
        return Readiness::Ready(lake);
    }
    match wanted(folder) {
        Some(version) if !installed(&elan, &version) => Readiness::NoVersion(version),
        _ => Readiness::Ready(lake),
    }
}

/// The version that the nearest `lean-toolchain` file asks for.
fn wanted(folder: &Path) -> Option<String> {
    folder
        .ancestors()
        .find_map(|folder| std::fs::read_to_string(folder.join("lean-toolchain")).ok())
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

/// elan keeps `leanprover/lean4:v4.34.1` in `leanprover--lean4---v4.34.1`.
fn installed(elan: &Path, version: &str) -> bool {
    let full = if version.contains(':') || version.contains('/') {
        version.to_owned()
    } else {
        format!("leanprover/lean4:{version}")
    };
    let folder = full.replace('/', "--").replace(':', "---");
    let toolchains = elan.join("toolchains");
    toolchains.join(folder).exists() || toolchains.join(version).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_version_is_found_before_elan_fetches_it() {
        let home = std::env::temp_dir().join(format!("gm-lean-tools-{}", std::process::id()));
        let folder = home.join("project");
        std::fs::create_dir_all(folder.join("A")).unwrap();
        std::fs::create_dir_all(home.join(".elan/bin")).unwrap();
        assert_eq!(readiness(&folder, None, &home), Readiness::NoLean);

        let name = if cfg!(windows) { "lake.exe" } else { "lake" };
        let lake = home.join(".elan/bin").join(name);
        std::fs::write(&lake, "").unwrap();
        assert_eq!(
            readiness(&folder, None, &home),
            Readiness::Ready(lake.clone())
        );
        std::fs::write(folder.join("lean-toolchain"), "leanprover/lean4:v4.34.1\n").unwrap();
        let inner = folder.join("A");
        let missing = readiness(&inner, Some(&lake), &home);
        assert!(
            missing
                .advice()
                .unwrap()
                .ends_with("install leanprover/lean4:v4.34.1")
        );
        std::fs::create_dir_all(home.join(".elan/toolchains/leanprover--lean4---v4.34.1")).unwrap();
        assert_eq!(
            readiness(&inner, Some(&lake), &home),
            Readiness::Ready(lake)
        );

        assert_eq!(project(&inner), None);
        std::fs::write(folder.join("lakefile.toml"), "").unwrap();
        assert_eq!(project(&inner), Some(&*folder));
        std::fs::remove_dir_all(&home).unwrap();
    }
}

//! Finds the source code that a step points to.

use std::path::{Component, Path, PathBuf};

use gm_scene::{Anchor, Scene};

/// Scenes are untrusted, so an anchor may only name a file below a known folder.
fn is_inside(path: &Path) -> bool {
    path.components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
        && path.file_name().is_some()
}

/// Folders that may hold the file: the open projects, then Lean's own library.
pub fn find(anchor: &Anchor, scene: &Scene, projects: &[PathBuf], home: &Path) -> Option<PathBuf> {
    let path = Path::new(&anchor.path);
    if !is_inside(path) {
        return None;
    }
    let library = scene
        .source
        .toolchain
        .as_deref()
        .and_then(|toolchain| lean_library(toolchain, home));
    projects
        .iter()
        .chain(library.as_ref())
        .map(|folder| folder.join(path))
        .find(|file| file.is_file())
}

/// elan keeps `leanprover/lean4:v4.34.1` in `leanprover--lean4---v4.34.1`.
fn lean_library(toolchain: &str, home: &Path) -> Option<PathBuf> {
    let folder = toolchain.replace('/', "--").replace(':', "---");
    is_inside(Path::new(&folder))
        .then(|| home.join(".elan/toolchains").join(folder).join("src/lean"))
}

/// The row of the anchor, counted from 0. Without a line number this looks for the
/// declaration by name, which is a guess from source text and not Lean's own answer.
pub fn row(anchor: &Anchor, text: &str) -> u32 {
    if let Some(line) = anchor.line {
        return line.saturating_sub(1);
    }
    const KEYWORDS: [&str; 7] = [
        "def",
        "theorem",
        "lemma",
        "structure",
        "inductive",
        "abbrev",
        "instance",
    ];
    let Some(full) = anchor.declaration.as_deref() else {
        return 0;
    };
    let short = full.rsplit('.').next().unwrap_or(full);
    let declares = |line: &str| {
        let mut words = line.split_whitespace();
        words.by_ref().any(|word| KEYWORDS.contains(&word))
            && words
                .next()
                .map(|name| name.trim_end_matches([':', '(', '{', '[']))
                .is_some_and(|name| name == full || name == short)
    };
    text.lines()
        .position(declares)
        .and_then(|row| u32::try_from(row).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor(path: &str, line: Option<u32>, declaration: Option<&str>) -> Anchor {
        Anchor {
            path: path.into(),
            line,
            declaration: declaration.map(Into::into),
        }
    }

    #[test]
    fn finds_a_file_in_the_lean_library_and_nowhere_else() {
        let scene = Scene::from_json(crate::LESSONS[0]).unwrap();
        let home = std::env::temp_dir().join(format!("grandmath-anchor-{}", std::process::id()));
        let library = home.join(".elan/toolchains/leanprover--lean4---v4.34.1/src/lean/Init");
        std::fs::create_dir_all(&library).unwrap();
        std::fs::write(library.join("Gcd.lean"), "").unwrap();
        std::fs::write(home.join("secret"), "").unwrap();

        let found = |path: &str| find(&anchor(path, None, None), &scene, &[], &home);
        assert_eq!(found("Init/Gcd.lean"), Some(library.join("Gcd.lean")));
        assert_eq!(found("Init/Missing.lean"), None);
        assert_eq!(found("../../../../../secret"), None);
        assert_eq!(found(home.join("secret").to_str().unwrap()), None);
        std::fs::remove_dir_all(&home).unwrap();
    }

    #[test]
    fn finds_the_row_of_a_declaration() {
        let text = "theorem gcd_zero : x\n\n@[extern \"gcd\"]\nprotected def gcd (m n : Nat)";
        assert_eq!(row(&anchor("a", None, Some("Nat.gcd")), text), 3);
        assert_eq!(row(&anchor("a", Some(2), Some("Nat.gcd")), text), 1);
        assert_eq!(row(&anchor("a", None, Some("Nat.other")), text), 0);
    }
}

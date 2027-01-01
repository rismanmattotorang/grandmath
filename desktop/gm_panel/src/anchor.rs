//! Finds the source code that a step points to.

use std::path::{Component, Path, PathBuf};

use editor::Editor;
use gm_scene::{Anchor, Scene};
use gpui::{App, Task, WeakEntity, Window};
use workspace::{OpenOptions, OpenVisible, Workspace};

use crate::Catalog;

/// Opens the source code at the anchor. The error is for the learner.
pub(crate) fn open(
    anchor: Anchor,
    scene: &Scene,
    workspace: &WeakEntity<Workspace>,
    window: &mut Window,
    cx: &mut App,
) -> Task<Result<(), String>> {
    // The copy that the scene was made from comes first: its lines are the right ones.
    let catalog = Catalog::global(cx);
    let copy = scene.source.repo.as_deref();
    let copy = copy.and_then(|source| catalog.read(cx).files_of(source));
    let found = workspace.update(cx, |workspace, cx| {
        let open = workspace
            .visible_worktrees(cx)
            .map(|tree| tree.read(cx).abs_path().to_path_buf());
        let projects: Vec<_> = copy.into_iter().chain(open).collect();
        let file = find(&anchor, scene, &projects, paths::home_dir())?;
        // The file is usually outside the project, which should not change.
        let options = OpenOptions {
            visible: Some(OpenVisible::None),
            ..OpenOptions::default()
        };
        Some(workspace.open_abs_path(file, options, window, cx))
    });
    let Ok(Some(opening)) = found else {
        return Task::ready(Err(not_here(&anchor, scene)));
    };
    window.spawn(cx, async move |cx| {
        let item = opening
            .await
            .map_err(|error| format!("The source could not open: {error}"))?;
        cx.update(|window, cx| {
            if let Some(editor) = item.downcast::<Editor>() {
                editor.update(cx, |editor, cx| {
                    let row = row(&anchor, &editor.text(cx));
                    log::debug!("{} opened at line {}", anchor.path, row + 1);
                    editor.go_to_singleton_buffer_point(language::Point::new(row, 0), window, cx);
                });
            }
        })
        .map_err(|error| format!("The source could not open: {error}"))
    })
}

/// How to get a file that is not on this computer.
fn not_here(anchor: &Anchor, scene: &Scene) -> String {
    let path = &anchor.path;
    match (&scene.source.repo, &scene.source.toolchain) {
        (Some(repo), _) => format!("Get {repo} in the Atlas to see {path}."),
        (None, Some(toolchain)) => format!(
            "{path} is not on this computer. It comes with Lean: elan toolchain install {toolchain}"
        ),
        (None, None) => format!("{path} is not in the open project."),
    }
}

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

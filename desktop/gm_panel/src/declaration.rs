//! From a declaration to its scene on a stage.

use std::sync::Arc;

use editor::Editor;
use gm_author::{AuthorError, declaration_scene, text_scene};
use gm_index::{Declaration, declaration_at};
use gm_scene::Scene;
use gpui::{AppContext as _, Context, SharedString, Task, Window};
use language::Point;
use workspace::Workspace;

use crate::catalog::Shelf;
use crate::{Catalog, Opening, Stage};

type Made = Result<Scene, SharedString>;

fn told(result: Result<Scene, AuthorError>) -> Made {
    result.map_err(|error| error.to_string().into())
}

/// Opens the scene of a declaration of a library.
pub fn animate(
    shelf: Arc<Shelf>,
    declaration: Declaration,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let making = cx.background_spawn(async move {
        told(declaration_scene(&shelf.library, &declaration, &shelf.from))
    });
    show(making, Opening::Playing, window, cx);
}

/// Opens the scene of the declaration under the cursor, next to its code.
pub fn animate_at_cursor(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(editor) = workspace.active_item_as::<Editor>(cx) else {
        workspace.show_error(
            "Put the cursor on a theorem or a definition first.".to_owned(),
            cx,
        );
        return;
    };
    let file = editor.update(cx, |editor, cx| editor.target_file_abs_path(cx));
    let ends_with = |end: &str| {
        let extension = file.as_deref().and_then(std::path::Path::extension);
        extension.is_some_and(|found| found == end)
    };
    if ends_with("rs") {
        return crate::rust::translate_at_cursor(workspace, window, cx);
    }
    if file.is_some() && !ends_with("lean") {
        let words = "GrandMath can animate Lean declarations and Rust functions.";
        return workspace.show_error(words.to_owned(), cx);
    }
    let (text, line) = editor.update(cx, |editor, cx| {
        let snapshot = editor.display_snapshot(cx);
        let cursor = editor.selections.newest::<Point>(&snapshot).head();
        (editor.text(cx), cursor.row + 1)
    });
    let catalog = Catalog::global(cx);
    let owner = file
        .as_deref()
        .and_then(|file| catalog.read(cx).owner(file));
    let library = owner.map(|(id, path)| {
        let opening = catalog.update(cx, |catalog, cx| catalog.open(&id, cx));
        (opening, path)
    });
    let path = file
        .as_deref()
        .map(|file| {
            let trees = workspace.visible_worktrees(cx);
            let below = trees
                .filter_map(|tree| file.strip_prefix(tree.read(cx).abs_path()).ok())
                .next();
            let short = below.map(std::path::Path::to_path_buf);
            let name = file.file_name().map(std::path::PathBuf::from);
            short.or(name).unwrap_or_default()
        })
        .map_or_else(
            || "Untitled.lean".to_owned(),
            |path| {
                path.to_string_lossy()
                    .replace(std::path::MAIN_SEPARATOR, "/")
            },
        );
    let making = cx.background_spawn(async move {
        // The library knows what the declaration builds on. Without one, the text is used.
        if let Some((opening, module)) = library
            && let Ok(shelf) = opening.await
            && let Some(module) = shelf.library.module_at(&module)
        {
            let wanted = declaration_at(&text, line).map(|found| found.name);
            let found = wanted.and_then(|name| shelf.library.declaration(&name, module));
            if let Some(found) = found
                && let Ok(scene) = declaration_scene(&shelf.library, &found, &shelf.from)
            {
                return Ok(scene);
            }
        }
        text_scene(&text, &path, line).map_or_else(
            || Err("There is no theorem or definition in this file.".into()),
            told,
        )
    });
    show(making, Opening::Beside, window, cx);
}

fn show(making: Task<Made>, how: Opening, window: &mut Window, cx: &mut Context<Workspace>) {
    cx.spawn_in(window, async move |this, cx| {
        let made = making.await;
        this.update_in(cx, |workspace, window, cx| match made {
            Ok(scene) => {
                log::debug!("{} is a scene with {} steps", scene.id, scene.steps.len());
                Stage::open(workspace, Arc::new(scene), how, window, cx);
            }
            Err(problem) => workspace.show_error(problem.to_string(), cx),
        })
        .ok();
    })
    .detach();
}

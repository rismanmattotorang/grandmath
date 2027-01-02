//! GrandMath's panels and tabs for the Zed workspace.

mod anchor;
mod assistant;
mod atlas;
mod catalog;
mod changes;
mod declaration;
mod device;
mod exercise;
mod graph;
pub mod lean;
mod learner;
mod library;
mod map;
mod playhead;
mod reach;
mod rust;
mod stage;
mod study;
mod update;
mod web_stage;

pub use assistant::{Assistant, serve_model};
pub use atlas::Atlas;
pub use catalog::Catalog;
pub use graph::GraphView;
pub use map::MapView;
pub use stage::{Opening, Stage};

use std::sync::Arc;

use gm_scene::Scene;
use gpui::{App, Context, KeyBinding, Window, actions};
use workspace::Workspace;

actions!(
    grandmath,
    [
        /// Shows or hides the Atlas.
        ToggleAtlas,
        /// Opens the first lesson.
        OpenStage,
        /// Animates the declaration under the cursor.
        AnimateDeclaration,
        /// Shows what belongs to the declaration under the cursor, as a graph.
        ShowConnections,
        /// Adds a repository by its address.
        AddRepository,
        /// Uses a folder of yours as a library. It is only read.
        AttachFolder,
        /// Shows or hides the Lens.
        ToggleLens,
        /// Shows or hides the assistant.
        ToggleAssistant,
        /// Builds the files that this Lean file imports, after a question.
        BuildImports,
        /// Translates the Rust function under the cursor to Lean, and animates both.
        RustToLean,
        /// Plays or pauses the scene.
        TogglePlay,
        /// Goes to the next step of the scene.
        StepForward,
        /// Goes to the start of this step, or to the step before.
        StepBack,
        /// Opens the source code that this step is about.
        OpenSource,
        /// Looks for a newer GrandMath, and installs it after a question.
        CheckForUpdates,
        /// Shows the scene in the web stage, which also draws surfaces.
        OpenWebStage,
    ]
);

/// The scenes that ship with GrandMath, the first one for the start.
pub(crate) const LESSONS: [&[u8]; 2] = [
    include_bytes!("../../../spec/examples/euclid-gcd.scene.json"),
    include_bytes!("../../../spec/examples/riemann-squeeze.scene.json"),
];

/// Registers GrandMath's actions with every workspace that opens.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, cx| {
        reach::register(workspace, cx);
        workspace.register_action(|workspace, _: &ToggleAtlas, window, cx| {
            workspace.toggle_panel_focus::<Atlas>(window, cx);
        });
        workspace.register_action(|workspace, _: &OpenStage, window, cx| {
            open_first_scene(workspace, window, cx);
        });
        workspace.register_action(|workspace, _: &ToggleLens, window, cx| {
            workspace.toggle_panel_focus::<lean::Lens>(window, cx);
        });
        workspace.register_action(|workspace, _: &ToggleAssistant, window, cx| {
            workspace.toggle_panel_focus::<Assistant>(window, cx);
        });
        workspace.register_action(|workspace, _: &BuildImports, window, cx| {
            if let Some(lens) = workspace.panel::<lean::Lens>(cx) {
                // The Lens reads the workspace, which is busy until this action ends.
                window.defer(cx, move |window, cx| {
                    lens.update(cx, |lens, cx| lens.build_imports(window, cx));
                });
            }
        });
        workspace.register_action(|workspace, _: &AnimateDeclaration, window, cx| {
            declaration::animate_at_cursor(workspace, window, cx);
        });
        workspace.register_action(|workspace, _: &ShowConnections, window, cx| {
            graph::open_at_cursor(workspace, window, cx);
        });
        workspace.register_action(|workspace, _: &RustToLean, window, cx| {
            rust::translate_at_cursor(workspace, window, cx);
        });
        workspace.register_action(|workspace, _: &CheckForUpdates, window, cx| {
            update::check(workspace, window, cx);
        });
        workspace.register_action(|workspace, _: &AddRepository, window, cx| {
            if let Some(atlas) = workspace.focus_panel::<Atlas>(window, cx) {
                atlas.update(cx, |atlas, cx| atlas.ask_for_address(window, cx));
            }
        });
        workspace.register_action(|workspace, _: &AttachFolder, window, cx| {
            atlas::ask_for_folder(workspace, window, cx);
        });
    })
    .detach();
    update::tidy(cx);
    device::prepare(cx);
    reach::bind_keys(cx);
    atlas::bind_keys(cx);
    stage::bind_keys(cx);
    map::bind_keys(cx);
    graph::bind_keys(cx);
    let animate = if cfg!(target_os = "macos") {
        "cmd-alt-a"
    } else {
        "ctrl-alt-a"
    };
    let connections = if cfg!(target_os = "macos") {
        "cmd-alt-g"
    } else {
        "ctrl-alt-g"
    };
    cx.bind_keys([
        KeyBinding::new(animate, AnimateDeclaration, Some("Editor")),
        KeyBinding::new(connections, ShowConnections, Some("Editor")),
    ]);
}

/// Opens the first lesson.
pub fn open_first_scene(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match Scene::from_json(LESSONS[0]) {
        Ok(scene) => Stage::open(workspace, Arc::new(scene), Opening::Still, window, cx),
        Err(error) => workspace.show_error(error.to_string(), cx),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lesson_can_be_drawn_in_full() {
        for lesson in LESSONS {
            let scene = Arc::new(Scene::from_json(lesson).unwrap());
            let drawing = gm_native::Drawing::new(scene.clone());
            assert!(drawing.not_drawn().is_empty(), "{}", scene.id);
        }
    }
}

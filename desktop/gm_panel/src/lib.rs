//! GrandMath's panels and tabs for the Zed workspace.

mod anchor;
mod atlas;
mod playhead;
mod stage;

pub use atlas::Atlas;
pub use stage::Stage;

use std::sync::Arc;

use gm_scene::Scene;
use gpui::{App, Context, Window, actions};
use workspace::Workspace;

actions!(
    grandmath,
    [
        /// Shows or hides the Atlas.
        ToggleAtlas,
        /// Opens the first lesson.
        OpenStage,
        /// Plays or pauses the scene.
        TogglePlay,
        /// Goes to the next step of the scene.
        StepForward,
        /// Goes to the start of this step, or to the step before.
        StepBack,
        /// Opens the source code that this step is about.
        OpenSource,
    ]
);

/// The scenes that ship with GrandMath, the first one for the start.
pub(crate) const LESSONS: [&[u8]; 2] = [
    include_bytes!("../../../spec/examples/euclid-gcd.scene.json"),
    include_bytes!("../../../spec/examples/riemann-squeeze.scene.json"),
];

/// Registers GrandMath's actions with every workspace that opens.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace.register_action(|workspace, _: &ToggleAtlas, window, cx| {
            workspace.toggle_panel_focus::<Atlas>(window, cx);
        });
        workspace.register_action(|workspace, _: &OpenStage, window, cx| {
            open_first_scene(workspace, window, cx);
        });
    })
    .detach();
    stage::bind_keys(cx);
}

/// Opens the first lesson.
pub fn open_first_scene(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match Scene::from_json(LESSONS[0]) {
        Ok(scene) => Stage::open(workspace, Arc::new(scene), false, window, cx),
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

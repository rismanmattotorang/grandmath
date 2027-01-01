//! GrandMath's panels and tabs for the Zed workspace.

mod atlas;

pub use atlas::Atlas;

use gpui::{App, actions};
use workspace::Workspace;

actions!(
    grandmath,
    [
        /// Shows or hides the Atlas.
        ToggleAtlas,
    ]
);

/// Registers GrandMath's actions with every workspace that opens.
pub fn init(cx: &mut App) {
    cx.observe_new(|workspace: &mut Workspace, _, _| {
        workspace.register_action(|workspace, _: &ToggleAtlas, window, cx| {
            workspace.toggle_panel_focus::<Atlas>(window, cx);
        });
    })
    .detach();
}

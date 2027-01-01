//! The Atlas: where a learner finds something to look at. For now it holds the one scene
//! that ships with GrandMath; repositories and topics arrive in phase 2.

use gm_scene::{Scene, SceneError};
use gpui::{
    Action, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels, Render,
    Window, px,
};
use ui::{Divider, prelude::*};
use workspace::dock::{DockPosition, Panel, PanelEvent};

use crate::{EUCLID, OpenStage, ToggleAtlas};

pub struct Atlas {
    focus_handle: FocusHandle,
    position: DockPosition,
    scene: Result<Scene, SceneError>,
}

impl Atlas {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            position: DockPosition::Left,
            scene: Scene::from_json(EUCLID),
        }
    }
}

impl Focusable for Atlas {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<PanelEvent> for Atlas {}

impl Panel for Atlas {
    fn persistent_name() -> &'static str {
        "Atlas"
    }

    fn panel_key() -> &'static str {
        "GrandMathAtlas"
    }

    fn position(&self, _: &Window, _: &App) -> DockPosition {
        self.position
    }

    fn position_is_valid(&self, position: DockPosition) -> bool {
        matches!(position, DockPosition::Left | DockPosition::Right)
    }

    fn set_position(&mut self, position: DockPosition, _: &mut Window, cx: &mut Context<Self>) {
        self.position = position;
        cx.notify();
    }

    fn default_size(&self, _: &Window, _: &App) -> Pixels {
        px(300.)
    }

    fn icon(&self, _: &Window, _: &App) -> Option<IconName> {
        Some(IconName::Book)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some("Atlas")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(ToggleAtlas)
    }

    fn starts_open(&self, _: &Window, _: &App) -> bool {
        true
    }

    fn activation_priority(&self) -> u32 {
        // Zed's panels use small numbers, and two panels may not share one.
        100
    }
}

impl Render for Atlas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.scene {
            Ok(scene) => scene_card(scene).into_any_element(),
            Err(error) => Label::new(format!("This scene cannot be shown. {error}"))
                .color(Color::Error)
                .into_any_element(),
        };
        v_flex()
            .id("atlas")
            .track_focus(&self.focus_handle)
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .bg(cx.theme().colors().panel_background)
            .child(Headline::new("Atlas").size(HeadlineSize::Small))
            .child(Divider::horizontal())
            .child(content)
    }
}

fn scene_card(scene: &Scene) -> impl IntoElement {
    v_flex()
        .gap_2()
        .child(Label::new(scene.title.clone()))
        .children(scene.summary.clone().map(|summary| {
            Label::new(summary)
                .color(Color::Muted)
                .size(LabelSize::Small)
        }))
        .child(
            Label::new(scene.source.status.label())
                .color(Color::Accent)
                .size(LabelSize::Small),
        )
        .child(
            h_flex().child(
                Button::new("open-stage", "Play")
                    .style(ButtonStyle::Filled)
                    .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenStage), cx)),
            ),
        )
        .children(scene.steps.iter().enumerate().map(|(index, step)| {
            Label::new(format!("{}. {}", index + 1, step.title)).size(LabelSize::Small)
        }))
}

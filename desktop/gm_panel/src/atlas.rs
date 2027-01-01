//! The Atlas: where a learner finds something to look at. For now it holds the lessons
//! that ship with GrandMath; repositories and topics arrive in phase 2.

use std::sync::Arc;

use gm_scene::{Scene, SceneError};
use gpui::{
    Action, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels, Render,
    WeakEntity, Window, px,
};
use ui::{Divider, prelude::*};
use workspace::Workspace;
use workspace::dock::{DockPosition, Panel, PanelEvent};

use crate::{LESSONS, Stage, ToggleAtlas};

pub struct Atlas {
    focus_handle: FocusHandle,
    position: DockPosition,
    lessons: Vec<Result<Arc<Scene>, SceneError>>,
    workspace: WeakEntity<Workspace>,
}

impl Atlas {
    pub fn new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            position: DockPosition::Left,
            lessons: LESSONS
                .iter()
                .map(|lesson| Scene::from_json(lesson).map(Arc::new))
                .collect(),
            workspace,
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
        let lessons = self
            .lessons
            .iter()
            .enumerate()
            .map(|(index, lesson)| match lesson {
                Ok(scene) => self.lesson(index, scene, cx).into_any_element(),
                Err(error) => Label::new(format!("This scene cannot be shown. {error}"))
                    .color(Color::Error)
                    .into_any_element(),
            });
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
            .children(lessons)
    }
}

impl Atlas {
    fn lesson(&self, index: usize, scene: &Arc<Scene>, cx: &App) -> impl IntoElement {
        let (workspace, opened) = (self.workspace.clone(), scene.clone());
        let colors = cx.theme().colors();
        let length = format!(
            "{} steps, {} s",
            scene.steps.len(),
            scene.duration.div_euclid(1000)
        );
        v_flex()
            .id(("open-lesson", index))
            .p_3()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(colors.border)
            .bg(colors.editor_background)
            .cursor_pointer()
            .hover(|card| card.border_color(colors.border_focused))
            .child(Label::new(scene.title.clone()))
            .children(scene.summary.clone().map(|summary| {
                Label::new(summary)
                    .color(Color::Muted)
                    .size(LabelSize::Small)
            }))
            .child(
                h_flex()
                    .pt_1()
                    .gap_2()
                    .child(
                        Icon::new(IconName::PlayFilled)
                            .size(IconSize::XSmall)
                            .color(Color::Accent),
                    )
                    .child(
                        Label::new(length)
                            .size(LabelSize::Small)
                            .color(Color::Accent),
                    ),
            )
            .child(
                Label::new(scene.source.status.label())
                    .color(Color::Muted)
                    .size(LabelSize::XSmall),
            )
            .on_click(move |_, window, cx| {
                workspace
                    .update(cx, |workspace, cx| {
                        Stage::open(workspace, opened.clone(), true, window, cx);
                    })
                    .ok();
            })
    }
}

//! The Stage: a tab that plays one scene.

use std::sync::Arc;
use std::time::Duration;

use editor::Editor;
use gm_native::{Drawing, Fonts, Palette, paint};
use gm_scene::{Scene, Step};
use gpui::{
    AnyElement, App, Bounds, Context, DispatchPhase, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Render,
    SharedString, Subscription, WeakEntity, Window, canvas, fill, point, px, relative, size,
};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::{IconButtonShape, Tooltip, prelude::*};
use workspace::{Item, OpenOptions, OpenVisible, Workspace, item::ItemEvent};

use crate::playhead::{Playhead, end_of_step, step_back, step_forward};
use crate::study::{self, Changed, Study};
use crate::{Catalog, OpenSource, StepBack, StepForward, TogglePlay, anchor};

const CONTEXT: &str = "GrandMathStage";

/// Below this width the picture stands above the study column instead of beside it.
const BESIDE: Pixels = px(640.);

pub(crate) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("space", TogglePlay, Some(CONTEXT)),
        KeyBinding::new("right", StepForward, Some(CONTEXT)),
        KeyBinding::new("left", StepBack, Some(CONTEXT)),
        KeyBinding::new("enter", OpenSource, Some(CONTEXT)),
    ]);
}

/// Where a scene opens, and whether it starts by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening {
    Still,
    Playing,
    /// Playing, next to the code it is about.
    Beside,
}

pub struct Stage {
    drawing: Arc<Drawing>,
    playhead: Playhead,
    /// The learner is dragging the timeline.
    scrubbing: bool,
    /// The width of the tab when it was last drawn.
    width: Pixels,
    notice: Option<SharedString>,
    /// The sliders, and the topic if the lesson belongs to a path.
    study: Option<(Entity<Study>, Subscription)>,
    workspace: WeakEntity<Workspace>,
    focus_handle: FocusHandle,
}

impl Stage {
    pub fn new(
        scene: Arc<Scene>,
        workspace: WeakEntity<Workspace>,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            playhead: Playhead::new(&scene),
            drawing: Arc::new(Drawing::new(scene)),
            scrubbing: false,
            width: px(f32::MAX),
            notice: None,
            study: None,
            workspace,
            focus_handle: cx.focus_handle(),
        }
    }

    /// Shows `scene`, in the tab it already has if there is one.
    pub fn open(
        workspace: &mut Workspace,
        scene: Arc<Scene>,
        how: Opening,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let open = workspace
            .items_of_type::<Self>(cx)
            .find(|stage| stage.read(cx).scene().id == scene.id);
        let stage = if let Some(stage) = open {
            workspace.activate_item(&stage, true, true, window, cx);
            stage.update(cx, |stage, cx| stage.replace(scene, cx));
            stage
        } else {
            let handle = cx.entity().downgrade();
            let stage = cx.new(|cx| Self::new(scene, handle, cx));
            let pane = if how == Opening::Beside {
                workspace.adjacent_pane(window, cx)
            } else {
                workspace.active_pane().clone()
            };
            let item = Box::new(stage.clone());
            workspace.add_item(pane, item, None, true, true, window, cx);
            stage
        };
        if how != Opening::Still {
            stage.update(cx, |stage, cx| {
                if !stage.playhead.is_playing() {
                    stage.toggle_play(&TogglePlay, window, cx);
                }
            });
        }
    }

    /// Opens a lesson that the learner can change, alone or as a topic of a path.
    pub(crate) fn open_lesson(
        workspace: &mut Workspace,
        subject: study::Subject,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let open = workspace.items_of_type::<Self>(cx).find(|stage| {
            let study = stage.read(cx).study.as_ref();
            study.is_some_and(|(study, _)| study.read(cx).subject() == subject)
        });
        if let Some(stage) = open {
            workspace.activate_item(&stage, true, true, window, cx);
            return;
        }
        let scene = match subject.scene() {
            Ok(scene) => Arc::new(scene),
            Err(error) => return workspace.show_error(error.to_string(), cx),
        };
        log::debug!("the lesson {} opens", scene.id);
        let handle = cx.entity().downgrade();
        let stage = cx.new(|cx| {
            let study = cx.new(|cx| Study::new(subject, handle.clone(), cx));
            let changes = cx.subscribe(&study, |this: &mut Self, _, Changed(scene), cx| {
                this.follow(scene.clone(), cx);
            });
            let mut stage = Self::new(scene, handle, cx);
            stage.study = Some((study, changes));
            stage
        });
        let pane = workspace.active_pane().clone();
        let item = Box::new(stage.clone());
        workspace.add_item(pane, item, None, true, true, window, cx);
        stage.update(cx, |stage, cx| stage.toggle_play(&TogglePlay, window, cx));
    }

    /// The same lesson with another number. Steps keep their times, so the learner stays
    /// where they are and sees what the number does.
    fn follow(&mut self, scene: Arc<Scene>, cx: &mut Context<Self>) {
        // At the start there is no picture yet to compare.
        if self.playhead.tick() == 0 {
            self.seek(scene.duration, cx);
        }
        self.drawing = Arc::new(Drawing::new(scene));
        cx.notify();
    }

    /// The source may have changed since this scene was made.
    fn replace(&mut self, scene: Arc<Scene>, cx: &mut Context<Self>) {
        if *self.scene() != scene {
            self.playhead = Playhead::new(&scene);
            self.drawing = Arc::new(Drawing::new(scene));
            self.notice = None;
            cx.notify();
        }
    }

    fn scene(&self) -> &Arc<Scene> {
        self.drawing.scene()
    }

    fn step(&self) -> Option<&Step> {
        let scene = self.scene();
        scene.steps.get(scene.step_at(self.playhead.tick()))
    }

    fn seek(&mut self, tick: i32, cx: &mut Context<Self>) {
        // With reduced motion a step shows its finished picture at once (GM-A11Y-2).
        let tick = if cx.reduce_motion() {
            end_of_step(self.scene(), tick)
        } else {
            tick
        };
        self.playhead.seek(tick);
        log::debug!("{} is at {}", self.scene().id, self.playhead.tick());
        self.notice = None;
        cx.notify();
    }

    fn toggle_play(&mut self, _: &TogglePlay, _: &mut Window, cx: &mut Context<Self>) {
        if cx.reduce_motion() {
            let at_end = self.playhead.tick() >= self.scene().duration;
            let next = if at_end {
                0
            } else {
                step_forward(self.scene(), self.playhead.tick())
            };
            self.seek(next, cx);
        } else if self.playhead.is_playing() {
            self.playhead.pause();
        } else {
            self.playhead.play(cx.background_executor().now());
        }
        cx.notify();
    }

    fn step_forward(&mut self, _: &StepForward, _: &mut Window, cx: &mut Context<Self>) {
        self.seek(step_forward(self.scene(), self.playhead.tick()), cx);
    }

    fn step_back(&mut self, _: &StepBack, _: &mut Window, cx: &mut Context<Self>) {
        self.seek(step_back(self.scene(), self.playhead.tick()), cx);
    }

    fn open_source(&mut self, _: &OpenSource, window: &mut Window, cx: &mut Context<Self>) {
        let Some(anchor) = self.step().and_then(|step| step.anchor.clone()) else {
            return;
        };
        let scene = self.scene().clone();
        // The copy that the scene was made from comes first: its lines are the right ones.
        let catalog = Catalog::global(cx);
        let copy = scene.source.repo.as_deref();
        let copy = copy.and_then(|source| catalog.read(cx).files_of(source));
        let found = self.workspace.update(cx, |workspace, cx| {
            let open = workspace
                .visible_worktrees(cx)
                .map(|tree| tree.read(cx).abs_path().to_path_buf());
            let projects: Vec<_> = copy.into_iter().chain(open).collect();
            let file = anchor::find(&anchor, &scene, &projects, paths::home_dir())?;
            // The file is usually outside the project, which should not change.
            let options = OpenOptions {
                visible: Some(OpenVisible::None),
                ..OpenOptions::default()
            };
            Some(workspace.open_abs_path(file, options, window, cx))
        });
        let Ok(Some(opening)) = found else {
            self.notice = Some(
                match (&scene.source.repo, &scene.source.toolchain) {
                    (Some(repo), _) => {
                        format!("Get {repo} in the Atlas to see {}.", anchor.path)
                    }
                    (None, Some(toolchain)) => format!(
                        "{} is not on this computer. It comes with Lean: elan toolchain install {toolchain}",
                        anchor.path
                    ),
                    (None, None) => format!("{} is not in the open project.", anchor.path),
                }
                .into(),
            );
            cx.notify();
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let result = match opening.await {
                Ok(item) => cx.update(|window, cx| {
                    if let Some(editor) = item.downcast::<Editor>() {
                        editor.update(cx, |editor, cx| {
                            let row = anchor::row(&anchor, &editor.text(cx));
                            log::debug!("{} opened at line {}", anchor.path, row + 1);
                            editor.go_to_singleton_buffer_point(
                                language::Point::new(row, 0),
                                window,
                                cx,
                            );
                        });
                    }
                }),
                Err(error) => Err(error),
            };
            if let Err(error) = result {
                this.update(cx, |this, cx| {
                    this.notice = Some(format!("The source could not open: {error}").into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn picture(&self, palette: Palette, fonts: Fonts) -> impl IntoElement {
        let drawing = self.drawing.clone();
        let tick = self.playhead.tick();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let frame = drawing.frame(tick);
                let scene = drawing.scene();
                paint(&frame, scene.canvas, &palette, &fonts, bounds, window, cx);
            },
        )
        .size_full()
    }

    fn timeline(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        const HEIGHT: Pixels = px(20.);
        const BAR: Pixels = px(4.);
        let duration = self.scene().duration;
        let share = move |tick: i32| tick as f32 / duration as f32;
        let steps: Vec<f32> = self
            .scene()
            .steps
            .iter()
            .map(|step| share(step.t))
            .collect();
        let position = share(self.playhead.tick());
        let this = cx.entity().downgrade();
        let tick_at = move |x: Pixels, bounds: Bounds<Pixels>| {
            let share = ((x - bounds.left()) / bounds.size.width).clamp(0., 1.);
            (share * duration as f32).round() as i32
        };
        let bar = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let middle = bounds.center().y;
                let strip = |from: f32, to: f32, height: Pixels| {
                    Bounds::new(
                        point(
                            bounds.left() + bounds.size.width * from,
                            middle - height / 2.,
                        ),
                        size(bounds.size.width * (to - from), height),
                    )
                };
                window.paint_quad(fill(strip(0., 1., BAR), palette.muted.opacity(0.35)));
                window.paint_quad(fill(strip(0., position, BAR), palette.teal));
                for step in &steps {
                    let mut mark = strip(*step, *step, px(10.));
                    mark.size.width = px(2.);
                    window.paint_quad(fill(mark, palette.muted));
                }
                let handle = Bounds::centered_at(
                    point(bounds.left() + bounds.size.width * position, middle),
                    size(px(12.), px(12.)),
                );
                window.paint_quad(fill(handle, palette.accent).corner_radii(px(6.)));

                window.on_mouse_event({
                    let this = this.clone();
                    move |event: &gpui::MouseDownEvent, phase, _, cx| {
                        if phase == DispatchPhase::Bubble
                            && event.button == MouseButton::Left
                            && bounds.contains(&event.position)
                        {
                            this.update(cx, |this, cx| {
                                this.scrubbing = true;
                                this.seek(tick_at(event.position.x, bounds), cx);
                            })
                            .ok();
                        }
                    }
                });
                // Always listening, because a quick drag can move before the next frame.
                window.on_mouse_event({
                    let this = this.clone();
                    move |event: &MouseMoveEvent, phase, _, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        this.update(cx, |this, cx| {
                            if this.scrubbing {
                                this.seek(tick_at(event.position.x, bounds), cx);
                            }
                        })
                        .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    this.update(cx, |this, cx| {
                        if this.scrubbing {
                            this.scrubbing = false;
                            cx.notify();
                        }
                    })
                    .ok();
                });
            },
        )
        .size_full();
        div().h(HEIGHT).flex_1().cursor_pointer().child(bar)
    }

    fn controls(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playhead.is_playing();
        let (icon, hint) = if playing {
            (IconName::DebugPause, "Pause")
        } else {
            (IconName::PlayFilled, "Play")
        };
        let button = |id: &'static str, icon| {
            IconButton::new(id, icon)
                .shape(IconButtonShape::Square)
                .icon_size(IconSize::Small)
        };
        h_flex()
            .w_full()
            .gap_2()
            .child(
                button("step-back", IconName::ArrowLeft)
                    .tooltip(Tooltip::text("Step back"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.step_back(&StepBack, window, cx);
                    })),
            )
            .child(
                button("play", icon)
                    .tooltip(Tooltip::text(hint))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.toggle_play(&TogglePlay, window, cx);
                    })),
            )
            .child(
                button("step-forward", IconName::ArrowRight)
                    .tooltip(Tooltip::text("Step forward"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.step_forward(&StepForward, window, cx);
                    })),
            )
            .child(self.timeline(palette, cx))
            .child(
                Label::new(format!(
                    "{} / {}",
                    clock(self.playhead.tick()),
                    clock(self.scene().duration)
                ))
                .size(LabelSize::Small)
                .color(Color::Muted),
            )
    }

    fn explanation(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let step = self.step()?;
        let number = self.scene().step_at(self.playhead.tick()) + 1;
        let count = self.scene().steps.len();
        let anchor = step.anchor.as_ref().map(|anchor| {
            let name = anchor.declaration.as_ref().unwrap_or(&anchor.path);
            Button::new("open-anchor", format!("Open {name}"))
                .style(ButtonStyle::Outlined)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_source(&OpenSource, window, cx);
                }))
        });
        Some(
            v_flex()
                .gap_1()
                // Keeps the picture still when the text changes length.
                .min_h(px(112.))
                .child(
                    Label::new(format!("Step {number} of {count}"))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
                .child(Headline::new(step.title.clone()).size(HeadlineSize::Small))
                .children(step.say.clone().map(Label::new))
                .children(step.ask.as_ref().map(|ask| self.question(ask.clone(), cx)))
                .children(anchor.map(|button| h_flex().child(button)))
                .into_any_element(),
        )
    }
}

impl Stage {
    /// A question stands out, and while playback waits for it the way on is next to it.
    fn question(&self, ask: String, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors();
        h_flex()
            .flex_wrap()
            .gap_3()
            .py_1()
            .pl_3()
            .border_l_2()
            .border_color(colors.border_focused)
            .child(Label::new(ask).color(Color::Accent))
            .when(self.playhead.is_waiting(), |row| {
                row.child(
                    Button::new("show-answer", "Show me")
                        .style(ButtonStyle::Outlined)
                        .start_icon(Icon::new(IconName::PlayFilled).size(IconSize::XSmall))
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.toggle_play(&TogglePlay, window, cx);
                        })),
                )
            })
    }

    /// At the start the picture is empty, so the way to begin is put where it will be.
    fn cover(&self, palette: Palette, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.playhead.is_playing() || self.playhead.tick() > 0 || self.scrubbing {
            return None;
        }
        let colors = cx.theme().colors();
        Some(
            v_flex()
                .id("start")
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .gap_3()
                .cursor_pointer()
                .child(
                    h_flex()
                        .size(px(72.))
                        .justify_center()
                        .rounded_full()
                        .bg(palette.accent)
                        .child(
                            Icon::new(IconName::PlayFilled)
                                .size(IconSize::XLarge)
                                .color(Color::Custom(Palette::light().ink)),
                        ),
                )
                .child(Headline::new(self.scene().title.clone()))
                .children(self.scene().summary.clone().map(|summary| {
                    div()
                        .max_w(px(520.))
                        .text_center()
                        .text_color(colors.text_muted)
                        .child(summary)
                }))
                .child(
                    Label::new("Space plays and pauses. The arrow keys move one step.")
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_play(&TogglePlay, window, cx);
                }))
                .into_any_element(),
        )
    }
}

fn clock(tick: i32) -> String {
    let time = Duration::from_millis(u64::try_from(tick).unwrap_or(0));
    let seconds = time.as_secs();
    format!(
        "{}:{:02}.{}",
        seconds / 60,
        seconds % 60,
        time.subsec_millis() / 100
    )
}

impl Focusable for Stage {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<ItemEvent> for Stage {}

impl Item for Stage {
    type Event = ItemEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        self.scene().title.clone().into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::PlayOutlined))
    }

    fn to_item_events(event: &Self::Event, emit: &mut dyn FnMut(ItemEvent)) {
        emit(*event);
    }
}

impl Render for Stage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let was_playing = self.playhead.is_playing();
        self.playhead.advance(cx.background_executor().now());
        if was_playing && !self.playhead.is_playing() {
            log::debug!("{} stopped at {}", self.scene().id, self.playhead.tick());
        }
        if self.playhead.is_playing() {
            window.request_animation_frame();
        }
        let palette = if cx.theme().appearance().is_light() {
            Palette::light()
        } else {
            Palette::dark()
        };
        let fonts = Fonts {
            interface: window.text_style().font(),
            code: ThemeSettings::get_global(cx).buffer_font.clone(),
        };
        let missing = self.drawing.not_drawn().first().map(|missing| {
            let others = self.drawing.not_drawn().len() - 1;
            let more = if others > 0 {
                format!(" {others} more parts are missing.")
            } else {
                String::new()
            };
            format!("Part of this picture is missing: {}.{more}", missing.reason)
        });
        let player = v_flex()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::toggle_play))
            .on_action(cx.listener(Self::step_forward))
            .on_action(cx.listener(Self::step_back))
            .on_action(cx.listener(Self::open_source))
            .when(self.width >= BESIDE, Styled::h_full)
            .flex_1()
            .min_w_0()
            .min_h_0()
            .p_4()
            .gap_3()
            .bg(palette.paper)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .max_h(relative(1.))
                    .relative()
                    .child(self.picture(palette, fonts))
                    .children(self.cover(palette, cx)),
            )
            .children(missing.map(|text| Label::new(text).color(Color::Warning)))
            .children(
                self.notice
                    .clone()
                    .map(|text| Label::new(text).color(Color::Warning)),
            )
            .child(self.controls(palette, cx))
            .children(self.explanation(cx))
            .child(
                Label::new(self.scene().source.status.label())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            );
        let study = self.study.as_ref().map(|(study, _)| study.clone());
        let narrow = self.width < BESIDE;
        let (this, known) = (cx.entity().downgrade(), self.width);
        let measure = canvas(
            move |bounds, _, cx| {
                if bounds.size.width != known {
                    let width = bounds.size.width;
                    cx.defer(move |cx| {
                        this.update(cx, |this, cx| {
                            this.width = width;
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, _, _, _| {},
        );
        div()
            .size_full()
            .relative()
            .flex()
            .map(|stage| {
                if narrow {
                    stage.flex_col()
                } else {
                    stage.flex_row().items_start()
                }
            })
            .child(measure.absolute().size_full())
            .child(player)
            .children(study.map(|study| {
                let column = div().flex_none().child(study);
                if narrow {
                    column.w_full().h(relative(0.42))
                } else {
                    column.h_full().w(px(320.))
                }
            }))
    }
}

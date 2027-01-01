//! The Stage: a tab that plays one scene.

use std::sync::Arc;
use std::time::Duration;

use gm_native::{Drawing, Fonts, Palette, paint};
use gm_scene::{Scene, Step};
use gpui::{
    AccessibleAction, AnyElement, App, Bounds, Context, DispatchPhase, Entity, EventEmitter,
    FocusHandle, Focusable, IntoElement, KeyBinding, MouseButton, MouseMoveEvent, MouseUpEvent,
    Pixels, Render, Role, SharedString, Subscription, WeakEntity, Window, canvas, fill, point, px,
    relative, size,
};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::{IconButtonShape, prelude::*};
use workspace::{Item, Workspace, item::ItemEvent};

use crate::playhead::{Playhead, end_of_step, step_back, step_forward};
use crate::reach::{self, CONTROLS, Label};
use crate::study::{self, Changed, Study};
use crate::web_stage::{self, Wanted};
use crate::{OpenSource, OpenWebStage, StepBack, StepForward, TogglePlay, anchor};

const CONTEXT: &str = "GrandMathStage";
const WEB_STAGE: &str = if cfg!(any(target_os = "macos", target_os = "windows")) {
    "Open in the web stage"
} else {
    "Open in the browser"
};

/// Below this width the picture stands above the study column instead of beside it.
const BESIDE: Pixels = px(640.);
const TIMELINE: &str = "GrandMathTimeline";

pub(crate) fn bind_keys(cx: &mut App) {
    // On a button these two keys press it.
    let picture = format!("{CONTEXT} && !{CONTROLS}");
    cx.bind_keys([
        KeyBinding::new("space", TogglePlay, Some(&picture)),
        KeyBinding::new("right", StepForward, Some(CONTEXT)),
        KeyBinding::new("left", StepBack, Some(CONTEXT)),
        KeyBinding::new("enter", OpenSource, Some(&picture)),
        // The timeline is not a button, and a mouse that has moved it leaves the focus there.
        KeyBinding::new("space", TogglePlay, Some(TIMELINE)),
        KeyBinding::new("enter", OpenSource, Some(TIMELINE)),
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
    /// All steps are shown as text (GM-A11Y-1).
    transcript: bool,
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
            transcript: false,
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
        let opening = anchor::open(anchor, self.scene(), &self.workspace, window, cx);
        cx.spawn(async move |this, cx| {
            if let Err(why) = opening.await {
                this.update(cx, |this, cx| {
                    this.notice = Some(why.into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Shows this scene in the React stage, which also draws surfaces.
    fn open_web_stage(&mut self, _: &OpenWebStage, window: &mut Window, cx: &mut Context<Self>) {
        self.playhead.pause();
        let study = self.study.as_ref();
        let wanted = Wanted {
            scene: self.scene().clone(),
            subject: study.map(|(study, _)| study.read(cx).subject()),
        };
        // A workspace that is drawing this tab cannot get another one.
        let (this, workspace) = (cx.entity().downgrade(), self.workspace.clone());
        window.defer(cx, move |window, cx| {
            let notice = web_stage::open(&workspace, wanted, window, cx).err();
            this.update(cx, |this, cx| {
                this.notice = notice.map(SharedString::from);
                cx.notify();
            })
            .ok();
        });
    }

    fn picture(&self, palette: Palette, fonts: Fonts) -> impl IntoElement {
        let drawing = self.drawing.clone();
        let tick = self.playhead.tick();
        let drawn = canvas(
            |_, _, _| {},
            move |bounds, _, window, cx| {
                let frame = drawing.frame(tick);
                let scene = drawing.scene();
                paint(&frame, scene.canvas, &palette, &fonts, bounds, window, cx);
            },
        )
        .size_full();
        div()
            .id("picture")
            .role(Role::Image)
            .aria_label(described(self.scene()))
            .size_full()
            .child(drawn)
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
        let (forward, back) = (cx.entity().downgrade(), cx.entity().downgrade());
        let title = self.step().map_or("", |step| step.title.as_str());
        let ring = cx.theme().colors().border_focused;
        div()
            .id("timeline")
            .key_context(TIMELINE)
            .role(Role::Slider)
            .aria_label("Timeline")
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(f64::from(duration))
            .aria_numeric_value(f64::from(self.playhead.tick()))
            .aria_value(format!("{}, {title}", clock(self.playhead.tick())))
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| {
                forward
                    .update(cx, |this, cx| this.step_forward(&StepForward, window, cx))
                    .ok();
            })
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| {
                back.update(cx, |this, cx| this.step_back(&StepBack, window, cx))
                    .ok();
            })
            .tab_index(0)
            .rounded_sm()
            .border_1()
            .border_color(gpui::transparent_black())
            .focus_visible(move |style| style.border_color(ring))
            .h(HEIGHT)
            .flex_1()
            .cursor_pointer()
            .child(bar)
    }

    fn controls(&self, palette: Palette, cx: &mut Context<Self>) -> impl IntoElement {
        let playing = self.playhead.is_playing();
        let (icon, hint) = if playing {
            (IconName::DebugPause, "Pause")
        } else {
            (IconName::PlayFilled, "Play")
        };
        let button = |id: &'static str, icon, name| {
            reach::icon_button(id, icon, name)
                .shape(IconButtonShape::Square)
                .icon_size(IconSize::Small)
        };
        h_flex()
            .key_context(CONTROLS)
            .w_full()
            .gap_2()
            .child(
                button("step-back", IconName::ArrowLeft, "Step back").on_click(cx.listener(
                    |this, _, window, cx| {
                        this.step_back(&StepBack, window, cx);
                    },
                )),
            )
            .child(
                button("play", icon, hint).on_click(cx.listener(|this, _, window, cx| {
                    this.toggle_play(&TogglePlay, window, cx);
                })),
            )
            .child(
                button("step-forward", IconName::ArrowRight, "Step forward").on_click(cx.listener(
                    |this, _, window, cx| {
                        this.step_forward(&StepForward, window, cx);
                    },
                )),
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
            .child(
                button("web-stage", IconName::ArrowUpRight, WEB_STAGE).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.open_web_stage(&OpenWebStage, window, cx);
                    },
                )),
            )
    }

    fn explanation(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let step = self.step()?;
        let number = self.scene().step_at(self.playhead.tick()) + 1;
        let count = self.scene().steps.len();
        let anchor = step.anchor.as_ref().map(|anchor| {
            let name = anchor.declaration.as_ref().unwrap_or(&anchor.path);
            reach::button("open-anchor", format!("Open {name}"))
                .style(ButtonStyle::Outlined)
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_source(&OpenSource, window, cx);
                }))
        });
        let words = [Some(&step.title), step.say.as_ref(), step.ask.as_ref()];
        let words: Vec<&str> = words.into_iter().flatten().map(String::as_str).collect();
        let words = format!("Step {number} of {count}. {}", words.join(". "));
        // While it plays, a screen reader would fall behind.
        let steady = !self.playhead.is_playing() && self.playhead.tick() > 0;
        let drawn = v_flex()
            .key_context(CONTROLS)
            .gap_1()
            // Keeps the picture still when the text changes length.
            .min_h(px(112.))
            .child(
                Label::new(format!("Step {number} of {count}"))
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(reach::headline(step.title.clone(), HeadlineSize::Small))
            .children(step.say.clone().map(Label::new))
            .children(step.ask.as_ref().map(|ask| self.question(ask.clone(), cx)))
            .children(anchor.map(|button| h_flex().child(button)));
        Some(if steady {
            reach::announced("explanation", words, drawn)
        } else {
            div().id("explanation").child(drawn).into_any_element()
        })
    }
}

/// The picture in words: its title, and what the author says about its parts.
fn described(scene: &Scene) -> String {
    let parts = scene.nodes.iter().filter_map(|node| node.alt.as_deref());
    let words: Vec<&str> = std::iter::once(scene.title.as_str()).chain(parts).collect();
    words.join(". ")
}

impl Stage {
    /// Every step as text. Each leads to its place in the picture (`GM-A11Y-1`).
    fn all_steps(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.scene().step_at(self.playhead.tick());
        let steps = self.scene().steps.iter().enumerate().map(|(at, step)| {
            let time = step.t;
            let words = [step.say.as_ref(), step.ask.as_ref()];
            let words: Vec<&str> = words.into_iter().flatten().map(String::as_str).collect();
            let name = format!("Step {}. {}. {}", at + 1, step.title, words.join(" "));
            let color = if at == now {
                Color::Accent
            } else {
                Color::Default
            };
            reach::pressed(("transcript", at), name, cx)
                .p_1()
                .rounded_sm()
                .border_1()
                .border_color(gpui::transparent_black())
                .child(Label::new(format!("{}. {}", at + 1, step.title)).color(color))
                .child(
                    Label::new(words.join(" "))
                        .size(LabelSize::Small)
                        .color(Color::Muted),
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.playhead.pause();
                    this.seek(time, cx);
                }))
        });
        v_flex()
            .id("all-steps")
            .key_context(CONTROLS)
            .max_h(px(220.))
            .overflow_y_scroll()
            .gap_1()
            .children(steps)
    }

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
                    reach::button("show-answer", "Show me")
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
            reach::pressed("start", format!("Play {}", self.scene().title), cx)
                .key_context(CONTROLS)
                .flex()
                .flex_col()
                .absolute()
                .inset_0()
                .items_center()
                .justify_center()
                .gap_3()
                .rounded_md()
                .border_1()
                .border_color(gpui::transparent_black())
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
                .child(reach::headline(
                    self.scene().title.clone(),
                    HeadlineSize::default(),
                ))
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
            .on_action(cx.listener(Self::open_web_stage))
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
            .children(missing.map(|text| {
                h_flex()
                    .key_context(CONTROLS)
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Label::new(text).color(Color::Warning)),
                    )
                    .child(
                        reach::button("whole", "Show all of it")
                            .style(ButtonStyle::Outlined)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_web_stage(&OpenWebStage, window, cx);
                            })),
                    )
            }))
            .children(self.notice.clone().map(|text| {
                let drawn = Label::new(text.clone()).color(Color::Warning);
                reach::announced("notice", text, drawn)
            }))
            .child(self.controls(palette, cx))
            .children(self.explanation(cx))
            .child(
                h_flex()
                    .key_context(CONTROLS)
                    .justify_between()
                    .child(
                        Label::new(self.scene().source.status.label())
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(
                        reach::button(
                            "transcript",
                            if self.transcript {
                                "Hide transcript"
                            } else {
                                "Transcript"
                            },
                        )
                        .label_size(LabelSize::Small)
                        .aria_expanded(self.transcript)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.transcript = !this.transcript;
                            cx.notify();
                        })),
                    ),
            )
            .children(self.transcript.then(|| self.all_steps(cx)));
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

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};
    use serde_json::Value;

    /// A lesson with sliders, a question and an exercise.
    fn open(cx: &mut TestAppContext) -> (Entity<Stage>, &mut VisualTestContext) {
        cx.update(|cx| {
            settings::init(cx);
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            bind_keys(cx);
        });
        let topic = gm_learn::topic("clock").unwrap();
        let subject = study::Subject::of(topic).unwrap();
        let (stage, cx) = cx.add_window_view(|window, cx| {
            let scene = Arc::new(subject.scene().unwrap());
            let mut stage = Stage::new(scene, WeakEntity::new_invalid(), cx);
            let study = cx.new(|cx| Study::new(subject, WeakEntity::new_invalid(), cx));
            let changes = cx.subscribe(&study, |this: &mut Stage, _, Changed(scene), cx| {
                this.follow(scene.clone(), cx);
            });
            stage.study = Some((study, changes));
            stage.focus_handle.focus(window, cx);
            stage
        });
        cx.simulate_accessibility_activation();
        cx.run_until_parked();
        (stage, cx)
    }

    /// Role, name and value of each thing that a screen reader finds.
    fn found(cx: &mut VisualTestContext) -> Vec<(String, String, String)> {
        fn walk(value: &Value, found: &mut Vec<(String, String, String)>) {
            if let Some(aria) = value.get("aria") {
                let word = |name: &str| aria[name].as_str().unwrap_or_default().to_owned();
                found.push((word("role"), word("label"), word("value")));
            }
            match value {
                Value::Object(inner) => inner.values().for_each(|value| walk(value, found)),
                Value::Array(inner) => inner.iter().for_each(|value| walk(value, found)),
                _ => {}
            }
        }
        let text = cx.update(|window, _| window.debug_a11y_tree_json());
        let mut all = Vec::new();
        walk(&serde_json::from_str(&text.unwrap()).unwrap(), &mut all);
        all
    }

    #[gpui::test]
    fn a_screen_reader_finds_every_control_and_the_words(cx: &mut TestAppContext) {
        let (stage, cx) = open(cx);
        let all = found(cx);
        for (role, name, _) in &all {
            let must = ["Button", "Slider", "Image", "Heading"].contains(&role.as_str());
            assert!(!must || !name.is_empty(), "a {role} without a name");
        }
        let named = |role: &str, part: &str| {
            let fits = |one: &&(String, _, _)| one.0 == role;
            all.iter().filter(fits).any(|one| one.1.contains(part))
        };
        let title = stage.read_with(cx, |stage, _| stage.scene().title.clone());
        assert!(named("Image", &title));
        for name in [
            "Play",
            "Step back",
            "Step forward",
            "Transcript",
            "Less",
            "More",
        ] {
            assert!(named("Button", name), "{name} is missing in {all:#?}");
        }
        assert!(named("Slider", "Timeline"));
        // A lesson has sliders besides the timeline, and each says its value.
        let sliders = all.iter().filter(|one| one.0 == "Slider");
        assert!(sliders.clone().count() > 1);
        assert!(sliders.into_iter().all(|one| !one.2.is_empty()));
    }

    #[gpui::test]
    fn the_transcript_has_every_step_and_leads_there(cx: &mut TestAppContext) {
        let (stage, cx) = open(cx);
        stage.update(cx, |stage, cx| {
            stage.transcript = true;
            cx.notify();
        });
        cx.run_until_parked();
        let all = found(cx);
        let steps = stage.read_with(cx, |stage, _| stage.scene().steps.clone());
        for (at, step) in steps.iter().enumerate() {
            let name = format!("Step {}. {}", at + 1, step.title);
            let fits = |one: &(String, String, String)| {
                one.1.starts_with(&name) && step.say.as_ref().is_none_or(|say| one.1.contains(say))
            };
            assert!(all.iter().any(fits), "{name}");
        }
    }

    #[gpui::test]
    fn space_plays_the_picture_but_presses_a_button_that_has_the_keyboard(cx: &mut TestAppContext) {
        let (stage, cx) = open(cx);
        cx.simulate_keystrokes("space");
        assert!(stage.read_with(cx, |stage, _| stage.playhead.is_playing()));
        cx.simulate_keystrokes("space");
        assert!(!stage.read_with(cx, |stage, _| stage.playhead.is_playing()));
        // Back, play, forward: the third control moves one step.
        stage.update(cx, |stage, cx| stage.seek(1, cx));
        cx.run_until_parked();
        for _ in 0..3 {
            cx.update(|window, cx| window.focus_next(cx));
        }
        cx.run_until_parked();
        // A button counts as pressed when the key comes up again.
        let keystroke = gpui::Keystroke::parse("space").unwrap();
        cx.simulate_keystrokes("space");
        cx.simulate_event(gpui::KeyUpEvent { keystroke });
        stage.read_with(cx, |stage, _| {
            assert!(!stage.playhead.is_playing());
            assert_eq!(stage.playhead.tick(), stage.scene().steps[1].t);
        });
    }
}

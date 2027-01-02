//! The map: a tab that shows a library as folders in layers. A click opens a folder.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gm_author::{Map, library_map, start};
use gm_layout::ClusterId;
use gm_native::{Drawing, Fonts, Palette, on_screen, paint};
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding, MouseButton,
    Pixels, Point, Render, SharedString, Task, WeakEntity, Window, canvas, fill, px,
};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::prelude::*;
use workspace::{Item, OpenOptions, OpenVisible, Workspace, item::ItemEvent};

use crate::catalog::Shelf;
use crate::reach::{self, CONTROLS, Label};
use crate::{Opening, Stage, StepBack};

const CONTEXT: &str = "GrandMathMap";
/// A folder opens in this time, whatever the length of its scene.
const OPENS_IN: Duration = Duration::from_millis(700);

pub(crate) fn bind_keys(cx: &mut App) {
    // On a button Enter presses it.
    let picture = format!("{CONTEXT} && !{CONTROLS}");
    cx.bind_keys([
        KeyBinding::new("left", StepBack, Some(CONTEXT)),
        KeyBinding::new("backspace", StepBack, Some(CONTEXT)),
        KeyBinding::new("down", menu::SelectNext, Some(CONTEXT)),
        KeyBinding::new("up", menu::SelectPrevious, Some(CONTEXT)),
        KeyBinding::new("enter", menu::Confirm, Some(&picture)),
        KeyBinding::new("right", menu::Confirm, Some(CONTEXT)),
    ]);
}

pub struct MapView {
    shelf: Arc<Shelf>,
    root: ClusterId,
    shown: Option<(Map, Arc<Drawing>)>,
    opened: Instant,
    /// The box under the mouse, or chosen with the arrow keys.
    hovered: Option<usize>,
    problem: Option<SharedString>,
    drawing: Task<()>,
    workspace: WeakEntity<Workspace>,
    focus_handle: FocusHandle,
}

impl MapView {
    /// Shows the map of a library, in the tab it already has if there is one.
    pub fn open(
        workspace: &mut Workspace,
        shelf: Arc<Shelf>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let open = workspace
            .items_of_type::<Self>(cx)
            .find(|map| Arc::ptr_eq(&map.read(cx).shelf, &shelf));
        if let Some(map) = open {
            workspace.activate_item(&map, true, true, window, cx);
            return;
        }
        let handle = cx.entity().downgrade();
        let map = cx.new(|cx| {
            let root = start(&shelf.clusters);
            let mut map = Self {
                shelf,
                root,
                shown: None,
                opened: Instant::now(),
                hovered: None,
                problem: None,
                drawing: Task::ready(()),
                workspace: handle,
                focus_handle: cx.focus_handle(),
            };
            map.go(root, cx);
            map
        });
        workspace.add_item_to_active_pane(Box::new(map), None, true, window, cx);
    }

    fn go(&mut self, root: ClusterId, cx: &mut Context<Self>) {
        let shelf = self.shelf.clone();
        let making = cx.background_spawn(async move {
            let map = library_map(
                &shelf.title,
                &shelf.library,
                &shelf.clusters,
                root,
                &shelf.goals,
                &shelf.from,
            )?;
            let drawing = Arc::new(Drawing::new(Arc::new(map.scene.clone())));
            Ok::<_, gm_author::AuthorError>((map, drawing))
        });
        self.drawing = cx.spawn(async move |this, cx| {
            let made = making.await;
            this.update(cx, |this, cx| {
                this.hovered = None;
                match made {
                    Ok(shown) => {
                        log::debug!("{} shows {} boxes", shown.0.scene.id, shown.0.places.len());
                        this.shown = Some(shown);
                        this.root = root;
                        this.opened = cx.background_executor().now();
                        this.problem = None;
                    }
                    Err(error) => this.problem = Some(error.to_string().into()),
                }
                cx.notify();
            })
            .ok();
        });
    }

    fn up(&mut self, _: &StepBack, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = self.shelf.clusters.get(self.root).parent {
            self.go(parent, cx);
        }
    }

    /// Chooses the next box, or the one before, from the keyboard.
    fn choose(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.shown.as_ref().map_or(0, |(map, _)| map.places.len());
        if count == 0 {
            return;
        }
        self.hovered = Some(match self.hovered {
            None if forward => 0,
            None => count - 1,
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
        });
        cx.notify();
    }

    fn click(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.shown.as_ref().and_then(|shown| shown.0.places.get(at)) else {
            return;
        };
        let Some(module) = self.shelf.clusters.get(place.cluster).leaf else {
            self.go(place.cluster, cx);
            return;
        };
        let Some((module, _)) = self.shelf.library.modules().nth(module) else {
            return;
        };
        let file = self
            .shelf
            .library
            .folder()
            .join(self.shelf.library.module_path(module));
        let options = OpenOptions {
            visible: Some(OpenVisible::None),
            ..OpenOptions::default()
        };
        self.workspace
            .update(cx, |workspace, cx| {
                workspace
                    .open_abs_path(file, options, window, cx)
                    .detach_and_log_err(cx);
            })
            .ok();
    }

    fn play(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, drawing)) = &self.shown else {
            return;
        };
        let scene = drawing.scene().clone();
        self.workspace
            .update(cx, |workspace, cx| {
                Stage::open(workspace, scene, Opening::Playing, window, cx);
            })
            .ok();
    }

    fn picture(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (map, drawing) = self.shown.as_ref()?;
        let palette = if cx.theme().appearance().is_light() {
            Palette::light()
        } else {
            Palette::dark()
        };
        let fonts = Fonts {
            interface: window.text_style().font(),
            code: ThemeSettings::get_global(cx).buffer_font.clone(),
        };
        let duration = map.scene.duration;
        let age = cx
            .background_executor()
            .now()
            .saturating_duration_since(self.opened);
        let tick = if cx.reduce_motion() || age >= OPENS_IN {
            duration
        } else {
            window.request_animation_frame();
            (duration as f32 * age.as_secs_f32() / OPENS_IN.as_secs_f32()) as i32
        };
        let (drawing, size) = (drawing.clone(), map.scene.canvas);
        let areas: Vec<[i32; 4]> = map.places.iter().map(|place| place.area).collect();
        let hovered = self.hovered;
        let this = cx.entity().downgrade();
        Some(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, cx| {
                    let place = |area: &[i32; 4]| on_screen(*area, size, bounds);
                    paint(
                        &drawing.frame(tick),
                        size,
                        &palette,
                        &fonts,
                        bounds,
                        window,
                        cx,
                    );
                    if let Some(area) = hovered.and_then(|at| areas.get(at)) {
                        window.paint_quad(
                            fill(place(area), palette.accent.opacity(0.25)).corner_radii(px(6.)),
                        );
                    }
                    let found = move |position: Point<Pixels>| {
                        areas
                            .iter()
                            .map(|area| on_screen(*area, size, bounds))
                            .enumerate()
                            .find(|(_, area)| area.contains(&position))
                            .map(|(at, _)| at)
                    };
                    let find = found.clone();
                    let mover = this.clone();
                    window.on_mouse_event(move |event: &gpui::MouseMoveEvent, phase, _, cx| {
                        if phase != gpui::DispatchPhase::Bubble {
                            return;
                        }
                        let now = find(event.position);
                        mover
                            .update(cx, |this, cx| {
                                if this.hovered != now {
                                    this.hovered = now;
                                    cx.notify();
                                }
                            })
                            .ok();
                    });
                    window.on_mouse_event(
                        move |event: &gpui::MouseDownEvent, phase, window, cx| {
                            if phase != gpui::DispatchPhase::Bubble
                                || event.button != MouseButton::Left
                            {
                                return;
                            }
                            if let Some(at) = found(event.position) {
                                this.update(cx, |this, cx| this.click(at, window, cx)).ok();
                            }
                        },
                    );
                },
            )
            .size_full(),
        )
    }

    /// From the whole library to the folder that is shown. Each part leads back to it.
    fn trail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let clusters = &self.shelf.clusters;
        let mut parts = vec![self.root];
        while let Some(parent) = parts.last().and_then(|part| clusters.get(*part).parent) {
            parts.push(parent);
        }
        let parts = parts.into_iter().rev().map(|part| {
            let name = &clusters.get(part).name;
            let label = match name.rsplit('.').next() {
                Some(last) if !last.is_empty() => last.to_owned(),
                _ => self.shelf.title.clone(),
            };
            h_flex()
                .when(part != ClusterId(0), |row| {
                    row.child(Label::new("›").color(Color::Muted))
                })
                .child(
                    reach::button(("part", part.0), label)
                        .toggle_state(part == self.root)
                        .on_click(cx.listener(move |this, _, _, cx| this.go(part, cx))),
                )
        });
        h_flex().gap_1().children(parts)
    }

    fn about_hovered(&self) -> SharedString {
        let found = self
            .hovered
            .and_then(|at| self.shown.as_ref()?.0.places.get(at));
        let Some(place) = found else {
            return "Click a folder to open it, or a module to read its source. The number is how many modules a folder holds. The up and down keys choose, and Enter opens.".into();
        };
        let about = self.shelf.clusters.get(place.cluster);
        let Some(leaf) = about.leaf else {
            return format!("{}: {} modules", about.name, about.count).into();
        };
        let declarations = self
            .shelf
            .library
            .modules()
            .nth(leaf)
            .map_or(0, |(module, _)| {
                self.shelf.library.declarations(module).count()
            });
        format!("{}: {declarations} declarations", about.name).into()
    }
}

impl Focusable for MapView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<ItemEvent> for MapView {}

impl Item for MapView {
    type Event = ItemEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        format!("Map of {}", self.shelf.title).into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::ListTree))
    }

    fn to_item_events(event: &Self::Event, emit: &mut dyn FnMut(ItemEvent)) {
        emit(*event);
    }
}

impl Render for MapView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(|this, _: &menu::SelectNext, _, cx| this.choose(true, cx)))
            .on_action(cx.listener(|this, _: &menu::SelectPrevious, _, cx| {
                this.choose(false, cx);
            }))
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| {
                if let Some(at) = this.hovered {
                    this.click(at, window, cx);
                }
            }))
            .size_full()
            .p_4()
            .gap_3()
            .bg(cx.theme().colors().editor_background)
            .child(
                h_flex()
                    .key_context(CONTROLS)
                    .justify_between()
                    .child(self.trail(cx))
                    .child(
                        reach::button("play-map", "Play from the start")
                            .style(ButtonStyle::Outlined)
                            .start_icon(Icon::new(IconName::PlayFilled).size(IconSize::XSmall))
                            .on_click(cx.listener(|this, _, window, cx| this.play(window, cx))),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .when(self.hovered.is_some(), |picture| picture.cursor_pointer())
                    .children(self.picture(window, cx)),
            )
            .children(
                self.problem
                    .clone()
                    .map(|problem| Label::new(problem).color(Color::Error)),
            )
            .child(reach::announced(
                "about",
                self.about_hovered(),
                Label::new(self.about_hovered())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            ))
            .child(
                Label::new("From the import lines of the source text")
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
    }
}

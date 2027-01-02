//! The graph: a tab that shows what a library rests on, and what belongs to a declaration.

mod picture;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use editor::Editor;
use gm_graph::{About, Scope, View};
use gm_index::{Declaration, declaration_at};
use gpui::{
    App, Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyBinding,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, ScrollEvent, SharedString,
    Subscription, Task, WeakEntity, Window, actions, canvas, px,
};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::prelude::*;
use ui_input::{ErasedEditorEvent, InputField};
use workspace::{Item, OpenOptions, OpenVisible, Workspace, item::ItemEvent};

use crate::catalog::Shelf;
use crate::reach::{self, CONTROLS, Label};
use crate::{Catalog, StepBack, declaration};
use picture::{Camera, Light, Look, Shown, group_colour, units};

actions!(
    grandmath,
    [
        /// Shows the graph closer.
        ZoomIn,
        /// Shows the graph from further away.
        ZoomOut,
        /// Shows the whole graph.
        ZoomToFit,
    ]
);

const CONTEXT: &str = "GrandMathGraph";
/// The picture itself has the keys that the search field needs for typing.
const PICTURE: &str = "GrandMathGraphPicture";
const MOVES_IN: Duration = Duration::from_millis(600);
/// More circles than these are no picture any more.
const OF_THE_WHOLE: usize = 90;
const AROUND_ONE: usize = 50;
const MOST_FOUND: usize = 6;
const MOST_GROUPS: usize = 6;
/// Each picture can be gone back to. One of a huge library holds some of its files.
const MOST_BEFORE: usize = 30;
const A_STEP_CLOSER: f32 = 1.3;
/// A mouse that moved less than this has clicked.
const A_CLICK: f64 = 4.;

pub(crate) fn bind_keys(cx: &mut App) {
    let picture = format!("{PICTURE} && !{CONTROLS}");
    let key = Some(picture.as_str());
    cx.bind_keys([
        KeyBinding::new("left", StepBack, key),
        KeyBinding::new("backspace", StepBack, key),
        KeyBinding::new("down", menu::SelectNext, key),
        KeyBinding::new("up", menu::SelectPrevious, key),
        KeyBinding::new("enter", menu::Confirm, key),
        KeyBinding::new("right", menu::Confirm, key),
        KeyBinding::new("escape", menu::Cancel, key),
        KeyBinding::new("+", ZoomIn, key),
        KeyBinding::new("=", ZoomIn, key),
        KeyBinding::new("-", ZoomOut, key),
        KeyBinding::new("0", ZoomToFit, key),
    ]);
}

/// A picture that was made, and what it was made from.
#[derive(Clone)]
struct Made {
    scope: Arc<Scope>,
    about: About,
    view: Arc<View>,
}

struct Drag {
    from: Point<Pixels>,
    last: Point<Pixels>,
    moved: bool,
}

pub struct GraphView {
    shelf: Arc<Shelf>,
    made: Option<Made>,
    /// The pictures before this one.
    before: Vec<Made>,
    /// Where things were in the picture before, for their way to the new place.
    old: HashMap<u32, [f32; 2]>,
    opened: Instant,
    /// None shows everything.
    camera: Option<Camera>,
    /// Where the picture was painted last.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    hovered: Option<usize>,
    chosen: Option<usize>,
    group: Option<usize>,
    drag: Option<Drag>,
    search: Entity<InputField>,
    found: Vec<Declaration>,
    problem: Option<SharedString>,
    working: bool,
    making: Task<()>,
    searching: Task<()>,
    workspace: WeakEntity<Workspace>,
    focus_handle: FocusHandle,
    _typing: Subscription,
}

/// What belongs to the declaration under the cursor.
pub(crate) fn open_at_cursor(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let editor = workspace.active_item_as::<Editor>(cx);
    let found = editor.and_then(|editor| {
        let file = editor.update(cx, |editor, cx| editor.target_file_abs_path(cx))?;
        let (id, module) = Catalog::global(cx).read(cx).owner(&file)?;
        let (text, line) = editor.update(cx, |editor, cx| {
            let snapshot = editor.display_snapshot(cx);
            let cursor = editor
                .selections
                .newest::<language::Point>(&snapshot)
                .head();
            (editor.text(cx), cursor.row + 1)
        });
        Some((id, module, declaration_at(&text, line)?.name))
    });
    let Some((id, module, name)) = found else {
        let words = "Put the cursor on a declaration in a library of the Atlas. Your own folder can be one: choose Attach a folder there.";
        return workspace.show_error(words.to_owned(), cx);
    };
    let opening = Catalog::global(cx).update(cx, |catalog, cx| catalog.open(&id, cx));
    cx.spawn_in(window, async move |this, cx| {
        let shelf = opening.await;
        this.update_in(cx, |workspace, window, cx| {
            let shelf = match shelf {
                Ok(shelf) => shelf,
                Err(problem) => return workspace.show_error(problem.to_string(), cx),
            };
            let library = &shelf.library;
            let module = library.module_at(&module);
            match module.and_then(|module| library.declaration(&name, module)) {
                Some(found) => GraphView::open(workspace, shelf, Some(found), window, cx),
                None => workspace.show_error(
                    format!("{name} is new since the library was read. Open the library in the Atlas again."),
                    cx,
                ),
            }
        })
        .ok();
    })
    .detach();
}

impl GraphView {
    /// Shows the graph of a library, or of one declaration in it, in the tab it already has if
    /// there is one.
    pub fn open(
        workspace: &mut Workspace,
        shelf: Arc<Shelf>,
        about: Option<Declaration>,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let open = workspace
            .items_of_type::<Self>(cx)
            .find(|graph| Arc::ptr_eq(&graph.read(cx).shelf, &shelf));
        let graph = match open {
            Some(graph) => {
                workspace.activate_item(&graph, true, true, window, cx);
                if about.is_none() {
                    return;
                }
                graph
            }
            None => {
                let handle = cx.entity().downgrade();
                let graph = cx.new(|cx| Self::new(shelf, handle, window, cx));
                let item = Box::new(graph.clone());
                workspace.add_item_to_active_pane(item, None, true, window, cx);
                graph
            }
        };
        graph.update(cx, |graph, cx| graph.show(about, cx));
    }

    fn new(
        shelf: Arc<Shelf>,
        workspace: WeakEntity<Workspace>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            InputField::new(window, cx, "Find a declaration").start_icon(IconName::MagnifyingGlass)
        });
        let this = cx.entity().downgrade();
        let typing = search.read(cx).editor().clone().subscribe(
            Box::new(move |event, _, cx| {
                if event == ErasedEditorEvent::BufferEdited {
                    this.update(cx, |this, cx| this.look_for(cx)).ok();
                }
            }),
            window,
            cx,
        );
        Self {
            shelf,
            made: None,
            before: Vec::new(),
            old: HashMap::new(),
            opened: Instant::now(),
            camera: None,
            bounds: Rc::default(),
            hovered: None,
            chosen: None,
            group: None,
            drag: None,
            search,
            found: Vec::new(),
            problem: None,
            working: false,
            making: Task::ready(()),
            searching: Task::ready(()),
            workspace,
            focus_handle: cx.focus_handle(),
            _typing: typing,
        }
    }

    /// What the whole library rests on, or what belongs to one declaration.
    fn show(&mut self, about: Option<Declaration>, cx: &mut Context<Self>) {
        let library = self.shelf.library.clone();
        // Reading a library again would take a second, or ten.
        let known: Vec<Arc<Scope>> = self
            .made
            .iter()
            .chain(self.before.iter().rev())
            .map(|made| made.scope.clone())
            .collect();
        self.make(cx, move |seen| {
            let fits = |scope: &&Arc<Scope>| match &about {
                Some(about) => scope.find(about).is_some(),
                None => scope.is_whole(),
            };
            let scope = match known.iter().find(fits) {
                Some(scope) => scope.clone(),
                None => Arc::new(
                    Scope::of(&library, about.as_ref())
                        .map_err(|error| SharedString::from(error.to_string()))?,
                ),
            };
            let what = match &about {
                Some(about) => {
                    let gone = || format!("{} is not in the library any more.", about.name);
                    About::One(scope.find(about).ok_or_else(gone)?)
                }
                None => About::Whole,
            };
            Ok(made(scope, what, seen))
        });
    }

    /// Another picture of the same graph.
    fn go(&mut self, about: About, cx: &mut Context<Self>) {
        if let Some(now) = &self.made {
            let scope = now.scope.clone();
            self.make(cx, move |seen| Ok(made(scope, about, seen)));
        }
    }

    fn make(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&HashMap<u32, [i32; 2]>) -> Result<Made, SharedString> + Send + 'static,
    ) {
        let now = self.made.clone();
        self.working = true;
        self.problem = None;
        let making = cx.background_spawn(async move {
            let mut made = work(&HashMap::new())?;
            // A node has the same number only in the same graph.
            if let Some(now) = now.filter(|now| Arc::ptr_eq(&now.scope, &made.scope)) {
                let things = now.view.things.iter();
                let seen = things.map(|thing| (thing.node, thing.at)).collect();
                made = self::made(made.scope, made.about, &seen);
            }
            Ok::<_, SharedString>(made)
        });
        // A newer wish replaces this one.
        self.making = cx.spawn(async move |this, cx| {
            let made = making.await;
            this.update(cx, |this, cx| {
                this.working = false;
                match made {
                    Ok(made) if made.view.things.is_empty() => {
                        this.problem = Some(nothing(&made).into());
                    }
                    Ok(made) => {
                        let before = this.made.take();
                        this.put(made, before.as_ref(), cx);
                        this.before.extend(before);
                        let extra = this.before.len().saturating_sub(MOST_BEFORE);
                        this.before.drain(..extra);
                    }
                    Err(problem) => this.problem = Some(problem),
                }
                cx.notify();
            })
            .ok();
        });
        cx.notify();
    }

    fn put(&mut self, made: Made, before: Option<&Made>, cx: &mut Context<Self>) {
        log::debug!(
            "the graph shows {} things and {} links of {}, about {}",
            made.view.things.len(),
            made.view.links.len(),
            made.view.of,
            title(&made)
        );
        self.old = before
            .filter(|before| Arc::ptr_eq(&before.scope, &made.scope))
            .into_iter()
            .flat_map(|before| &before.view.things)
            .map(|thing| (thing.node, thing.at.map(units)))
            .collect();
        self.opened = cx.background_executor().now();
        self.made = Some(made);
        self.camera = None;
        self.hovered = None;
        self.chosen = None;
        self.group = None;
        self.drag = None;
    }

    fn back(&mut self, _: &StepBack, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(made) = self.before.pop() {
            let now = self.made.take();
            self.making = Task::ready(());
            self.working = false;
            self.problem = None;
            self.put(made, now.as_ref(), cx);
            cx.notify();
        }
    }

    fn look_for(&mut self, cx: &mut Context<Self>) {
        let query = self.search.read(cx).text(cx);
        if query.trim().is_empty() {
            self.searching = Task::ready(());
            self.found.clear();
            cx.notify();
            return;
        }
        let library = self.shelf.library.clone();
        let looking = cx.background_spawn(async move { library.search(&query, MOST_FOUND) });
        self.searching = cx.spawn(async move |this, cx| {
            let found = looking.await;
            this.update(cx, |this, cx| {
                log::debug!("the graph found {} names", found.len());
                this.found = found;
                cx.notify();
            })
            .ok();
        });
    }

    /// Shows a declaration that the search found.
    fn take(&mut self, found: Declaration, window: &mut Window, cx: &mut Context<Self>) {
        self.search
            .update(cx, |search, cx| search.clear(window, cx));
        self.focus_handle.focus(window, cx);
        self.show(Some(found), cx);
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(made) = &self.made else { return };
        let count = made.view.things.len();
        let next = match self.chosen {
            None if forward => 0,
            None => count - 1,
            Some(at) if forward => (at + 1) % count,
            Some(at) => (at + count - 1) % count,
        };
        self.chosen = Some(next);
        self.hovered = None;
        // What is chosen should not be out of sight.
        let camera = self.camera(&made.view);
        let bounds = self.bounds.get();
        let middle = made.view.things[next].at.map(units);
        if !bounds.contains(&camera.on_screen(middle, bounds)) {
            self.camera = Some(Camera { middle, ..camera });
        }
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.search.focus_handle(cx).contains_focused(window, cx) {
            if let Some(found) = self.found.first() {
                self.take(found.clone(), window, cx);
            }
            return;
        }
        if reach::meant_for_control(&self.focus_handle, window, cx) {
            return;
        }
        if let Some(node) = self.chosen_node() {
            self.go(About::One(node), cx);
        }
    }

    fn chosen_node(&self) -> Option<u32> {
        let made = self.made.as_ref()?;
        Some(made.view.things.get(self.chosen?)?.node)
    }

    fn camera(&self, view: &View) -> Camera {
        self.camera
            .unwrap_or_else(|| Camera::fit(view, self.bounds.get()))
    }

    fn zoom(&mut self, factor: f32, about: Option<Point<Pixels>>, cx: &mut Context<Self>) {
        if let Some(made) = &self.made {
            let bounds = self.bounds.get();
            let about = about.unwrap_or_else(|| bounds.center());
            self.camera = Some(self.camera(&made.view).zoomed(factor, about, bounds));
            cx.notify();
        }
    }

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        let under = self.under(event.position);
        if event.click_count == 2
            && let (Some(at), Some(made)) = (under, &self.made)
        {
            let node = made.view.things[at].node;
            self.go(About::One(node), cx);
            return;
        }
        self.drag = Some(Drag {
            from: event.position,
            last: event.position,
            moved: false,
        });
    }

    fn mouse_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let bounds = self.bounds.get();
        if let (Some(drag), Some(made)) = (&mut self.drag, &self.made)
            && event.pressed_button == Some(MouseButton::Left)
        {
            drag.moved |= (event.position - drag.from).magnitude() > A_CLICK;
            if drag.moved {
                let by = event.position - drag.last;
                drag.last = event.position;
                let camera = self
                    .camera
                    .unwrap_or_else(|| Camera::fit(&made.view, bounds));
                self.camera = Some(camera.moved(by));
                cx.notify();
            }
            return;
        }
        let now = self.under(event.position);
        if self.hovered != now {
            self.hovered = now;
            cx.notify();
        }
    }

    fn released(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if self.drag.take().is_some_and(|drag| !drag.moved) {
            self.chosen = self.under(at);
            cx.notify();
        }
    }

    fn under(&self, at: Point<Pixels>) -> Option<usize> {
        let (made, bounds) = (self.made.as_ref()?, self.bounds.get());
        self.camera(&made.view).hit(&made.view, at, bounds)
    }

    fn open_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let place = self
            .chosen_node()
            .and_then(|node| self.made.as_ref()?.scope.place(node));
        let Some((module, line)) = place else { return };
        let library = &self.shelf.library;
        let file = library.folder().join(library.module_path(module));
        let options = OpenOptions {
            visible: Some(OpenVisible::None),
            ..OpenOptions::default()
        };
        let opening = self.workspace.update(cx, |workspace, cx| {
            workspace.open_abs_path(file, options, window, cx)
        });
        let Ok(opening) = opening else { return };
        cx.spawn_in(window, async move |this, cx| {
            let item = opening.await;
            this.update_in(cx, |this, window, cx| match item {
                Ok(item) => {
                    if let Some(editor) = item.downcast::<Editor>() {
                        editor.update(cx, |editor, cx| {
                            let at = language::Point::new(line.saturating_sub(1), 0);
                            editor.go_to_singleton_buffer_point(at, window, cx);
                        });
                    }
                }
                Err(error) => {
                    this.problem = Some(format!("The source could not open: {error}").into());
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    fn animate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let found = self
            .chosen_node()
            .and_then(|node| self.made.as_ref()?.scope.declaration(node).cloned());
        if let Some(found) = found {
            let shelf = self.shelf.clone();
            self.workspace
                .update(cx, |_, cx| declaration::animate(shelf, found, window, cx))
                .ok();
        }
    }

    /// Writes the picture into a file that the learner chooses.
    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(made) = &self.made else { return };
        let svg = made.view.svg(&title(made));
        let asking = cx.prompt_for_new_path(paths::home_dir(), Some("graph.svg"));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = asking.await else {
                return;
            };
            let writing = cx.background_spawn(async move { std::fs::write(path, svg) });
            if let Err(error) = writing.await {
                this.update(cx, |this, cx| {
                    this.problem = Some(format!("The picture was not saved: {error}").into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    fn picture(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let made = self.made.as_ref()?;
        let age = cx
            .background_executor()
            .now()
            .saturating_duration_since(self.opened);
        let part = if cx.reduce_motion() || age >= MOVES_IN {
            1.
        } else {
            window.request_animation_frame();
            let part = age.as_secs_f32() / MOVES_IN.as_secs_f32();
            part * part * (3. - 2. * part)
        };
        let (places, new): (Vec<[f32; 2]>, Vec<f32>) = made
            .view
            .things
            .iter()
            .map(|thing| {
                let to = thing.at.map(units);
                match self.old.get(&thing.node) {
                    Some(from) => {
                        let between = |axis: usize| from[axis] + (to[axis] - from[axis]) * part;
                        ([between(0), between(1)], 1.)
                    }
                    None => (to, part),
                }
            })
            .unzip();
        let colors = cx.theme().colors();
        let look = Look {
            dark: !cx.theme().appearance().is_light(),
            ink: colors.text,
            page: colors.editor_background,
            ring: colors.border_focused,
            font: ThemeSettings::get_global(cx).ui_font.clone(),
        };
        let center = made.center().into_iter();
        let light = Light {
            focus: self.hovered.or(self.chosen),
            group: self.group,
            rings: center.chain(self.chosen).collect(),
        };
        let (view, camera) = (made.view.clone(), self.camera);
        let shared = self.bounds.clone();
        Some(
            canvas(
                move |bounds, _, _| shared.set(bounds),
                move |bounds, (), window, cx| {
                    let shown = Shown {
                        view: &view,
                        places: &places,
                        new: &new,
                        camera: camera.unwrap_or_else(|| Camera::fit(&view, bounds)),
                        light: &light,
                        look: &look,
                    };
                    shown.paint(bounds, window, cx);
                },
            )
            .size_full(),
        )
    }

    /// One button for each large group, which shows that group alone.
    fn legend(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let dark = !cx.theme().appearance().is_light();
        let groups = self.made.iter().flat_map(|made| &made.view.groups);
        let groups: Vec<(usize, SharedString)> = groups
            .enumerate()
            .take(MOST_GROUPS)
            .filter(|(_, group)| group.size > 1)
            .map(|(at, group)| (at, format!("{} ({})", group.name, group.size).into()))
            .collect();
        let buttons = groups.into_iter().map(|(at, name)| {
            let chosen = self.group == Some(at);
            h_flex()
                .gap_1()
                .child(div().size_2p5().rounded_full().bg(group_colour(at, dark)))
                .child(
                    reach::button(("group", at), name)
                        .label_size(LabelSize::XSmall)
                        .toggle_state(chosen)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.group = (!chosen).then_some(at);
                            this.chosen = None;
                            cx.notify();
                        })),
                )
        });
        h_flex().flex_wrap().gap_2().children(buttons)
    }

    fn words(&self) -> SharedString {
        let Some(made) = &self.made else {
            return if self.working {
                "Reading the library…".into()
            } else {
                "".into()
            };
        };
        let focus = self.hovered.or(self.chosen);
        if let Some(thing) = focus.and_then(|at| made.view.things.get(at)) {
            let (verb, by) = match thing.kind {
                "module" => ("imports", "imported by"),
                _ => ("names", "named by"),
            };
            return format!(
                "{} {}: {by} {}, {verb} {}",
                thing.kind, thing.name, thing.named_by, thing.names
            )
            .into();
        }
        let view = &made.view;
        let kind = match *made.scope {
            Scope::Modules(_) => "modules",
            Scope::Declarations { part: true, .. } => "declarations that were read near it",
            Scope::Declarations { part: false, .. } => "declarations",
        };
        let hidden = match view.hidden_links {
            0 => String::new(),
            number => format!(" {number} more links would hide it."),
        };
        format!(
            "{} of {} {kind}.{hidden} An arrow leads to what is named: a full line from a statement, a broken one from a proof. Click to choose, click twice to go there, drag to move.",
            view.things.len(),
            view.of
        )
        .into()
    }

    /// What can be done with the one that is chosen.
    fn wishes(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let made = self.made.as_ref()?;
        let node = self.chosen_node()?;
        let center = made.center().map(|at| made.view.things[at].node);
        let rests = center.filter(|center| {
            *center != node
                && !matches!(made.about, About::Between(..))
                && made.scope.web().chain(*center, node).is_some()
        });
        let animated = made.scope.declaration(node).is_some();
        let small = |id: &'static str, words: &'static str| {
            reach::button(id, words)
                .style(ButtonStyle::Outlined)
                .label_size(LabelSize::Small)
        };
        Some(
            h_flex()
                .flex_wrap()
                .gap_2()
                .when(center != Some(node), |row| {
                    row.child(
                        small("around", "What belongs to it").on_click(
                            cx.listener(move |this, _, _, cx| this.go(About::One(node), cx)),
                        ),
                    )
                })
                .children(rests.map(|center| {
                    let name = made.scope.name(center);
                    let name = name.rsplit('.').next().unwrap_or(name);
                    reach::button("chain", format!("How {name} rests on it"))
                        .style(ButtonStyle::Outlined)
                        .label_size(LabelSize::Small)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.go(About::Between(center, node), cx);
                        }))
                }))
                .child(
                    small("source", "Read its source")
                        .on_click(cx.listener(|this, _, window, cx| this.open_source(window, cx))),
                )
                .when(animated, |row| {
                    row.child(
                        small("animate", "Animate")
                            .on_click(cx.listener(|this, _, window, cx| this.animate(window, cx))),
                    )
                }),
        )
    }

    fn head(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let title = self
            .made
            .as_ref()
            .map_or_else(|| format!("Graph of {}", self.shelf.title), title);
        let whole = self
            .made
            .as_ref()
            .is_none_or(|made| made.about == About::Whole);
        h_flex()
            .gap_2()
            .child(
                reach::icon_button("back", IconName::ArrowLeft, "Back")
                    .disabled(self.before.is_empty())
                    .on_click(cx.listener(|this, _, window, cx| this.back(&StepBack, window, cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(reach::headline(title, HeadlineSize::Small)),
            )
            .when(!whole, |row| {
                row.child(
                    reach::button("whole", "Whole library")
                        .style(ButtonStyle::Outlined)
                        .on_click(cx.listener(|this, _, _, cx| this.show(None, cx))),
                )
            })
            .child(
                reach::icon_button("closer", IconName::Plus, "Closer")
                    .on_click(cx.listener(|this, _, _, cx| this.zoom(A_STEP_CLOSER, None, cx))),
            )
            .child(
                reach::icon_button("further", IconName::Dash, "Further away").on_click(
                    cx.listener(|this, _, _, cx| this.zoom(A_STEP_CLOSER.recip(), None, cx)),
                ),
            )
            .child(
                reach::icon_button("fit", IconName::Maximize, "Show everything")
                    .on_click(cx.listener(|this, _, _, cx| this.fit(cx))),
            )
            .child(
                reach::icon_button("save", IconName::Download, "Save as a picture")
                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
            )
    }

    fn fit(&mut self, cx: &mut Context<Self>) {
        self.camera = None;
        cx.notify();
    }

    fn results(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let found = self.found.iter().enumerate().map(|(at, found)| {
            let name = found.name.clone();
            let found = found.clone();
            reach::button(("found", at), name)
                .label_size(LabelSize::Small)
                .on_click(
                    cx.listener(move |this, _, window, cx| this.take(found.clone(), window, cx)),
                )
        });
        h_flex().flex_wrap().gap_1().children(found)
    }
}

impl Made {
    /// What the picture is about.
    fn center(&self) -> Option<usize> {
        match self.about {
            About::Whole => None,
            About::One(node) | About::Between(node, _) => self.view.find(node),
        }
    }
}

fn made(scope: Arc<Scope>, about: About, seen: &HashMap<u32, [i32; 2]>) -> Made {
    let most = match about {
        About::Whole => OF_THE_WHOLE,
        _ => AROUND_ONE,
    };
    let view = Arc::new(scope.view(about, most, seen));
    Made { scope, about, view }
}

fn title(made: &Made) -> String {
    match made.about {
        About::Whole => "What the library rests on".to_owned(),
        About::One(node) => format!("{} and what belongs to it", made.scope.name(node)),
        About::Between(from, to) => {
            let name = |node: u32| made.scope.name(node).to_owned();
            format!("How {} rests on {}", name(from), name(to))
        }
    }
}

fn nothing(made: &Made) -> String {
    match made.about {
        About::Whole => "This library declares nothing yet.".to_owned(),
        _ => format!("{}: nothing in the source text says so.", title(made)),
    }
}

impl Focusable for GraphView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<ItemEvent> for GraphView {}

impl Item for GraphView {
    type Event = ItemEvent;

    fn tab_content_text(&self, _: usize, _: &App) -> SharedString {
        format!("Graph of {}", self.shelf.title).into()
    }

    fn tab_icon(&self, _: &Window, _: &App) -> Option<Icon> {
        Some(Icon::new(IconName::GitGraph))
    }

    fn to_item_events(event: &Self::Event, emit: &mut dyn FnMut(ItemEvent)) {
        emit(*event);
    }
}

impl Render for GraphView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let words = self.words();
        v_flex()
            .key_context(CONTEXT)
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| {
                this.confirm(window, cx);
            }))
            .size_full()
            .p_4()
            .gap_2()
            .bg(cx.theme().colors().editor_background)
            .child(
                v_flex()
                    .key_context(CONTROLS)
                    .gap_2()
                    .child(self.head(cx))
                    .child(div().max_w(px(420.)).child(self.search.clone()))
                    .when(!self.found.is_empty(), |head| head.child(self.results(cx)))
                    .child(self.legend(cx)),
            )
            .child(
                div()
                    .id("picture")
                    .key_context(PICTURE)
                    .track_focus(&self.focus_handle)
                    .on_action(cx.listener(Self::back))
                    .on_action(cx.listener(|this, _: &menu::SelectNext, _, cx| {
                        this.step(true, cx);
                    }))
                    .on_action(cx.listener(|this, _: &menu::SelectPrevious, _, cx| {
                        this.step(false, cx);
                    }))
                    .on_action(cx.listener(|this, _: &menu::Cancel, _, cx| {
                        this.chosen = None;
                        this.group = None;
                        cx.notify();
                    }))
                    .on_action(cx.listener(|this, _: &ZoomIn, _, cx| {
                        this.zoom(A_STEP_CLOSER, None, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ZoomOut, _, cx| {
                        this.zoom(A_STEP_CLOSER.recip(), None, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ZoomToFit, _, cx| this.fit(cx)))
                    .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
                    .on_mouse_move(cx.listener(|this, event, _, cx| this.mouse_moved(event, cx)))
                    .on_mouse_up(
                        MouseButton::Left,
                        cx.listener(|this, event: &gpui::MouseUpEvent, _, cx| {
                            this.released(event.position, cx);
                        }),
                    )
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.drag = None),
                    )
                    .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                        let by = f32::from(event.delta.pixel_delta(px(40.)).y);
                        // One notch of a wheel is a step; a touchpad sends many small ones.
                        this.zoom((by / 200.).clamp(-1., 1.).exp(), Some(event.position), cx);
                    }))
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
                words.clone(),
                Label::new(words).size(LabelSize::Small).color(Color::Muted),
            ))
            .child(
                h_flex()
                    .key_context(CONTROLS)
                    .min_h(px(28.))
                    .children(self.wishes(cx)),
            )
            .child(
                Label::new("From source text. Nothing here was checked by Lean.")
                    .size(LabelSize::XSmall)
                    .color(Color::Muted),
            )
    }
}

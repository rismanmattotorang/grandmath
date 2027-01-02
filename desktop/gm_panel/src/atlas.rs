//! The Atlas: where a learner finds something to look at. It starts with the lessons and the
//! repositories; a repository opens as a library.

use std::sync::Arc;

use gm_learn::Topic;
use gm_repos::{Repository, Track};
use gm_scene::{Scene, SceneError};
use gpui::{
    Action, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyBinding, PathPromptOptions, Pixels, PromptLevel, Render, SharedString, Subscription, Task,
    WeakEntity, Window, px,
};
use project::DirectoryLister;
use ui::{Divider, ListItem, ListItemSpacing, Tooltip, prelude::*};
use ui_input::InputField;
use workspace::dock::{DockPosition, Panel, PanelEvent};
use workspace::{OpenPathPromptMode, Workspace};

use crate::catalog::{Shelf, State};
use crate::learner::Learner;
use crate::library::{LibraryView, Wish};
use crate::reach::{self, Label};
use crate::study::Subject;
use crate::{
    AddRepository, Assistant, AttachFolder, Catalog, GraphView, LESSONS, MapView, Opening, Stage,
    ToggleAtlas, declaration,
};

const CONTEXT: &str = "GrandMathAtlas";

pub(crate) fn bind_keys(cx: &mut App) {
    // The search field would keep these for itself.
    cx.bind_keys([
        KeyBinding::new("down", menu::SelectNext, Some("GrandMathAtlas > Editor")),
        KeyBinding::new("up", menu::SelectPrevious, Some("GrandMathAtlas > Editor")),
    ]);
}

pub struct Atlas {
    focus_handle: FocusHandle,
    position: DockPosition,
    lessons: Vec<Result<Arc<Scene>, SceneError>>,
    catalog: Entity<Catalog>,
    library: Option<(Entity<LibraryView>, Subscription)>,
    learner: Entity<Learner>,
    /// The learning path that is open.
    path: Option<OpenPath>,
    opening: Task<()>,
    /// The field for a new repository's address, while it is open.
    address: Option<Entity<InputField>>,
    workspace: WeakEntity<Workspace>,
    _changes: [Subscription; 2],
}

/// A learning path with the titles of its lessons.
#[derive(Clone)]
struct OpenPath {
    path: &'static gm_learn::Path,
    titles: Vec<SharedString>,
}

impl OpenPath {
    fn new(path: &'static gm_learn::Path) -> Self {
        let titles = path.topics.iter().map(title).collect();
        Self { path, titles }
    }
}

/// The title of a topic is the title of its lesson.
fn title(topic: &'static Topic) -> SharedString {
    Subject::of(topic)
        .and_then(Subject::scene)
        .map_or_else(|_| topic.id.clone(), |scene| scene.title)
        .into()
}

impl Atlas {
    pub fn new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let catalog = Catalog::global(cx);
        let learner = Learner::global(cx);
        Self {
            focus_handle: cx.focus_handle(),
            position: DockPosition::Left,
            lessons: LESSONS
                .iter()
                .map(|lesson| Scene::from_json(lesson).map(Arc::new))
                .collect(),
            _changes: [
                cx.observe(&catalog, |_, _, cx| cx.notify()),
                cx.observe(&learner, |_, _, cx| cx.notify()),
            ],
            learner,
            path: None,
            catalog,
            library: None,
            opening: Task::ready(()),
            address: None,
            workspace,
        }
    }

    /// Shows a field for the address of a repository (`GM-REPO-6`).
    /// The library that is open in the Atlas.
    pub(crate) fn shelf(&self, cx: &App) -> Option<Arc<Shelf>> {
        let (view, _) = self.library.as_ref()?;
        Some(view.read(cx).shelf().clone())
    }

    pub(crate) fn ask_for_address(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.library = None;
        let field = cx.new(|cx| InputField::new(window, cx, "https://github.com/…"));
        field.focus_handle(cx).focus(window, cx);
        self.address = Some(field);
        cx.notify();
    }

    fn confirm(&mut self, _: &menu::Confirm, _: &mut Window, cx: &mut Context<Self>) {
        if let Some((library, _)) = &self.library {
            library.update(cx, |library, cx| library.confirm(cx));
            return;
        }
        let Some(field) = self.address.clone() else {
            return;
        };
        let address = field.read(cx).text(cx);
        let added = self
            .catalog
            .update(cx, |catalog, cx| catalog.add(&address, cx));
        match added {
            Ok(_) => self.address = None,
            Err(error) => field.update(cx, |field, cx| {
                field.set_error(Some(error.to_string()), cx);
            }),
        }
        cx.notify();
    }

    fn cancel(&mut self, _: &menu::Cancel, window: &mut Window, cx: &mut Context<Self>) {
        if self.address.take().is_none() && self.library.take().is_none() {
            self.path = None;
        }
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        if let Some((library, _)) = &self.library {
            library.update(cx, |library, cx| library.step(forward, cx));
        }
    }

    fn open_library(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let opening = self.catalog.update(cx, |catalog, cx| catalog.open(id, cx));
        self.opening = cx.spawn_in(window, async move |this, cx| {
            // The catalog shows what went wrong next to the repository.
            let Ok(shelf) = opening.await else { return };
            this.update_in(cx, |this, window, cx| {
                log::debug!("the library {} is open", shelf.id);
                let view = cx.new(|cx| LibraryView::new(shelf, window, cx));
                let wishes = cx.subscribe_in(&view, window, Self::fulfil);
                this.library = Some((view, wishes));
                cx.notify();
            })
            .ok();
        });
    }

    fn fulfil(
        &mut self,
        view: &Entity<LibraryView>,
        wish: &Wish,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shelf = view.read(cx).shelf().clone();
        match wish {
            Wish::Back => {
                self.library = None;
                self.focus_handle.focus(window, cx);
                cx.notify();
            }
            Wish::Map => {
                self.workspace
                    .update(cx, |workspace, cx| {
                        MapView::open(workspace, shelf, window, cx);
                    })
                    .ok();
            }
            Wish::Graph(about) => {
                self.workspace
                    .update(cx, |workspace, cx| {
                        GraphView::open(workspace, shelf, about.clone(), window, cx);
                    })
                    .ok();
            }
            Wish::Animate(found) => {
                self.workspace
                    .update(cx, |_, cx| {
                        declaration::animate(shelf, found.clone(), window, cx);
                    })
                    .ok();
            }
        }
    }

    /// The answer belongs to the assistant, which can also put it into words.
    fn what_changed(&self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let (id, workspace) = (id.to_owned(), self.workspace.clone());
        // The assistant reads the workspace, which is busy until this click ends.
        window.defer(cx, move |window, cx| {
            workspace
                .update(cx, |workspace, cx| {
                    if let Some(assistant) = workspace.focus_panel::<Assistant>(window, cx) {
                        assistant.update(cx, |assistant, cx| assistant.what_changed(&id, cx));
                    }
                })
                .ok();
        });
    }

    /// Removing deletes files, so it is asked first, and says what stays.
    fn ask_to_remove(&self, repository: &Repository, window: &mut Window, cx: &mut Context<Self>) {
        let detail = if repository.folder.is_some() {
            "Your folder stays as it is."
        } else {
            "This deletes GrandMath's copy and its index. You can get them again later."
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Remove {} from the Atlas?", repository.title),
            Some(detail),
            &["Remove", "Keep"],
            cx,
        );
        let id = repository.id.clone();
        let catalog = self.catalog.clone();
        cx.spawn(async move |_, cx| {
            if answer.await == Ok(0) {
                catalog.update(cx, |catalog, cx| catalog.remove(&id, cx));
            }
        })
        .detach();
    }
}

/// Lets the learner pick a folder, and uses it read-only (`GM-REPO-4`).
pub(crate) fn ask_for_folder(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let options = PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Attach".into()),
    };
    let lister = DirectoryLister::Project(workspace.project().clone());
    let asked =
        workspace.prompt_for_open_path(options, lister, OpenPathPromptMode::SelectPath, window, cx);
    cx.spawn_in(window, async move |this, cx| {
        let Ok(Some(answer)) = asked.await else {
            return;
        };
        let Some(folder) = answer.paths.into_iter().next() else {
            return;
        };
        this.update_in(cx, |workspace, window, cx| {
            let catalog = Catalog::global(cx);
            match catalog.update(cx, |catalog, cx| catalog.attach(&folder, cx)) {
                Ok(id) => {
                    if let Some(atlas) = workspace.focus_panel::<Atlas>(window, cx) {
                        atlas.update(cx, |atlas, cx| atlas.open_library(&id, window, cx));
                    }
                }
                Err(error) => workspace.show_error(error.to_string(), cx),
            }
        })
        .ok();
    })
    .detach();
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
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::reach::stay_in_tree(window, cx);
        let content = match &self.library {
            Some((library, _)) => library.clone().into_any_element(),
            None => match self.path.clone() {
                Some(open) => self.path(&open, cx).into_any_element(),
                None => self.home(cx).into_any_element(),
            },
        };
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, action: &menu::Confirm, window, cx| {
                if !crate::reach::meant_for_control(&this.focus_handle, window, cx) {
                    this.confirm(action, window, cx);
                }
            }))
            .on_action(cx.listener(Self::cancel))
            .on_action(cx.listener(|this, _: &menu::SelectNext, _, cx| this.step(true, cx)))
            .on_action(cx.listener(|this, _: &menu::SelectPrevious, _, cx| this.step(false, cx)))
            .size_full()
            .bg(cx.theme().colors().panel_background)
            .child(content)
    }
}

impl Atlas {
    fn home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lessons: Vec<AnyElement> = self
            .lessons
            .iter()
            .enumerate()
            .map(|(index, lesson)| match lesson {
                Ok(scene) => self.lesson(index, scene, cx).into_any_element(),
                Err(error) => Label::new(format!("This scene cannot be shown. {error}"))
                    .color(Color::Error)
                    .into_any_element(),
            })
            .collect();
        let paths: Vec<AnyElement> = gm_learn::paths()
            .iter()
            .enumerate()
            .map(|(at, path)| self.path_card(at, path, cx).into_any_element())
            .collect();
        let repositories: Vec<Repository> = self.catalog.read(cx).repositories().to_vec();
        let repositories: Vec<AnyElement> = repositories
            .iter()
            .enumerate()
            .map(|(at, repository)| self.repository(at, repository, cx).into_any_element())
            .collect();
        let heading =
            |text: &'static str| Label::new(text).size(LabelSize::Small).color(Color::Muted);
        v_flex()
            .id("atlas")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .child(reach::headline("Atlas", HeadlineSize::Small))
            .children(
                self.learner
                    .read(cx)
                    .problem()
                    .map(|problem| Label::new(problem).color(Color::Error)),
            )
            .children(self.reviews(cx))
            .child(heading("Start here"))
            .children(lessons)
            .child(Divider::horizontal())
            .child(heading("Learning paths"))
            .children(paths)
            .child(Divider::horizontal())
            .child(heading("Libraries"))
            .children(
                self.catalog
                    .read(cx)
                    .problem()
                    .map(|problem| Label::new(problem).color(Color::Error)),
            )
            .children(repositories)
            .child(self.more(cx))
            .child(Divider::horizontal())
            .child(
                h_flex()
                    .justify_between()
                    .child(heading(concat!("GrandMath ", env!("CARGO_PKG_VERSION"))))
                    .child(
                        reach::button("check-for-updates", "Check for updates")
                            .label_size(LabelSize::Small)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(crate::CheckForUpdates), cx);
                            }),
                    ),
            )
    }

    fn study(&self, topic: &'static Topic, window: &mut Window, cx: &mut Context<Self>) {
        self.workspace
            .update(cx, |workspace, cx| match Subject::of(topic) {
                Ok(subject) => Stage::open_lesson(workspace, subject, window, cx),
                Err(error) => workspace.show_error(error.to_string(), cx),
            })
            .ok();
    }

    /// What is due today (`GM-LRN-3`). Nothing opens by itself.
    fn reviews(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let due = self.learner.read(cx).standing().due;
        let first = gm_learn::topic(due.first()?)?;
        let text = match due.len() {
            1 => "1 review today".to_owned(),
            number => format!("{number} reviews today"),
        };
        Some(
            h_flex()
                .justify_between()
                .child(Label::new(text).color(Color::Accent))
                .child(
                    reach::button("review", "Review")
                        .style(ButtonStyle::Filled)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.study(first, window, cx);
                        })),
                )
                .into_any_element(),
        )
    }

    fn path_card(
        &self,
        at: usize,
        path: &'static gm_learn::Path,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let learned = self.learner.read(cx).standing().learned;
        let known = path
            .topics
            .iter()
            .filter(|topic| learned.contains(&topic.id));
        let progress = format!("{} of {} learned", known.count(), path.topics.len());
        card(("path", at), format!("{}. {progress}", path.title), cx)
            .child(Label::new(path.title.clone()))
            .child(
                Label::new(path.summary.clone())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(
                Label::new(progress)
                    .size(LabelSize::XSmall)
                    .color(Color::Accent),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                log::debug!("the path {} is open", path.id);
                this.path = Some(OpenPath::new(path));
                cx.notify();
            }))
    }

    /// The topics of a path in order. A topic can be opened before its needs are learned;
    /// the path only says what it builds on.
    fn path(&self, open: &OpenPath, cx: &mut Context<Self>) -> impl IntoElement {
        let path = open.path;
        let (standing, next) = {
            let learner = self.learner.read(cx);
            (
                learner.standing(),
                learner.record().next(path).map(str::to_owned),
            )
        };
        let titles = open
            .titles
            .iter()
            .cloned()
            .chain(std::iter::repeat("".into()));
        let topics = path.topics.iter().zip(titles).enumerate();
        let topics: Vec<AnyElement> = topics
            .map(|(at, (topic, title))| {
                let (icon, color, says) = if standing.due.contains(&topic.id) {
                    (IconName::RotateCw, Color::Accent, "Review today")
                } else if standing.learned.contains(&topic.id) {
                    (IconName::Check, Color::Success, "Learned")
                } else if next.as_ref() == Some(&topic.id) {
                    (IconName::PlayFilled, Color::Accent, "Next")
                } else {
                    (IconName::Circle, Color::Muted, "")
                };
                let needs = topic
                    .needs
                    .iter()
                    .filter(|need| !standing.learned.contains(*need));
                let needs: Vec<&str> = needs
                    .filter_map(|need| {
                        let at = path.topics.iter().position(|topic| topic.id == *need)?;
                        open.titles.get(at).map(SharedString::as_ref)
                    })
                    .collect();
                let hint = if needs.is_empty() {
                    "You have what it builds on.".to_owned()
                } else {
                    format!("Builds on: {}", needs.join(", "))
                };
                let name = match says {
                    "" => format!("{title}. {hint}"),
                    says => format!("{title}. {says}. {hint}"),
                };
                let item = ListItem::new(("topic", at))
                    .spacing(ListItemSpacing::Sparse)
                    .start_slot(Icon::new(icon).size(IconSize::Small).color(color))
                    .child(Label::new(title).size(LabelSize::Small).truncate())
                    .end_slot(Label::new(says).size(LabelSize::XSmall).color(color))
                    .tooltip(Tooltip::text(hint));
                reach::pressed(("open-topic", at), name, cx)
                    .rounded_sm()
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .child(item)
                    .on_click(cx.listener(move |this, _, window, cx| this.study(topic, window, cx)))
                    .into_any_element()
            })
            .collect();
        let library = path.library.clone().and_then(|id| {
            let repositories = self.catalog.read(cx).repositories();
            repositories.iter().find(|known| known.id == id).cloned()
        });
        v_flex()
            .id("path")
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .child(
                h_flex()
                    .items_start()
                    .gap_1()
                    .child(
                        reach::icon_button("leave-path", IconName::ArrowLeft, "Back to the Atlas")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.path = None;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(reach::headline(path.title.clone(), HeadlineSize::Small)),
                    ),
            )
            .child(
                Label::new(path.summary.clone())
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(v_flex().children(topics))
            .children(library.map(|repository| {
                let at = self.catalog.read(cx).repositories();
                let at = at.iter().position(|known| known.id == repository.id);
                v_flex()
                    .gap_3()
                    .child(Divider::horizontal())
                    .child(
                        Label::new("The library it leads to")
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
                    .child(self.repository(at.unwrap_or_default(), &repository, cx))
            }))
    }

    /// The ways to add a library.
    fn more(&self, cx: &mut Context<Self>) -> AnyElement {
        if let Some(field) = &self.address {
            return v_flex()
                .gap_2()
                .child(field.clone())
                .child(
                    h_flex()
                        .gap_2()
                        .child(
                            reach::button("add-address", "Add")
                                .style(ButtonStyle::Filled)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm(&menu::Confirm, window, cx);
                                })),
                        )
                        .child(reach::button("no-address", "Cancel").on_click(cx.listener(
                            |this, _, window, cx| this.cancel(&menu::Cancel, window, cx),
                        ))),
                )
                .into_any_element();
        }
        h_flex()
            .gap_2()
            .child(
                reach::button("add", "Add repository")
                    .style(ButtonStyle::Outlined)
                    .tooltip(Tooltip::for_action_title(
                        "Add by its address",
                        &AddRepository,
                    ))
                    .on_click(cx.listener(|this, _, window, cx| this.ask_for_address(window, cx))),
            )
            .child(
                reach::button("attach", "Attach folder")
                    .style(ButtonStyle::Outlined)
                    .tooltip(Tooltip::text("Use a folder of yours. It is only read."))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(AttachFolder), cx);
                    }),
            )
            .into_any_element()
    }

    fn repository(
        &self,
        at: usize,
        repository: &Repository,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let (state, problem) = {
            let catalog = self.catalog.read(cx);
            (
                catalog.state(repository),
                catalog.problem_of(&repository.id),
            )
        };
        let colors = cx.theme().colors();
        let (border, background, focused) = (
            colors.border,
            colors.editor_background,
            colors.border_focused,
        );
        let id = repository.id.clone();
        let says = match &state {
            State::Absent => Some("Not on this computer".into()),
            State::Working(says) => Some(says.clone()),
            State::Ready { newer: Some(newer) } => Some(changed_files(newer.changed_lean_files)),
            State::Ready { newer: None } => repository
                .folder
                .as_ref()
                .map(|folder| folder.display().to_string().into()),
        };
        let is_ready = matches!(state, State::Ready { .. });
        let button = |name: &'static str, label: &'static str| {
            reach::button((name, at), label)
                .style(ButtonStyle::Outlined)
                .label_size(LabelSize::Small)
        };
        let action = match state {
            State::Absent => {
                let id = id.clone();
                button("get", "Get")
                    .tooltip(Tooltip::text(
                        "Gets the Lean files and short documents. Other data stays on the server.",
                    ))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.catalog
                            .update(cx, |catalog, cx| catalog.get(&id, None, cx));
                    }))
            }
            State::Working(_) => {
                let id = id.clone();
                button("stop", "Stop").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.catalog.read(cx).stop(&id);
                }))
            }
            State::Ready { newer: Some(newer) } => {
                let id = id.clone();
                button("update", "Update").on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    let rev = Some(newer.rev.clone());
                    this.catalog
                        .update(cx, |catalog, cx| catalog.get(&id, rev, cx));
                }))
            }
            State::Ready { newer: None } => {
                let id = id.clone();
                button("open", "Open").on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.open_library(&id, window, cx);
                }))
            }
        };
        let look = (is_ready && repository.track != Track::Pinned).then(|| {
            let id = id.clone();
            reach::icon_button(("look", at), IconName::RotateCw, "Look for a newer version")
                .icon_size(IconSize::XSmall)
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.catalog
                        .update(cx, |catalog, cx| catalog.look_for_update(&id, cx));
                }))
        });
        let compared = is_ready && self.catalog.read(cx).changes(&repository.id).is_some();
        let changed = compared.then(|| {
            let id = id.clone();
            button("changed", "What changed").on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.what_changed(&id, window, cx);
            }))
        });
        let remove = {
            let repository = repository.clone();
            reach::icon_button(("remove", at), IconName::Trash, "Remove")
                .icon_size(IconSize::XSmall)
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.ask_to_remove(&repository, window, cx);
                }))
        };
        v_flex()
            .id(("repository", at))
            .p_3()
            .gap_1()
            .rounded_md()
            .border_1()
            .border_color(border)
            .bg(background)
            .child(
                h_flex()
                    .gap_1()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Label::new(repository.title.clone()).truncate()),
                    )
                    .children(look)
                    .child(remove)
                    .child(action),
            )
            .children(says.map(|says: SharedString| {
                Label::new(says)
                    .size(LabelSize::XSmall)
                    .color(Color::Muted)
                    .truncate()
            }))
            .children(changed.map(|button| h_flex().child(button)))
            .children(problem.map(|problem| {
                Label::new(problem)
                    .size(LabelSize::Small)
                    .color(Color::Error)
            }))
            .when(is_ready, |card| {
                card.cursor_pointer()
                    .hover(|card| card.border_color(focused))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_library(&id, window, cx);
                    }))
            })
    }

    fn lesson(&self, index: usize, scene: &Arc<Scene>, cx: &App) -> impl IntoElement {
        let (workspace, opened) = (self.workspace.clone(), scene.clone());
        let length = format!(
            "{} steps, {} s",
            scene.steps.len(),
            scene.duration.div_euclid(1000)
        );
        card(
            ("open-lesson", index),
            format!("{}. {length}", scene.title),
            cx,
        )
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
                    Stage::open(workspace, opened.clone(), Opening::Playing, window, cx);
                })
                .ok();
        })
    }
}

/// A box that can be clicked.
fn card(
    id: impl Into<gpui::ElementId>,
    name: impl Into<SharedString>,
    cx: &App,
) -> gpui::Stateful<Div> {
    let colors = cx.theme().colors();
    let focused = colors.border_focused;
    reach::pressed(id, name, cx)
        .flex()
        .flex_col()
        .p_3()
        .gap_1()
        .rounded_md()
        .border_1()
        .border_color(colors.border)
        .bg(colors.editor_background)
        .hover(move |card| card.border_color(focused))
}

fn changed_files(number: usize) -> SharedString {
    match number {
        0 => "A newer version is there. No Lean file changed.".into(),
        1 => "A newer version is there. 1 Lean file changed.".into(),
        number => format!("A newer version is there. {number} Lean files changed.").into(),
    }
}

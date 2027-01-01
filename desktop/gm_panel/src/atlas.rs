//! The Atlas: where a learner finds something to look at. It starts with the lessons and the
//! repositories; a repository opens as a library.

use std::sync::Arc;

use gm_repos::{Repository, Track};
use gm_scene::{Scene, SceneError};
use gpui::{
    Action, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyBinding, PathPromptOptions, Pixels, PromptLevel, Render, SharedString, Subscription, Task,
    WeakEntity, Window, px,
};
use project::DirectoryLister;
use ui::{Divider, Tooltip, prelude::*};
use ui_input::InputField;
use workspace::dock::{DockPosition, Panel, PanelEvent};
use workspace::{OpenPathPromptMode, Workspace};

use crate::catalog::State;
use crate::library::{LibraryView, Wish};
use crate::{
    AddRepository, AttachFolder, Catalog, LESSONS, MapView, Opening, Stage, ToggleAtlas,
    declaration,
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
    opening: Task<()>,
    /// The field for a new repository's address, while it is open.
    address: Option<Entity<InputField>>,
    workspace: WeakEntity<Workspace>,
    _changes: Subscription,
}

impl Atlas {
    pub fn new(workspace: WeakEntity<Workspace>, cx: &mut Context<Self>) -> Self {
        let catalog = Catalog::global(cx);
        Self {
            focus_handle: cx.focus_handle(),
            position: DockPosition::Left,
            lessons: LESSONS
                .iter()
                .map(|lesson| Scene::from_json(lesson).map(Arc::new))
                .collect(),
            _changes: cx.observe(&catalog, |_, _, cx| cx.notify()),
            catalog,
            library: None,
            opening: Task::ready(()),
            address: None,
            workspace,
        }
    }

    /// Shows a field for the address of a repository (`GM-REPO-6`).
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
        if self.address.take().is_none() {
            self.library = None;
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
            Wish::Animate(found) => {
                self.workspace
                    .update(cx, |_, cx| {
                        declaration::animate(shelf, found.clone(), window, cx);
                    })
                    .ok();
            }
        }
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
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.library {
            Some((library, _)) => library.clone().into_any_element(),
            None => self.home(cx).into_any_element(),
        };
        div()
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::confirm))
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
            .child(Headline::new("Atlas").size(HeadlineSize::Small))
            .child(heading("Lessons"))
            .children(lessons)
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
                            Button::new("add-address", "Add")
                                .style(ButtonStyle::Filled)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm(&menu::Confirm, window, cx);
                                })),
                        )
                        .child(Button::new("no-address", "Cancel").on_click(cx.listener(
                            |this, _, window, cx| this.cancel(&menu::Cancel, window, cx),
                        ))),
                )
                .into_any_element();
        }
        h_flex()
            .gap_2()
            .child(
                Button::new("add", "Add repository")
                    .style(ButtonStyle::Outlined)
                    .tooltip(Tooltip::for_action_title(
                        "Add by its address",
                        &AddRepository,
                    ))
                    .on_click(cx.listener(|this, _, window, cx| this.ask_for_address(window, cx))),
            )
            .child(
                Button::new("attach", "Attach folder")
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
            Button::new((name, at), label)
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
            IconButton::new(("look", at), IconName::RotateCw)
                .icon_size(IconSize::XSmall)
                .tooltip(Tooltip::text("Look for a newer version"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.catalog
                        .update(cx, |catalog, cx| catalog.look_for_update(&id, cx));
                }))
        });
        let remove = {
            let repository = repository.clone();
            IconButton::new(("remove", at), IconName::Trash)
                .icon_size(IconSize::XSmall)
                .tooltip(Tooltip::text("Remove"))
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
                        Stage::open(workspace, opened.clone(), Opening::Playing, window, cx);
                    })
                    .ok();
            })
    }
}

fn changed_files(number: usize) -> SharedString {
    match number {
        0 => "A newer version is there. No Lean file changed.".into(),
        1 => "A newer version is there. 1 Lean file changed.".into(),
        number => format!("A newer version is there. {number} Lean files changed.").into(),
    }
}

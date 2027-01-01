//! The Lens: what Lean says about the place where the cursor is. It asks Lean's own
//! requests `plainGoal` and `plainTermGoal` (`GM-LEAN-1`).

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use editor::{Editor, EditorEvent};
use gm_index::declaration_at;
use gm_lean::Goal;
use gpui::{
    Action, AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    Pixels, PromptLevel, Render, SharedString, Subscription, Task, WeakEntity, Window, px,
};
use language::{Buffer, Point, PointUtf16, ToPointUtf16 as _};
use lsp::LanguageServer;
use serde::{Deserialize, Serialize};
use settings::Settings as _;
use theme_settings::ThemeSettings;
use ui::{Divider, prelude::*};
use ui_input::InputField;
use workspace::dock::{DockPosition, Panel, PanelEvent};
use workspace::{Event, Workspace};

use super::server;
use crate::reach::{self, Label};
use crate::{AnimateDeclaration, BuildImports, Catalog, ToggleLens};

/// Waits for the cursor to rest, and for the server to have the last edit.
const PAUSE: Duration = Duration::from_millis(120);
const PATIENCE: Duration = Duration::from_secs(600);

enum PlainGoal {}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PlainGoals {
    goals: Vec<String>,
}

impl lsp::request::Request for PlainGoal {
    type Params = lsp::TextDocumentPositionParams;
    type Result = Option<PlainGoals>;
    const METHOD: &'static str = "$/lean/plainGoal";
}

enum PlainTermGoal {}

#[derive(Debug, Serialize, Deserialize)]
pub struct TermGoal {
    goal: String,
}

impl lsp::request::Request for PlainTermGoal {
    type Params = lsp::TextDocumentPositionParams;
    type Result = Option<TermGoal>;
    const METHOD: &'static str = "$/lean/plainTermGoal";
}

enum Build {}

impl lsp::notification::Notification for Build {
    type Params = lsp::TextDocumentItem;
    const METHOD: &'static str = gm_lean::BUILD;
}

/// What is known about the cursor's place.
#[derive(Default)]
struct Place {
    /// The declaration around it, such as `theorem gcd_comm`.
    name: Option<SharedString>,
    goals: Vec<Goal>,
    /// The goal of a term and not of a proof by tactics.
    of_term: bool,
    /// The cursor is in a proof, and nothing is left to show.
    done: bool,
    /// Lean has answered.
    answered: bool,
    /// Lean wants the files that this one imports to be built.
    needs_build: bool,
    /// Why there is no answer.
    advice: Option<SharedString>,
    /// The function here calls itself, so its calls can be shown.
    recursive: bool,
}

pub struct Lens {
    focus_handle: FocusHandle,
    position: DockPosition,
    pub(super) workspace: WeakEntity<Workspace>,
    editor: Option<(WeakEntity<Editor>, Subscription)>,
    place: Option<Place>,
    asking: Task<()>,
    /// What the build says, while there is one.
    pub(super) building: Option<(SharedString, Arc<AtomicBool>)>,
    /// The numbers to run a function with.
    pub(super) sample: Entity<InputField>,
    /// What went wrong with them.
    pub(super) refusal: Option<SharedString>,
    /// Folders whose code the learner allowed to run, until the app closes.
    pub(super) allowed: HashSet<PathBuf>,
    /// Opens by itself only once: for the first Lean file.
    shown: bool,
    _tabs: Option<Subscription>,
}

impl Lens {
    pub fn new(workspace: &Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tabs = cx.subscribe_in(workspace, window, |this, _, event, window, cx| {
            if matches!(event, Event::ActiveItemChanged) {
                this.follow(window, cx);
            }
        });
        let this = cx.entity();
        // The workspace is being changed here.
        window.defer(cx, move |window, cx| {
            this.update(cx, |this, cx| this.follow(window, cx));
        });
        Self {
            focus_handle: cx.focus_handle(),
            position: DockPosition::Right,
            workspace: workspace.downgrade(),
            editor: None,
            place: None,
            asking: Task::ready(()),
            building: None,
            sample: cx.new(|cx| InputField::new(window, cx, "Its inputs, such as 48 18")),
            refusal: None,
            allowed: HashSet::new(),
            shown: false,
            _tabs: Some(tabs),
        }
    }

    /// Folders whose code the learner allowed to run.
    pub(crate) fn allowed(&self) -> &HashSet<PathBuf> {
        &self.allowed
    }

    /// Watches the editor in front, if it shows Lean. Another tab, such as a stage, leaves
    /// the last one in place.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let Some(editor) = workspace.read(cx).active_item_as::<Editor>(cx) else {
            return;
        };
        let file = editor.update(cx, |editor, cx| editor.target_file_abs_path(cx));
        if !file.is_some_and(|file| file.extension().is_some_and(|end| end == "lean")) {
            self.editor = None;
            self.place = None;
            self.asking = Task::ready(());
            cx.notify();
            return;
        }
        let changes = cx.subscribe_in(&editor, window, |this, _, event, _, cx| {
            if matches!(
                event,
                EditorEvent::SelectionsChanged { .. } | EditorEvent::BufferEdited
            ) {
                this.ask(cx);
            }
        });
        self.editor = Some((editor.downgrade(), changes));
        self.ask(cx);
        if !self.shown {
            self.shown = true;
            let workspace = self.workspace.clone();
            window.defer(cx, move |window, cx| {
                workspace
                    .update(cx, |workspace, cx| workspace.open_panel::<Self>(window, cx))
                    .ok();
            });
        }
    }

    /// The file, the cursor in it, and the server that knows it.
    pub(super) fn here(&self, cx: &mut Context<Self>) -> Option<Here> {
        let editor = self.editor.as_ref()?.0.upgrade()?;
        let workspace = self.workspace.upgrade()?;
        let (buffer, anchor) = {
            let editor = editor.read(cx);
            let cursor = editor.selections.newest_anchor().head();
            let all = editor.buffer().read(cx);
            all.text_anchor_for_position(cursor, cx)?
        };
        let project = workspace.read(cx).project().clone();
        let store = project.read(cx).lsp_store();
        let server = store.update(cx, |store, cx| {
            buffer.update(cx, |buffer, cx| {
                store
                    .running_language_servers_for_local_buffer(buffer, cx)
                    .find(|(adapter, _)| adapter.name == server::NAME)
                    .map(|(_, server)| server.clone())
            })
        });
        let snapshot = buffer.read(cx).snapshot();
        let file = editor.update(cx, |editor, cx| editor.target_file_abs_path(cx))?;
        Some(Here {
            position: anchor.to_point_utf16(&snapshot),
            buffer,
            file,
            server,
        })
    }

    pub(super) fn needs_build(&self) -> bool {
        self.place.as_ref().is_some_and(|place| place.needs_build)
    }

    fn ask(&mut self, cx: &mut Context<Self>) {
        // A newer question replaces this one.
        self.asking = cx.spawn(async move |this, cx| {
            // A server may still be starting, so this looks again until there is one.
            let mut wait = PAUSE;
            loop {
                cx.background_executor().timer(wait).await;
                let Ok(Some(here)) = this.update(cx, |this, cx| this.here(cx)) else {
                    return;
                };
                let has_server = here.server.is_some();
                let Some(place) = look(here, cx).await else {
                    return;
                };
                let told = this.update(cx, |this, cx| {
                    log::debug!(
                        "the lens shows {} goals, answered: {}",
                        place.goals.len(),
                        place.answered
                    );
                    this.place = Some(place);
                    cx.notify();
                });
                if has_server || told.is_err() {
                    return;
                }
                wait = (wait * 2).min(Duration::from_secs(5));
            }
        });
    }

    /// Asks, says what it costs, and then builds what the file imports (`GM-LEAN-3`).
    pub(crate) fn build_imports(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.here(cx) else { return };
        let Some(server) = here.server.clone() else {
            return;
        };
        let folder = here
            .file
            .parent()
            .and_then(gm_lean::project)
            .map(std::path::Path::to_path_buf);
        let uses_mathlib = folder.as_ref().is_some_and(|folder| {
            std::fs::read_to_string(folder.join("lake-manifest.json"))
                .is_ok_and(|manifest| manifest.contains("\"mathlib\""))
        });
        let catalog = Catalog::global(cx);
        let owner = catalog.read(cx).owner(&here.file);
        let counting = owner.map(|(id, path)| {
            let opening = catalog.update(cx, |catalog, cx| catalog.open(&id, cx));
            cx.background_spawn(async move {
                let shelf = opening.await.ok()?;
                let module = shelf.library.module_at(&path)?;
                Some(shelf.library.everything_below(module).len())
            })
        });
        cx.spawn_in(window, async move |this, cx| {
            let count = match counting {
                Some(counting) => counting.await,
                None => None,
            };
            let size = match count {
                None => "Lean builds every file that this one needs.".to_owned(),
                Some(1) => "Lean builds one module of this library.".to_owned(),
                Some(count) => format!("Lean builds up to {count} modules of this library."),
            };
            let (mathlib, answers): (&str, &[&str]) = if uses_mathlib {
                (
                    " Mathlib's built files are fetched first: several gigabytes on disk.",
                    &["Fetch and build", "Cancel"],
                )
            } else {
                ("", &["Build", "Cancel"])
            };
            let detail = format!(
                "{size}{mathlib} A build runs the project's own code and can take long. You can stop it."
            );
            let answer = cx.update(|window, cx| {
                window.prompt(
                    PromptLevel::Info,
                    "Build what this file imports?",
                    Some(&detail),
                    answers,
                    cx,
                )
            });
            let Ok(answer) = answer else { return };
            if answer.await != Ok(0) {
                return;
            }
            if let (true, Some(folder)) = (uses_mathlib, folder)
                && !fetch_mathlib(&this, folder, cx).await
            {
                return;
            }
            this.update(cx, |this, cx| {
                let buffer = here.buffer.read(cx);
                let Ok(uri) = lsp::Uri::from_file_path(&here.file) else {
                    return;
                };
                let item = lsp::TextDocumentItem {
                    uri,
                    language_id: "lean".into(),
                    version: 0,
                    text: buffer.text(),
                };
                if let Err(error) = server.notify::<Build>(item) {
                    log::error!("the build could not start: {error}");
                }
                this.ask(cx);
            })
            .ok();
        })
        .detach();
    }
}

pub(super) struct Here {
    pub(super) buffer: Entity<Buffer>,
    pub(super) position: PointUtf16,
    pub(super) file: PathBuf,
    server: Option<Arc<LanguageServer>>,
}

async fn look(here: Here, cx: &mut gpui::AsyncApp) -> Option<Place> {
    let snapshot = here.buffer.read_with(cx, |buffer, _| buffer.snapshot());
    let needs_build = snapshot
        .diagnostics_in_range::<_, Point>(Point::zero()..snapshot.max_point(), false)
        .any(|entry| {
            let message = entry.diagnostic.message.to_string();
            message.contains("must be rebuilt") || message.contains("out of date")
        });
    let (line, file) = (here.position.row + 1, here.file.clone());
    let text = snapshot.text();
    let advised = here.server.is_none();
    let (name, recursive, advice) = cx
        .background_spawn(async move {
            let found = declaration_at(&text, line);
            let name = found.map(|found| format!("{} {}", found.kind.word(), found.name));
            let advice = advised.then(|| server::advice(&file)).flatten();
            let recursive = gm_author::calls_itself(&text, line).is_some();
            (name, recursive, advice)
        })
        .await;
    let mut place = Place {
        name: name.map(Into::into),
        needs_build,
        recursive,
        advice: advice.map(Into::into),
        ..Place::default()
    };
    let Some(server) = here.server else {
        return Some(place);
    };
    let params = lsp::TextDocumentPositionParams {
        text_document: lsp::TextDocumentIdentifier {
            uri: lsp::Uri::from_file_path(&here.file).ok()?,
        },
        position: lsp::Position::new(here.position.row, here.position.column),
    };
    let goals = server.request::<PlainGoal>(params.clone(), PATIENCE);
    let goals = goals.await.into_response();
    match goals {
        Ok(Some(found)) => {
            place.answered = true;
            place.done = found.goals.is_empty();
            place.goals = found.goals.iter().map(|goal| Goal::parse(goal)).collect();
        }
        Ok(None) => {
            let term = server.request::<PlainTermGoal>(params, PATIENCE);
            if let Ok(found) = term.await.into_response() {
                place.answered = true;
                place.of_term = found.is_some();
                place.goals = found.iter().map(|found| Goal::parse(&found.goal)).collect();
            }
        }
        // The file changed in the meantime, and the next question is on its way.
        Err(error) => log::debug!("no goal: {error}"),
    }
    Some(place)
}

/// Runs `lake exe cache get` (`GM-EXT-3`). Says whether to go on.
async fn fetch_mathlib(
    lens: &WeakEntity<Lens>,
    folder: PathBuf,
    cx: &mut gpui::AsyncWindowContext,
) -> bool {
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, mut heard) = futures::channel::mpsc::unbounded::<String>();
    let stopped = stop.clone();
    let working = cx.background_spawn(async move {
        let consent = gm_extract::Consent::given_for(&folder);
        gm_extract::Lean::new(&consent, &folder, &std::env::temp_dir(), &stopped)
            .and_then(|lean| {
                lean.fetch_mathlib(&mut |line| {
                    sender.unbounded_send(line.to_owned()).ok();
                })
            })
            .map_err(|error| error.to_string())
    });
    let say = |line: Option<String>, cx: &mut gpui::AsyncWindowContext| {
        lens.update(cx, |lens, cx| {
            lens.building = line.map(|line| (line.into(), stop.clone()));
            cx.notify();
        })
        .ok();
    };
    say(Some("Fetching Mathlib's built files…".into()), cx);
    while let Some(line) = futures::StreamExt::next(&mut heard).await {
        say(Some(line), cx);
    }
    let done = working.await;
    say(None, cx);
    if let Err(problem) = &done {
        lens.update(cx, |lens, cx| {
            if let Some(place) = &mut lens.place {
                place.advice = Some(problem.clone().into());
            }
            cx.notify();
        })
        .ok();
    }
    done.is_ok()
}

impl Focusable for Lens {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<PanelEvent> for Lens {}

impl Panel for Lens {
    fn persistent_name() -> &'static str {
        "Lens"
    }

    fn panel_key() -> &'static str {
        "GrandMathLens"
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
        px(320.)
    }

    fn icon(&self, _: &Window, _: &App) -> Option<IconName> {
        Some(IconName::Eye)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some("Lens")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(ToggleLens)
    }

    fn activation_priority(&self) -> u32 {
        // Zed's panels use small numbers, and two panels may not share one.
        101
    }
}

impl Lens {
    fn goal(&self, at: usize, goal: &Goal, count: usize, cx: &App) -> AnyElement {
        let colors = cx.theme().colors();
        let font = ThemeSettings::get_global(cx).buffer_font.clone();
        let code = |text: String, color: Color| {
            div()
                .font(font.clone())
                .text_ui_sm(cx)
                .text_color(color.color(cx))
                .child(reach::said(text.clone(), text))
        };
        let mut heading = if count > 1 {
            format!("Goal {} of {count}", at + 1)
        } else if self.place.as_ref().is_some_and(|place| place.of_term) {
            "Expected here".into()
        } else {
            "Goal".into()
        };
        if let Some(case) = &goal.case {
            heading.push_str(&format!(", case {case}"));
        }
        let given = goal.given.iter().map(|known| {
            let value = known
                .value
                .as_ref()
                .map_or_else(String::new, |value| format!(" := {value}"));
            h_flex()
                .items_start()
                .gap_2()
                .child(code(known.names.clone(), Color::Accent).flex_none())
                .child(
                    code(format!(": {}{value}", known.statement), Color::Default)
                        .flex_1()
                        .min_w_0(),
                )
        });
        v_flex()
            .gap_1()
            .child(
                Label::new(heading)
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .children(given)
            .child(
                div()
                    .mt_1()
                    .pl_2()
                    .py_1()
                    .border_l_2()
                    .border_color(colors.border_focused)
                    .child(code(format!("⊢ {}", goal.target), Color::Default)),
            )
            .into_any_element()
    }

    fn content(&self, place: &Place, cx: &App) -> Vec<AnyElement> {
        let note = |text: SharedString| {
            Label::new(text)
                .size(LabelSize::Small)
                .color(Color::Muted)
                .into_any_element()
        };
        if let Some(advice) = &place.advice {
            return vec![note(advice.clone())];
        }
        if !place.answered {
            return vec![note("Waiting for Lean…".into())];
        }
        if place.goals.is_empty() {
            let text = if place.needs_build {
                "Lean has not checked this file yet."
            } else if place.done {
                "Nothing is left to show here."
            } else {
                "No goal here. Put the cursor inside a proof."
            };
            return vec![note(text.into())];
        }
        let goals = place.goals.iter().enumerate();
        goals
            .map(|(at, goal)| self.goal(at, goal, place.goals.len(), cx))
            .collect()
    }
}

impl Render for Lens {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::reach::stay_in_tree(window, cx);
        let panel = v_flex()
            .id("lens")
            .key_context("GrandMathLens")
            .on_action(cx.listener(|this, _: &menu::Confirm, window, cx| {
                if !crate::reach::meant_for_control(&this.focus_handle, window, cx) {
                    this.run_sample(window, cx);
                }
            }))
            .track_focus(&self.focus_handle)
            .size_full()
            .overflow_y_scroll()
            .p_3()
            .gap_3()
            .bg(cx.theme().colors().panel_background)
            .child(reach::headline("Lens", HeadlineSize::Small));
        let Some(place) = &self.place else {
            return panel.child(
                Label::new("Open a Lean file to see what Lean knows about it.").color(Color::Muted),
            );
        };
        let build = (place.needs_build && self.building.is_none()).then(|| {
            v_flex()
                .gap_2()
                .child(Label::new(
                    "This file imports others that have to be built first. Nothing is built until you ask.",
                ).size(LabelSize::Small))
                .child(
                    h_flex().child(
                        reach::button("build", "Build imports…")
                            .style(ButtonStyle::Outlined)
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(BuildImports), cx);
                            }),
                    ),
                )
        });
        let building = self.building.as_ref().map(|(says, stop)| {
            let stop = stop.clone();
            h_flex()
                .gap_2()
                .child(
                    div().flex_1().min_w_0().child(
                        Label::new(says.clone())
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .truncate(),
                    ),
                )
                .child(
                    reach::button("stop-build", "Stop")
                        .on_click(move |_, _, _| stop.store(true, Ordering::Relaxed)),
                )
        });
        panel
            .children(place.name.clone().map(|name| {
                h_flex()
                    .justify_between()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(Label::new(name).truncate()))
                    .child(
                        reach::button("animate", "Animate")
                            .style(ButtonStyle::Outlined)
                            .start_icon(Icon::new(IconName::PlayFilled).size(IconSize::XSmall))
                            .on_click(|_, window, cx| {
                                window.dispatch_action(Box::new(AnimateDeclaration), cx);
                            }),
                    )
            }))
            .children(place.recursive.then(|| self.try_it(cx)))
            .children(build)
            .children(building)
            .child(Divider::horizontal())
            .children(self.content(place, cx))
    }
}

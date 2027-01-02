//! The assistant's panel (`SPECS.md`, section 8). The learner chooses what should be done,
//! sees each step, can stop it, and decides what happens with the answer (`GM-AGT-3`,
//! `GM-AGT-8`).

mod ask;
mod local;
mod local_pane;
mod prose;
mod setup;
mod view;

pub(crate) use ask::{Ask, News, Part, Place, start};
pub use local::serve_model;
pub(crate) use prose::prose;
pub(crate) use setup::ready;

use std::collections::{BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ask::{Answer, Offer};
use editor::{Editor, EditorEvent};
use futures::StreamExt as _;
use gm_ai::cases::{Confirmation, Turn};
use gm_ai::storyboard::Storyboard;
use gm_ai::{Ending, Event, ProviderId, StartError, State, Usage};
use gm_index::declaration_at;
use gm_verify::text::holes;
use gpui::{
    Action, App, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, SharedString,
    Subscription, Task, WeakEntity, Window, px,
};
use language::{Buffer, Point};
use setup::Setup;
use ui::prelude::*;
use ui_input::InputField;
use workspace::dock::{DockPosition, Panel, PanelEvent};
use workspace::{OpenOptions, OpenVisible, Workspace};

use crate::changes::Changes;
use crate::lean::{LEAN, Lens};
use crate::{Atlas, Catalog, Opening, Stage, ToggleAssistant, exercise};

/// Waits for the cursor to rest.
const PAUSE: Duration = Duration::from_millis(150);
/// The steps of a task that stay in sight.
const STEPS: usize = 8;

/// What can be asked for from this panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Ask,
    Explain,
    Find,
    Draw,
    Finish,
    Long,
    Guess,
    State,
    Claim,
    Path,
    /// Asked for where a library was updated, so it is not among the buttons.
    Changes,
}

impl Job {
    const ALL: [Self; 10] = [
        Self::Ask,
        Self::Explain,
        Self::Find,
        Self::Draw,
        Self::Finish,
        Self::Long,
        Self::Guess,
        Self::State,
        Self::Claim,
        Self::Path,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Ask => "Question",
            Self::Explain => "Explain",
            Self::Find => "Find",
            Self::Draw => "Animate",
            Self::Finish => "Finish a proof",
            Self::Long => "Long proof",
            Self::Guess => "Test a guess",
            Self::State => "Write in Lean",
            Self::Claim => "Read a claim",
            Self::Path => "Plan a path",
            Self::Changes => "What changed",
        }
    }

    fn about(self) -> &'static str {
        match self {
            Self::Ask => {
                "Answers any question about mathematics, Lean or the library. You can go on from the answer."
            }
            Self::Explain => {
                "Explains the declaration at the cursor. Every sentence names its source."
            }
            Self::Find => "Finds results in the library by what they say.",
            Self::Draw => "Makes an animation. You can then ask for changes.",
            Self::Finish => "Writes the proof for the sorry at the cursor. Lean checks it.",
            Self::Long => {
                "Splits a hard proof into lemmas and works on them one by one. It pauses often, and what is proved is kept."
            }
            Self::Guess => "Looks for a proof or a counterexample. Lean checks either.",
            Self::State => "Writes your claim as a Lean statement, and reads it back to you.",
            Self::Claim => {
                "Lays out what a theorem says, what the repository says, and what was checked."
            }
            Self::Path => "Plans the topics from what you know to what you want to understand.",
            Self::Changes => "Compares a library with its last version.",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Ask => "What do you want to know?",
            Self::Explain => "A question about it, if you have one",
            Self::Find => "What should it say?",
            Self::Draw => "What should it show?",
            Self::Finish | Self::Long => "An idea for the proof, if you have one",
            Self::Guess => "(n : Nat) : n ≤ n * n",
            Self::State => "Your claim, in your own words",
            Self::Claim => "The full name of another theorem",
            Self::Path => "What do you want to understand?",
            Self::Changes => "",
        }
    }

    /// An exercise is for the learner to solve (`GM-AGT-32`).
    fn writes_proofs(self) -> bool {
        matches!(self, Self::Finish | Self::Long)
    }
}

/// The Lean file that the learner looked at last, and the place in it.
#[derive(Clone)]
struct Here {
    buffer: Entity<Buffer>,
    file: Option<PathBuf>,
    declaration: Option<String>,
    /// The number and the line of the nearest `sorry` in the same declaration.
    hole: Option<(usize, usize)>,
}

impl Here {
    fn in_exercise(&self) -> bool {
        let file = self.file.as_ref();
        file.is_some_and(|file| file.starts_with(exercise::folder()))
    }
}

impl Work {
    fn new(job: Job, listening: Task<()>) -> Self {
        Self {
            job,
            question: None,
            steps: VecDeque::new(),
            used: Usage::none(),
            started: Instant::now(),
            took: None,
            stop: None,
            result: None,
            folder: None,
            buffer: None,
            read_only: false,
            taken: Vec::new(),
            _listening: listening,
        }
    }

    /// Nothing was sent to a model.
    fn is_free(&self) -> bool {
        self.result.is_some() && self.used == Usage::none()
    }
}

/// What the learner asked for last.
struct Work {
    job: Job,
    /// The words of an open question, which leave the field once they are answered.
    question: Option<String>,
    steps: VecDeque<SharedString>,
    used: Usage,
    started: Instant,
    /// The time it took, once it has ended.
    took: Option<Duration>,
    stop: Option<Arc<dyn Fn() + Send + Sync>>,
    result: Option<Result<Answer, Ending>>,
    /// Where the links of the answer lead.
    folder: Option<PathBuf>,
    /// The file that a proof belongs to.
    buffer: Option<Entity<Buffer>>,
    /// That file belongs to a library (rule 8, `GM-AGT-8`).
    read_only: bool,
    /// The offers that the learner has taken.
    taken: Vec<usize>,
    _listening: Task<()>,
}

pub struct Assistant {
    focus_handle: FocusHandle,
    position: DockPosition,
    workspace: WeakEntity<Workspace>,
    job: Job,
    words: Entity<InputField>,
    setup: Option<Entity<Setup>>,
    editor: Option<(WeakEntity<Editor>, Subscription)>,
    here: Option<Here>,
    looking: Task<()>,
    work: Option<Work>,
    ticking: Task<()>,
    /// The scene that the next wish changes.
    earlier: Option<Storyboard>,
    /// The conversation of open questions, and who has seen it.
    talk: Vec<Turn>,
    talked_with: Option<ProviderId>,
    /// Why nothing was asked.
    refusal: Option<SharedString>,
    _tabs: Subscription,
}

impl Assistant {
    pub fn new(workspace: &Entity<Workspace>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let tabs = cx.subscribe_in(workspace, window, |this, _, event, window, cx| {
            if matches!(event, workspace::Event::ActiveItemChanged) {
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
            job: Job::Ask,
            words: cx.new(|cx| InputField::new(window, cx, Job::Ask.placeholder())),
            setup: None,
            editor: None,
            here: None,
            looking: Task::ready(()),
            work: None,
            ticking: Task::ready(()),
            earlier: None,
            talk: Vec::new(),
            talked_with: None,
            refusal: None,
            _tabs: tabs,
        }
    }

    /// Watches the Lean file in front. Another tab, such as a stage, leaves the last one.
    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(workspace) = self.workspace.upgrade() else {
            return;
        };
        let Some(editor) = workspace.read(cx).active_item_as::<Editor>(cx) else {
            return;
        };
        let buffer = editor.read(cx).buffer().read(cx).as_singleton();
        let is_lean = buffer.is_some_and(|buffer| {
            let file = editor.update(cx, |editor, cx| editor.target_file_abs_path(cx));
            let language = buffer.read(cx).language();
            language.is_some_and(|language| language.name().as_ref() == LEAN)
                || file.is_some_and(|file| file.extension().is_some_and(|end| end == "lean"))
        });
        if !is_lean {
            return;
        }
        let changes = cx.subscribe_in(&editor, window, |this, _, event, _, cx| {
            if matches!(
                event,
                EditorEvent::SelectionsChanged { .. } | EditorEvent::BufferEdited
            ) {
                this.look(cx);
            }
        });
        self.editor = Some((editor.downgrade(), changes));
        self.look(cx);
    }

    /// Finds the declaration and the `sorry` at the cursor.
    fn look(&mut self, cx: &mut Context<Self>) {
        // A newer place replaces this one.
        self.looking = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            let Ok(Some((buffer, file, text, line))) = this.update(cx, |this, cx| {
                let editor = this.editor.as_ref()?.0.upgrade()?;
                let buffer = editor.read(cx).buffer().read(cx).as_singleton()?;
                editor.update(cx, |editor, cx| {
                    let snapshot = editor.display_snapshot(cx);
                    let cursor = editor.selections.newest::<Point>(&snapshot).head();
                    let file = editor.target_file_abs_path(cx);
                    Some((buffer, file, editor.text(cx), cursor.row + 1))
                })
            }) else {
                return;
            };
            let (declaration, hole) = cx.background_spawn(async move { place(&text, line) }).await;
            this.update(cx, |this, cx| {
                this.here = Some(Here {
                    buffer,
                    file,
                    declaration,
                    hole,
                });
                cx.notify();
            })
            .ok();
        });
    }

    fn choose(&mut self, job: Job, window: &mut Window, cx: &mut Context<Self>) {
        self.job = job;
        self.refusal = None;
        if job != Job::Draw {
            self.earlier = None;
        }
        let editor = self.words.read(cx).editor().clone();
        editor.set_placeholder_text(job.placeholder(), window, cx);
        editor.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Whether the last file is an exercise, in which the assistant is only the tutor.
    fn in_exercise(&self) -> bool {
        self.here.as_ref().is_some_and(Here::in_exercise)
    }

    /// What the learner's words and the cursor ask for, or what is missing.
    fn wish(&self, cx: &App) -> Result<Ask, &'static str> {
        let words = self.words.read(cx).text(cx).trim().to_owned();
        let some = |words: String| (!words.is_empty()).then_some(words);
        let here = self.here.as_ref();
        let at_cursor = here.and_then(|here| here.declaration.clone());
        let hole = || {
            let here = here.ok_or("Open a Lean file first.")?;
            let (hole, _) = here
                .hole
                .ok_or("Put the cursor in a proof with a sorry first.")?;
            if here.in_exercise() {
                return Err("An exercise is yours to solve. Its lesson has hints.");
            }
            Ok((here.buffer.read(cx).text(), hole))
        };
        Ok(match self.job {
            Job::Ask => Ask::Question {
                words: some(words).ok_or("Write your question first.")?,
                earlier: self.talk.clone(),
                at_cursor,
                in_exercise: self.in_exercise(),
            },
            Job::Explain => match at_cursor {
                Some(name) => Ask::Explain {
                    name,
                    question: some(words),
                },
                None => Ask::Explain {
                    name: some(words)
                        .ok_or("Put the cursor on a declaration, or write its full name.")?,
                    question: None,
                },
            },
            Job::Find => Ask::Find {
                words: some(words).ok_or("Say what the result should say.")?,
                goal: hole().ok(),
            },
            Job::Draw => Ask::Draw {
                wish: some(words).ok_or("Say what the animation should show.")?,
                name: at_cursor.filter(|_| self.earlier.is_none()),
                earlier: self.earlier.clone(),
            },
            Job::Finish => {
                let (source, hole) = hole()?;
                Ask::Finish {
                    source,
                    hole,
                    wish: some(words),
                }
            }
            Job::Long => {
                let (source, hole) = hole()?;
                let plan = ask::plan_file(&source, hole);
                Ask::Long { source, hole, plan }
            }
            Job::Guess => Ask::Guess {
                statement: some(words).ok_or("Write the statement in Lean, without its proof.")?,
            },
            Job::State => Ask::State {
                words: some(words).ok_or("Write your claim first.")?,
            },
            Job::Claim => Ask::Claim {
                name: some(words)
                    .or(at_cursor)
                    .ok_or("Put the cursor on a theorem, or write its full name.")?,
            },
            Job::Changes => return Err("Press What changed at a library in the Atlas."),
            Job::Path => Ask::Path {
                goal: some(words).ok_or("Say what you want to understand.")?,
            },
        })
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_working() {
            return;
        }
        match self.wish(cx) {
            Ok(ask) => self.begin(ask, window, cx),
            Err(missing) => {
                self.refusal = Some(missing.into());
                cx.notify();
            }
        }
    }

    fn is_working(&self) -> bool {
        self.work.as_ref().is_some_and(|work| work.result.is_none())
    }

    /// Starts a task. Nothing else in the app does (`GM-AGT-5`).
    fn begin(&mut self, mut ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        self.refusal = None;
        let (job, about) = match &ask {
            Ask::Changes { repository, .. } => (Job::Changes, Some(repository.clone())),
            _ => (self.job, None),
        };
        let placing = self.place(about, cx);
        let here = self.here.as_ref();
        let buffer = here.map(|here| here.buffer.clone());
        let read_only = here
            .and_then(|here| here.file.as_deref())
            .is_some_and(|file| {
                let catalog = Catalog::global(cx);
                catalog.read(cx).owner(file).is_some()
            });
        let limited = ask.clone();
        let readying = ready(move |settings| limited.limit(settings), cx);
        let case = ask.case();
        let question = match &ask {
            Ask::Question { words, .. } => Some(words.clone()),
            _ => None,
        };
        let listening = cx.spawn_in(window, async move |this, cx| {
            let assistant = match readying.await {
                Ok(assistant) => assistant,
                Err(problem) => {
                    this.update_in(cx, |this, window, cx| {
                        this.cannot_start(problem, window, cx)
                    })
                    .ok();
                    return;
                }
            };
            if let Ask::Question { earlier, .. } = &mut ask {
                let provider = assistant.provider();
                this.update(cx, |this, _| this.talk_with(provider, earlier))
                    .ok();
            }
            let (place, folder, may_run) = placing.await;
            let mut news = start(assistant, ask, place, may_run);
            this.update(cx, |this, _| {
                if let Some(work) = &mut this.work {
                    work.folder = folder;
                }
            })
            .ok();
            while let Some(news) = news.next().await {
                let heard = this.update_in(cx, |this, window, cx| {
                    this.hear(news, cx);
                    this.clear_answered(window, cx);
                });
                if heard.is_err() {
                    return;
                }
            }
        });
        // A small model may be silent for a minute, and the time and its state should move.
        self.ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let shown = this.update(cx, |this, cx| {
                    cx.notify();
                    this.is_working()
                });
                if !shown.unwrap_or(false) {
                    return;
                }
            }
        });
        log::debug!("the assistant starts: {case}");
        self.work = Some(Work {
            question,
            buffer,
            read_only,
            ..Work::new(job, listening)
        });
        cx.notify();
    }

    /// Shows what the last update of a repository changed (A13). No model is asked, so this
    /// needs no key (`GM-AGT-6`).
    pub(crate) fn what_changed(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.is_working() {
            self.refusal = Some("Stop the task first, or wait for it.".into());
            return cx.notify();
        }
        let catalog = Catalog::global(cx);
        let Some(file) = catalog.read(cx).changes(id) else {
            return;
        };
        let opening = catalog.update(cx, |catalog, cx| catalog.open(id, cx));
        let id = id.to_owned();
        let listening = cx.spawn(async move |this, cx| {
            let goals = opening.await.map(|shelf| {
                let names = shelf.goals.iter().map(|goal| goal.name.clone());
                names.collect::<BTreeSet<String>>()
            });
            let goals = goals.unwrap_or_default();
            let read = cx.background_spawn(async move {
                let changes = Changes::open(&file)?;
                Ok::<_, String>(Answer::changed(id, &changes, &goals))
            });
            let result = read.await.map_err(|why| Ending {
                state: State::Failed,
                why,
            });
            this.update(cx, |this, cx| {
                this.hear(News::Done(Box::new(result), Usage::none()), cx);
            })
            .ok();
        });
        (self.setup, self.refusal) = (None, None);
        self.work = Some(Work::new(Job::Changes, listening));
        cx.notify();
    }

    /// The library that the question is about: the one it names, that of the file, or the one
    /// in the Atlas.
    fn place(
        &self,
        about: Option<String>,
        cx: &mut Context<Self>,
    ) -> Task<(Place, Option<PathBuf>, bool)> {
        let here = self.here.clone();
        let file = here.as_ref().and_then(|here| here.file.clone());
        let catalog = Catalog::global(cx);
        let owner = file
            .as_deref()
            .and_then(|file| catalog.read(cx).owner(file));
        let id = about.or(owner.map(|(id, _)| id));
        let opening = id.map(|id| catalog.update(cx, |catalog, cx| catalog.open(&id, cx)));
        let workspace = self.workspace.upgrade();
        let workspace = workspace.as_ref().map(|workspace| workspace.read(cx));
        let shown = workspace
            .and_then(|workspace| workspace.panel::<Atlas>(cx))
            .and_then(|atlas| atlas.read(cx).shelf(cx));
        let allowed = workspace
            .and_then(|workspace| workspace.panel::<Lens>(cx))
            .map(|lens| lens.read(cx).allowed().clone())
            .unwrap_or_default();
        let text = here.map(|here| here.buffer.read(cx).text());
        cx.background_spawn(async move {
            let (place, folder) = if let Some(opening) = opening
                && let Ok(shelf) = opening.await
            {
                let folder = shelf.library.folder().to_path_buf();
                (Place::Shelf(shelf), Some(folder))
            } else if let Some(text) = text {
                let folder = file.as_deref().and_then(Path::parent);
                match folder.and_then(gm_lean::project) {
                    Some(folder) => (
                        Place::Folder(folder.to_path_buf()),
                        Some(folder.to_path_buf()),
                    ),
                    None => {
                        let name = file.as_deref().and_then(Path::file_name);
                        let name = name.map_or("Untitled.lean".into(), |name| {
                            name.to_string_lossy().into_owned()
                        });
                        (Place::File { name, text }, folder.map(Path::to_path_buf))
                    }
                }
            } else if let Some(shelf) = shown {
                let folder = shelf.library.folder().to_path_buf();
                (Place::Shelf(shelf), Some(folder))
            } else {
                (Place::Nothing, None)
            };
            let may_run = folder
                .as_ref()
                .is_some_and(|folder| allowed.contains(folder));
            (place, folder, may_run)
        })
    }

    fn cannot_start(&mut self, problem: StartError, window: &mut Window, cx: &mut Context<Self>) {
        log::debug!("the assistant cannot start: {problem}");
        self.work = None;
        self.refusal = Some(format!("Before the first question: {problem}.").into());
        self.show_setup(window, cx);
    }

    fn show_setup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.entity().downgrade();
        self.setup = Some(cx.new(|cx| Setup::new(panel, window, cx)));
        cx.notify();
    }

    fn close_setup(&mut self, cx: &mut Context<Self>) {
        self.setup = None;
        self.refusal = None;
        cx.notify();
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        let Some(work) = &mut self.work else {
            return;
        };
        match news {
            News::Stop(stop) => work.stop = Some(stop),
            News::Event(Event::Replied { used, .. }) => work.used = used,
            News::Event(event) => {
                if let Some(step) = said(&event) {
                    work.steps.push_back(step.into());
                    if work.steps.len() > STEPS {
                        work.steps.pop_front();
                    }
                }
            }
            News::Done(result, used) => {
                work.used = used;
                work.took = Some(work.started.elapsed());
                match result.as_ref() {
                    Ok(answer) => log::debug!(
                        "the assistant answered with {} parts and {} offers",
                        answer.parts.len(),
                        answer.offers.len()
                    ),
                    Err(ending) => log::debug!("the assistant ended: {ending}"),
                }
                self.earlier = None;
                if let Ok(Answer {
                    turn: Some(turn), ..
                }) = result.as_ref()
                {
                    self.talk.push(turn.clone());
                    log::debug!("the conversation has {} questions", self.talk.len());
                }
                work.result = Some(*result);
            }
        }
        cx.notify();
    }

    /// What was asked of one provider is not sent to another. Above all, a conversation with
    /// Local AI stays on this computer (`GM-LOC-2`).
    fn talk_with(&mut self, provider: ProviderId, earlier: &mut Vec<Turn>) {
        if self.talked_with.replace(provider) != Some(provider) {
            self.talk.clear();
            earlier.clear();
        }
    }

    fn forget_talk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        log::debug!("a new conversation");
        self.talk.clear();
        self.work = None;
        self.choose(Job::Ask, window, cx);
    }

    /// Makes room for the next question, unless the learner has begun to write it.
    fn clear_answered(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(work) = self.work.as_mut() else {
            return;
        };
        if !matches!(work.result, Some(Ok(_))) {
            return;
        }
        // It is shown above its answer.
        let asked = work.question.as_deref().unwrap_or_default();
        if !asked.is_empty() && self.words.read(cx).text(cx).trim() == asked {
            self.words.update(cx, |words, cx| words.clear(window, cx));
        }
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        if let Some(work) = &mut self.work {
            match &work.stop {
                Some(stop) => stop(),
                // It was still getting ready.
                None => {
                    work.result = Some(Err(Ending {
                        state: State::Stopped,
                        why: "You stopped it.".into(),
                    }));
                    work._listening = Task::ready(());
                }
            }
            cx.notify();
        }
    }

    /// Does what the learner chose to do with the answer (`GM-AGT-8`).
    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(work) = &mut self.work else { return };
        let Some(Ok(answer)) = &work.result else {
            return;
        };
        let Some(offer) = answer.offers.get(at).cloned() else {
            return;
        };
        let taken = match offer {
            Offer::Play(scene, _) => {
                self.workspace
                    .update(cx, |workspace, cx| {
                        Stage::open(workspace, scene, Opening::Beside, window, cx);
                    })
                    .ok();
                Ok(())
            }
            Offer::Replace { before, after } => match &work.buffer {
                Some(buffer) => replace(buffer, &before, &after, cx),
                None => Err("The file is not open any more.".to_owned()),
            },
            Offer::File {
                name,
                text,
                confirmed,
            } => confirmed
                .map_or(Ok(()), |confirmed| keep(&confirmed))
                .map(|()| self.open_text(name, text, window, cx)),
            Offer::GoOn(ask) => return self.begin(*ask, window, cx),
        };
        match taken {
            Ok(()) => {
                log::debug!("the learner took offer {at}");
                if let Some(work) = &mut self.work {
                    work.taken.push(at);
                }
            }
            Err(problem) => self.refusal = Some(problem.into()),
        }
        cx.notify();
    }

    fn change(&mut self, story: Storyboard, window: &mut Window, cx: &mut Context<Self>) {
        self.choose(Job::Draw, window, cx);
        self.words.update(cx, |words, cx| words.clear(window, cx));
        self.earlier = Some(story);
    }

    /// Opens text as a new file, which the learner can save or throw away.
    fn open_text(&self, name: String, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = self.workspace.clone();
        let lean = Path::new(&name)
            .extension()
            .is_some_and(|end| end == "lean");
        let Some(languages) = workspace
            .read_with(cx, |workspace, _| workspace.app_state().languages.clone())
            .ok()
        else {
            return;
        };
        let language = languages.language_for_name(if lean { LEAN } else { "TOML" });
        window
            .spawn(cx, async move |cx| {
                let language = language.await.ok();
                workspace
                    .update_in(cx, |workspace, window, cx| {
                        let project = workspace.project().clone();
                        let buffer = project.update(cx, |project, cx| {
                            project.create_local_buffer(&text, language, false, cx)
                        });
                        let editor =
                            cx.new(|cx| Editor::for_buffer(buffer, Some(project), window, cx));
                        let item = Box::new(editor);
                        workspace.add_item_to_active_pane(item, None, true, window, cx);
                    })
                    .ok();
            })
            .detach();
    }

    /// Opens the place that a sentence rests on.
    fn open_link(&self, path: &str, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self.work.as_ref().and_then(|work| work.folder.as_ref());
        let Some(file) = folder.map(|folder| folder.join(path)) else {
            return;
        };
        let options = OpenOptions {
            visible: Some(OpenVisible::None),
            ..OpenOptions::default()
        };
        let opening = self.workspace.update(cx, |workspace, cx| {
            workspace.open_abs_path(file, options, window, cx)
        });
        let Ok(opening) = opening else { return };
        let row = u32::try_from(line.saturating_sub(1)).unwrap_or_default();
        cx.spawn_in(window, async move |this, cx| {
            let opened = match opening.await {
                Ok(item) => cx.update(|window, cx| {
                    if let Some(editor) = item.downcast::<Editor>() {
                        editor.update(cx, |editor, cx| {
                            editor.go_to_singleton_buffer_point(Point::new(row, 0), window, cx);
                        });
                    }
                }),
                Err(error) => Err(error),
            };
            if let Err(error) = opened {
                this.update(cx, |this, cx| {
                    this.refusal = Some(format!("The source could not open: {error}").into());
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
    }

    /// Opens the record of the last exchange (`GM-AGT-3`).
    fn open_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = setup::newest_record() else {
            self.refusal = Some("There is no record of an exchange yet.".into());
            return cx.notify();
        };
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
}

/// The declaration at a line, and the nearest `sorry` in it.
fn place(text: &str, line: u32) -> (Option<String>, Option<(usize, usize)>) {
    let Some(found) = declaration_at(text, line) else {
        return (None, None);
    };
    let of_same = |at: usize| {
        let at = u32::try_from(at).unwrap_or(u32::MAX);
        declaration_at(text, at).is_some_and(|other| other.line == found.line)
    };
    let hole = holes(text)
        .into_iter()
        .enumerate()
        .filter(|(_, hole)| of_same(hole.line))
        .min_by_key(|(_, hole)| hole.line.abs_diff(line as usize))
        .map(|(number, hole)| (number, hole.line));
    (Some(found.name), hole)
}

/// Puts a proof into the file as one edit, which one undo takes back. A file that has
/// changed since is left alone.
fn replace(buffer: &Entity<Buffer>, before: &str, after: &str, cx: &mut App) -> Result<(), String> {
    buffer.update(cx, |buffer, cx| {
        if buffer.text() != before {
            return Err("The file has changed since you asked. Ask again.".to_owned());
        }
        let (range, text) = difference(before, after);
        buffer.start_transaction();
        buffer.edit([(range, text)], None, cx);
        buffer.end_transaction(cx);
        Ok(())
    })
}

/// The one range that differs, and what belongs there.
fn difference<'a>(before: &str, after: &'a str) -> (std::ops::Range<usize>, &'a str) {
    let same = |(one, other): &((usize, char), (usize, char))| one.1 == other.1;
    let start = before
        .char_indices()
        .zip(after.char_indices())
        .take_while(same)
        .last()
        .map_or(0, |((at, letter), _)| at + letter.len_utf8());
    let end: usize = before[start..]
        .chars()
        .rev()
        .zip(after[start..].chars().rev())
        .take_while(|(one, other)| one == other)
        .map(|(letter, _)| letter.len_utf8())
        .sum();
    (start..before.len() - end, &after[start..after.len() - end])
}

/// Keeps the learner's word that a statement says what they meant (`GM-AGT-31`).
fn keep(confirmed: &Confirmation) -> Result<(), String> {
    let text = serde_json::to_string(confirmed).map_err(|error| error.to_string())?;
    let file = paths::data_dir().join("confirmations.jsonl");
    let write = || -> std::io::Result<()> {
        use std::io::Write as _;
        std::fs::create_dir_all(paths::data_dir())?;
        let mut options = std::fs::OpenOptions::new();
        writeln!(options.create(true).append(true).open(file)?, "{text}")
    };
    write().map_err(|error| format!("Your confirmation could not be kept: {error}"))
}

/// One step of a task, for the learner.
pub(crate) fn said(event: &Event) -> Option<String> {
    let line = match event {
        Event::Asking { request: 1 } => "Asks the model".into(),
        Event::Asking { .. } => "Goes on".into(),
        Event::Replied { .. } | Event::ToolDone { failed: false, .. } => return None,
        Event::Waiting { seconds } => format!("The provider is busy. Waits {seconds} s"),
        Event::Tool { name, input } => format!("{} {input}", name.replace('_', " ")),
        Event::ToolDone { name, .. } => format!("{} did not work", name.replace('_', " ")),
        Event::SentBack { why } => format!("Not accepted: {why}"),
        Event::Note { text } => text.clone(),
    };
    let line = line.lines().next().unwrap_or_default();
    Some(line.chars().take(200).collect())
}

/// Tokens, and money if the price is known (`GM-AGT-4`).
fn spent(used: Usage) -> String {
    let input = used.input + used.cache_read + used.cache_write;
    let tokens = format!("{input} tokens in, {} out", used.output);
    match used.cost_micros {
        // Local AI, or an answer that code found.
        Some(0) => format!("{tokens}, no cost"),
        Some(micros) => {
            let (dollars, rest) = (micros / 1_000_000, micros % 1_000_000 / 100);
            format!("{tokens}, about ${dollars}.{rest:04}")
        }
        None => format!("{tokens}, price not known"),
    }
}

impl Focusable for Assistant {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl EventEmitter<PanelEvent> for Assistant {}

impl Panel for Assistant {
    fn persistent_name() -> &'static str {
        "Assistant"
    }

    fn panel_key() -> &'static str {
        "GrandMathAssistant"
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
        px(360.)
    }

    fn icon(&self, _: &Window, _: &App) -> Option<IconName> {
        Some(IconName::Sparkle)
    }

    fn icon_tooltip(&self, _: &Window, _: &App) -> Option<&'static str> {
        Some("Assistant")
    }

    fn toggle_action(&self) -> Box<dyn Action> {
        Box::new(ToggleAssistant)
    }

    fn activation_priority(&self) -> u32 {
        // Zed's panels use small numbers, and two panels may not share one.
        102
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_finds_its_declaration_and_the_nearest_sorry_in_it() {
        let text = "theorem a : True := by\n  sorry\n\ntheorem b : True ∧ True := by\n  constructor\n  · sorry\n  · sorry\n";
        assert_eq!(place(text, 1), (Some("a".into()), Some((0, 2))));
        assert_eq!(place(text, 4), (Some("b".into()), Some((1, 6))));
        assert_eq!(place(text, 7), (Some("b".into()), Some((2, 7))));
        assert_eq!(place("import Lean\n", 1), (None, None));
    }

    #[test]
    fn only_what_differs_is_replaced() {
        for (before, after) in [
            ("t := by\n  sorry\n", "t := by\n  exact ⟨rfl, rfl⟩\n"),
            ("aa", "a"),
            ("a", "aa"),
            ("⟨⟩", "⟨⟩"),
            ("", "x"),
        ] {
            let (range, text) = difference(before, after);
            let mut made = before.to_owned();
            made.replace_range(range, text);
            assert_eq!(made, after);
        }
    }

    #[test]
    fn a_step_is_one_short_line() {
        let step = said(&Event::SentBack {
            why: format!("{}\nmore", "x".repeat(500)),
        });
        assert_eq!(step.unwrap().chars().count(), 200);
        let quiet = Event::ToolDone {
            name: "search".into(),
            failed: false,
        };
        assert_eq!(said(&quiet), None);
    }
}

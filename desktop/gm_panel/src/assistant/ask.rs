//! What the learner can ask for, and the work behind it. It runs on a thread of its own,
//! because a task can take minutes and waits for Lean.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gm_ai::cases::{
    self, Blueprint, ClaimFacts, Confirmation, Draft, Find, Guess, Hint, LemmaState, Level,
    Progress, Sentence, Subject, TopicKind, Tutor,
};
use gm_ai::library::{Folder, Library, Origin};
use gm_ai::storyboard::Storyboard;
use gm_ai::{Assistant, Checker, Desk, Ending, Event, Settings, Task, Usage};
use gm_author::Provenance;
use gm_desk::{Indexed, Templates, Tracer};
use gm_extract::Consent;
use gm_scene::Scene;
use gm_verify::text::Signature;
use gm_verify::{Project, Verdict};

use crate::catalog::Shelf;
use crate::exercise;

/// The output tokens that a long proof may use in all, over its turns.
const LONG_PROOF_TOKENS: u64 = 2_000_000;

#[derive(Clone, Debug)]
pub(crate) enum Ask {
    Explain {
        name: String,
        question: Option<String>,
    },
    Find {
        words: String,
        goal: Option<(String, usize)>,
    },
    Draw {
        wish: String,
        name: Option<String>,
        earlier: Option<Storyboard>,
    },
    Finish {
        source: String,
        hole: usize,
        wish: Option<String>,
    },
    Long {
        source: String,
        hole: usize,
        plan: PathBuf,
    },
    Guess {
        statement: String,
    },
    State {
        words: String,
    },
    Claim {
        name: String,
    },
    Path {
        goal: String,
    },
    ExplainBack {
        topic: String,
        points: Vec<String>,
        words: String,
    },
    /// The next hint for an exercise, which the tutor gives out in order (`GM-AGT-32`).
    Hint {
        tutor: Box<Tutor>,
        attempt: String,
        lean_says: String,
    },
}

/// Where the assistant may look.
#[derive(Clone)]
pub(crate) enum Place {
    Shelf(Arc<Shelf>),
    /// A Lean project of the learner that is not in the Atlas.
    Folder(PathBuf),
    /// One file that belongs to no project.
    File {
        name: String,
        text: String,
    },
    Nothing,
}

/// One piece of an answer, in order.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Part {
    Heading(String),
    Text(String),
    Code(String),
    /// Something the learner should know before they trust the rest.
    Careful(String),
    /// What Lean has decided, and with which axioms.
    Checked(String),
    Link(Link),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Link {
    pub name: String,
    /// The path from the repository's folder, and the line.
    pub place: Option<(String, usize)>,
}

/// What the learner can do with an answer. Nothing happens before they do (`GM-AGT-8`).
#[derive(Clone, Debug)]
pub(crate) enum Offer {
    Play(Arc<Scene>, Option<Storyboard>),
    /// A file of the learner as it was, and with the proof in it.
    Replace {
        before: String,
        after: String,
    },
    /// A new file, for the learner to keep or throw away.
    File {
        name: String,
        text: String,
        confirmed: Option<Confirmation>,
    },
    GoOn(Box<Ask>),
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Answer {
    pub parts: Vec<Part>,
    pub offers: Vec<Offer>,
    pub hint: Option<(Hint, Tutor)>,
}

pub(crate) enum News {
    /// The way to stop the task.
    Stop(Arc<dyn Fn() + Send + Sync>),
    Event(Event),
    Done(Box<Result<Answer, Ending>>, Usage),
}

/// Starts the work and gives back its news. Dropping them does not stop it.
pub(crate) fn start(
    assistant: Assistant,
    ask: Ask,
    place: Place,
    may_run: bool,
) -> UnboundedReceiver<News> {
    let (sender, receiver) = unbounded();
    let failed = sender.clone();
    let work = move || {
        let events = sender.clone();
        let mut task = assistant.task(ask.case(), move |event| tell(&events, News::Event(event)));
        let token = task.stop_token();
        tell(&sender, News::Stop(Arc::new(move || token.cancel())));
        let result = gm_ai::block_on(task.run(async |task| {
            let (desk, missing) = desk(&place, may_run).await;
            if let Some(missing) = missing {
                task.note(missing);
            }
            answer(task, &desk, &ask).await
        }));
        let result = result.unwrap_or_else(|error| {
            Err(Ending {
                state: gm_ai::State::Failed,
                why: error.to_string(),
            })
        });
        tell(&sender, News::Done(Box::new(result), task.usage()));
    };
    let started = std::thread::Builder::new().name("assistant".into());
    if let Err(error) = started.spawn(work) {
        let ending = Ending {
            state: gm_ai::State::Failed,
            why: error.to_string(),
        };
        tell(&failed, News::Done(Box::new(Err(ending)), Usage::none()));
    }
    receiver
}

/// The panel may be gone; then nobody listens.
fn tell(to: &UnboundedSender<News>, news: News) {
    to.unbounded_send(news).ok();
}

async fn desk(place: &Place, may_run: bool) -> (Desk, Option<String>) {
    let empty =
        || -> Arc<dyn Library> { Arc::new(Folder::from_files(Origin::default(), BTreeMap::new())) };
    let indexed = match place {
        Place::Shelf(shelf) => Some(Indexed::new(shelf.library.clone(), shelf.from.clone())),
        Place::Folder(folder) => {
            let name = folder.file_name();
            let from = Provenance {
                repo: name.map(|name| name.to_string_lossy().into_owned()),
                ..Provenance::default()
            };
            Indexed::read(folder, from).ok()
        }
        Place::File { .. } | Place::Nothing => None,
    };
    let folder = match place {
        Place::Shelf(shelf) => Some(shelf.library.folder().to_path_buf()),
        Place::Folder(folder) => Some(folder.clone()),
        Place::File { .. } | Place::Nothing => None,
    };
    let (library, author): (Arc<dyn Library>, Templates) = match (indexed, place) {
        (Some(indexed), _) => {
            let indexed = Arc::new(indexed);
            let tracer = folder.as_deref().filter(|_| may_run).map(tracer);
            (indexed.clone(), Templates::new(Some(indexed), tracer))
        }
        (None, Place::File { name, text }) => {
            let files = BTreeMap::from([(name.clone(), text.clone())]);
            let file = Folder::from_files(Origin::default(), files);
            (Arc::new(file), Templates::default())
        }
        (None, _) => (empty(), Templates::default()),
    };
    // Without a project of its own, a statement is checked with Lean's own library.
    let project = match folder.as_deref().map(Project::open) {
        Some(Ok(project)) => Ok(project),
        _ => exercise::project(),
    };
    let lean = match project {
        Ok(project) => exercise::lean(project).await,
        Err(why) => Err(why),
    };
    let (lean, missing) = match lean {
        Ok(lean) => (Some(Arc::new(lean) as Arc<dyn Checker>), None),
        Err(why) => (None, Some(format!("Lean is not available: {why}"))),
    };
    let desk = Desk {
        library,
        lean,
        author: Some(Arc::new(author)),
    };
    (desk, missing)
}

/// Lean for the calls of a recursion. Used only after the learner allowed this folder's code
/// to run (`GM-EXT-5`).
fn tracer(folder: &Path) -> Tracer {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let folder = folder.to_path_buf();
    Box::new(move |module, function, arguments| {
        let scratch = std::env::temp_dir().join("grandmath-trace");
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        gm_extract::Lean::new(&Consent::given_for(&folder), &folder, &scratch, &NEVER)
            .and_then(|lean| lean.trace(module, function, &arguments))
            .map_err(|error| error.to_string())
    })
}

impl Ask {
    /// The name of the use case in the record of the exchange.
    pub fn case(&self) -> &'static str {
        match self {
            Self::Explain { .. } => "explain",
            Self::Find { .. } => "find",
            Self::Draw { .. } => "draw",
            Self::Finish { .. } => "finish",
            Self::Long { .. } => "long",
            Self::Guess { .. } => "guess",
            Self::State { .. } => "state",
            Self::Claim { .. } => "claim",
            Self::Path { .. } => "path",
            Self::ExplainBack { .. } => "explain-back",
            Self::Hint { .. } => "hint",
        }
    }

    /// A long proof is paid for in shares, so that it can pause (`GM-AGT-28`).
    pub fn limit(&self, settings: &mut Settings) {
        if let Self::Long { source, hole, plan } = self {
            settings.limits.output_tokens = blueprint(source, *hole, plan)
                .map_or(LONG_PROOF_TOKENS / 10, |plan| plan.next_share());
        }
    }
}

/// The plan of a long proof: the one from the last time, or a new one.
fn blueprint(source: &str, hole: usize, plan: &Path) -> std::io::Result<Blueprint> {
    match Blueprint::load(plan) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(Blueprint::new(source, hole, LONG_PROOF_TOKENS))
        }
        other => other,
    }
}

/// Where the plan for a hole in this text is kept. Another text gets another plan.
pub(super) fn plan_file(source: &str, hole: usize) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    (source, hole).hash(&mut hasher);
    paths::data_dir().join(format!("blueprints/{:016x}.json", hasher.finish()))
}

fn failed(why: impl Into<String>) -> Ending {
    Ending {
        state: gm_ai::State::Failed,
        why: why.into(),
    }
}

async fn answer(task: &mut Task, desk: &Desk, ask: &Ask) -> Result<Answer, Ending> {
    let mut answer = Answer::default();
    match ask {
        Ask::Explain { name, question } => {
            let subject = Subject::Declaration(name.clone());
            let found =
                cases::explain(task, desk, &subject, Level::New, question.as_deref()).await?;
            answer.sentences(&found.sentences);
        }
        Ask::Find { words, goal } => {
            let goal = goal.as_ref().map(|(source, hole)| (source.as_str(), *hole));
            let found = cases::find(task, desk, &Find { words, goal }).await?;
            for lemma in found {
                let declared = lemma.declaration;
                answer.parts.push(Part::Link(Link {
                    name: declared.name,
                    place: Some((declared.path, declared.line)),
                }));
                answer.parts.push(Part::Code(declared.statement));
                answer.parts.push(Part::Text(lemma.why));
                match lemma.applies {
                    Some(true) => answer.checked("Lean can apply it to your goal."),
                    Some(false) => answer.careful("Lean could not apply it to your goal directly."),
                    None => {}
                }
            }
        }
        Ask::Draw {
            wish,
            name,
            earlier,
        } => {
            let drawing = cases::draw(task, desk, name.as_deref(), wish, earlier.as_ref()).await?;
            for (number, step) in (1..).zip(&drawing.scene.steps) {
                let changed = drawing.changed_steps.contains(&number);
                let changed = if changed { " (changed)" } else { "" };
                let title = format!("{number}. {}{changed}", step.title);
                answer.parts.push(Part::Text(title));
            }
            for remark in &drawing.remarks {
                answer.careful(remark);
            }
            let scene = Arc::new(drawing.scene);
            answer.offers.push(Offer::Play(scene, drawing.storyboard));
        }
        Ask::Finish { source, hole, wish } => {
            let found = cases::finish(task, desk, source, *hole, wish.as_deref()).await?;
            answer.parts.push(Part::Code(found.proof));
            answer.parts.push(Part::Text(found.idea));
            answer.verdict(&found.verdict);
            answer.offers.push(Offer::Replace {
                before: source.clone(),
                after: found.file,
            });
        }
        Ask::Long { source, hole, plan } => {
            let mut blueprint =
                blueprint(source, *hole, plan).map_err(|error| failed(error.to_string()))?;
            let mut save = |now: &Blueprint| now.save(plan);
            let progress = cases::work_on(task, desk, &mut blueprint, &mut save).await?;
            for lemma in &blueprint.lemmas {
                let state = match lemma.state {
                    LemmaState::Proved { .. } => "Proved",
                    LemmaState::Open => "Open",
                    LemmaState::Abandoned { .. } => "Given up",
                };
                answer
                    .parts
                    .push(Part::Heading(format!("{state}: {}", lemma.name)));
                answer.parts.push(Part::Code(lemma.statement.clone()));
            }
            match progress {
                Progress::Paused => {
                    answer.careful(&format!(
                        "Paused after {} of {} output tokens. What is proved is kept.",
                        blueprint.used, blueprint.allowed
                    ));
                    answer.offers.push(Offer::GoOn(Box::new(ask.clone())));
                }
                Progress::Finished { file, verdict } => {
                    answer.verdict(&verdict);
                    answer.offers.push(Offer::Replace {
                        before: source.clone(),
                        after: file,
                    });
                }
            }
        }
        Ask::Guess { statement } => {
            let statement = Signature::parse(statement).map_err(failed)?;
            let settled = cases::test_guess(task, desk, "", &statement).await?;
            let (heading, proof, idea, verdict) = match settled {
                Guess::False {
                    proof,
                    idea,
                    verdict,
                } => ("It is false", proof, idea, verdict),
                Guess::Proved {
                    proof,
                    idea,
                    verdict,
                } => ("It is true", proof, idea, verdict),
                Guess::NotSettled { tried } => {
                    answer.parts.push(Part::Heading("Not settled".into()));
                    answer.parts.push(Part::Text(tried));
                    answer.careful("That nobody found a proof here does not make it false.");
                    return Ok(answer);
                }
            };
            answer.parts.push(Part::Heading(heading.into()));
            answer.parts.push(Part::Text(idea));
            answer.parts.push(Part::Code(proof));
            answer.verdict(&verdict);
        }
        Ask::State { words } => {
            let draft = cases::draft_statement(task, desk, "", words).await?;
            answer.drafted(&draft);
        }
        Ask::Claim { name } => {
            let library = desk.library.as_ref();
            let declaration = library
                .declaration(name)
                .ok_or_else(|| failed(gm_ai::library::not_here(library, name)))?;
            let facts = ClaimFacts {
                declaration,
                axioms: None,
                checked_by_others: Vec::new(),
                revision: library.origin().revision,
            };
            let claim = cases::read_claim(task, desk, facts).await?;
            for (title, part) in [
                ("What the Lean says", &claim.statement),
                ("What its parts mean", &claim.parts),
                ("What the repository says", &claim.repository_says),
            ] {
                answer.parts.push(Part::Heading(title.into()));
                answer.sentences(part);
            }
            answer.parts.push(Part::Heading("Checked here".into()));
            answer.careful(
                "Nothing. The axioms are not known from the source text alone, and whether the claim is true is not decided here.",
            );
        }
        Ask::Path { goal } => {
            let lessons: BTreeMap<String, String> = gm_learn::paths()
                .iter()
                .flat_map(|path| &path.topics)
                .map(|topic| (topic.id.clone(), topic.idea.clone()))
                .collect();
            let path = cases::plan_path(task, desk, &lessons, goal, "school mathematics").await?;
            answer.parts.push(Part::Heading(path.title.clone()));
            for (number, topic) in (1..).zip(&path.topics) {
                let from = match &topic.kind {
                    TopicKind::Lesson(_) => "a lesson",
                    TopicKind::Declaration(name) => name,
                    TopicKind::Missing(_) => "no lesson yet",
                };
                let line = format!("{number}. {} ({from}). {}", topic.title, topic.why);
                answer.parts.push(Part::Text(line));
            }
            if let Ok(text) = path.to_toml() {
                answer.offers.push(Offer::File {
                    name: "path.toml".into(),
                    text,
                    confirmed: None,
                });
            }
        }
        Ask::ExplainBack {
            topic,
            points,
            words,
        } => {
            let feedback = cases::explain_back(task, topic, points, words).await?;
            answer.parts.push(Part::Text(feedback.says));
            answer.parts.extend(feedback.question.map(Part::Text));
            answer.careful("This is a reading of your words, not a grade.");
        }
        Ask::Hint {
            tutor,
            attempt,
            lean_says,
        } => {
            let mut tutor = Tutor::clone(tutor);
            let hint = tutor.hint(task, desk, attempt, lean_says, "").await?;
            answer.hint = Some((hint, tutor));
        }
    }
    Ok(answer)
}

impl Answer {
    fn careful(&mut self, text: &str) {
        self.parts.push(Part::Careful(text.to_owned()));
    }

    fn checked(&mut self, text: &str) {
        self.parts.push(Part::Checked(text.to_owned()));
    }

    fn verdict(&mut self, verdict: &Verdict) {
        let proved = verdict.finished.iter();
        let mut axioms: Vec<String> = proved.flat_map(|proved| proved.axioms.clone()).collect();
        axioms.sort_unstable();
        axioms.dedup();
        self.checked(&format!(
            "Checked here by the kernel of Lean {}, {}.",
            verdict.toolchain,
            crate::study::on(&axioms)
        ));
    }

    /// Sentences with what they rest on (`GM-AGT-15`).
    fn sentences(&mut self, sentences: &[Sentence]) {
        for sentence in sentences {
            let mark = if sentence.general {
                " (general knowledge)"
            } else if sentence.is_supported() {
                ""
            } else {
                " (no source)"
            };
            self.parts
                .push(Part::Text(format!("{}{mark}", sentence.text)));
            self.parts.extend(sentence.links.iter().map(|link| {
                let place = link.place.as_ref();
                Part::Link(Link {
                    name: link.name.clone(),
                    place: place.map(|place| (place.path.clone(), place.line)),
                })
            }));
        }
    }

    fn drafted(&mut self, draft: &Draft) {
        self.parts.push(Part::Code(draft.statement.clone()));
        self.parts.push(Part::Heading(
            "In words, by a reader who saw only the Lean".into(),
        ));
        self.parts.push(Part::Text(draft.reading.says.clone()));
        for given in &draft.reading.hypotheses {
            self.parts.push(Part::Text(format!("Given: {given}")));
        }
        for careful in &draft.reading.careful {
            self.careful(careful);
        }
        for instance in &draft.instances {
            let holds = match instance.holds {
                Some(true) => "holds",
                Some(false) => "does not hold",
                None => "not calculated",
            };
            self.parts.push(Part::Text(format!(
                "At {}: {} ({holds})",
                instance.arguments, instance.says
            )));
        }
        for warning in &draft.warnings {
            self.careful(warning);
        }
        if draft.warnings.is_empty() {
            self.careful("No problem found. Only you can say whether it says what you meant.");
        }
        self.offers.push(Offer::File {
            name: "statement.lean".into(),
            text: draft.file.clone(),
            confirmed: Some(Confirmation::of(draft)),
        });
    }
}

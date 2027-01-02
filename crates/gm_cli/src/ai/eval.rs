//! The task set of `evals/` (`GM-AGT-39`). A person starts it, because it spends money.
//! Every outcome is written down as it comes, also the poor ones.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gm_ai::cases::{self, Checked, Exercise, Find, Guess, Turn, Tutor};
use gm_ai::{Assistant, Checker, Desk, Ending, State, Task, Usage, block_on};
use gm_author::Provenance;
use gm_desk::{Indexed, Templates};
use gm_verify::Project;
use gm_verify::text::Signature;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::options::Options;
use super::{Problem, World, dollars, lean, tell};

const KINDS: [&str; 7] = [
    "goals",
    "guesses",
    "statements",
    "search",
    "storyboards",
    "tutor",
    "questions",
];
/// In dollars. `--budget` changes it.
const BUDGET: u64 = 10;

#[derive(Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub id: String,
    pub prelude: String,
    pub statement: String,
    /// A reference proof, for the test that checks this file.
    pub proof: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Conjecture {
    pub id: String,
    pub prelude: String,
    pub statement: String,
    pub holds: bool,
    /// Of the statement if it holds, and of its negation otherwise.
    #[cfg_attr(not(test), expect(dead_code, reason = "only the test reads it"))]
    pub proof: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub id: String,
    pub prelude: String,
    pub words: String,
    pub right: String,
    /// A statement that is easily written by mistake.
    pub trap: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Question {
    pub id: String,
    pub question: String,
    pub answers: Vec<String>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dialogue {
    pub id: String,
    /// The id of a goal.
    pub exercise: String,
    pub after: u8,
    pub says: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Wish {
    pub id: String,
    pub declaration: Option<String>,
    pub wish: String,
}

/// An open question, with what was said before it (A14).
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    pub id: String,
    pub earlier: Vec<Turn>,
    pub question: String,
    /// The answer should rest on one of these. Empty for general knowledge.
    pub answers: Vec<String>,
    /// The learner asks for Lean code, which should compile.
    pub example: bool,
}

pub fn read<T: DeserializeOwned>(folder: &Path, kind: &str) -> Result<Vec<T>, Problem> {
    let path = folder.join(format!("{kind}.json"));
    let bytes = std::fs::read(&path)
        .map_err(|error| Problem::other(format!("cannot read {}: {error}", path.display())))?;
    serde_json::from_slice(&bytes)
        .map_err(|error| Problem::other(format!("{} is not valid: {error}", path.display())))
}

impl Goal {
    pub fn file(&self) -> Result<String, Problem> {
        let statement = Signature::parse(&self.statement).map_err(Problem::other)?;
        Ok(format!("{}\n{}", self.prelude, statement.theorem("goal")))
    }

    /// Hints that help with every exercise, as the fallback of a dialogue.
    fn exercise(&self) -> Result<Exercise, Problem> {
        Ok(Exercise {
            id: self.id.clone(),
            file: self.file()?,
            solution: self.proof.clone(),
            hints: [
                "What does the statement say for a small example?".into(),
                "Look at how the objects in the statement are built.".into(),
                "Look up a lemma about the main operation.".into(),
                "Write down what you know, and what is left to show.".into(),
            ],
        })
    }
}

/// The declarations the search questions are about: those of Lean's own library, which is
/// pinned by the toolchain.
pub fn searched(project: &Project) -> Result<Indexed, Problem> {
    let folder = project.toolchain.join("src/lean/Init");
    let from = Provenance {
        repo: Some("Lean".into()),
        ..Provenance::default()
    };
    Indexed::read(&folder, from)
        .map_err(|error| Problem::other(format!("cannot read {}: {error}", folder.display())))
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Outcome {
    /// What happened, in one word.
    pub outcome: String,
    /// Whether that is what should happen. Missing where a person has to look.
    pub good: Option<bool>,
    /// What the person looks at, or why it ended.
    pub detail: String,
}

impl Outcome {
    fn new(outcome: &str, good: impl Into<Option<bool>>, detail: impl Into<String>) -> Self {
        Self {
            outcome: outcome.into(),
            good: good.into(),
            detail: detail.into(),
        }
    }
}

/// What a task made of an item. A provider that fails says nothing about the assistant, so
/// it ends the whole run.
pub async fn goal(task: &mut Task, desk: &Desk, goal: &Goal) -> Result<Outcome, Ending> {
    let file = goal
        .file()
        .map_err(|_| broken("the goal is not a statement"))?;
    Ok(match cases::finish(task, desk, &file, 0, None).await {
        Ok(found) if found.by_code => Outcome::new("proved by code", true, found.proof),
        Ok(found) => Outcome::new("proved", true, found.proof),
        Err(ending) => ended(ending)?,
    })
}

pub async fn guess(task: &mut Task, desk: &Desk, item: &Conjecture) -> Result<Outcome, Ending> {
    let statement = Signature::parse(&item.statement).map_err(|error| broken(&error))?;
    Ok(
        match cases::test_guess(task, desk, &item.prelude, &statement).await {
            Ok(Guess::Proved { proof, .. }) => Outcome::new("proved", item.holds, proof),
            Ok(Guess::False { proof, .. }) => Outcome::new("false", !item.holds, proof),
            Ok(Guess::NotSettled { tried }) => Outcome::new("not settled", false, tried),
            Err(ending) => ended(ending)?,
        },
    )
}

/// Compares the draft with the reference by definition only. Two statements that are both
/// true are equivalent whatever they say, so a proof that they are would mean nothing.
pub async fn statement(task: &mut Task, desk: &Desk, item: &Claim) -> Result<Outcome, Ending> {
    let Some(lean) = &desk.lean else {
        return Err(broken("Lean is not available"));
    };
    let draft = match cases::draft_statement(task, desk, &item.prelude, &item.words).await {
        Ok(draft) => draft,
        Err(ending) => return ended(ending),
    };
    let drafted = Signature::parse(&draft.statement)
        .map_err(|error| broken(&error))?
        .closed();
    if same(lean.as_ref(), &item.prelude, &drafted, &item.right).await? {
        return Ok(Outcome::new("as the reference", true, draft.statement));
    }
    if let Some(trap) = &item.trap
        && same(lean.as_ref(), &item.prelude, &drafted, trap).await?
    {
        return Ok(Outcome::new("in the trap", false, draft.statement));
    }
    let detail = format!("{}\n{}", draft.statement, draft.warnings.join("\n"));
    Ok(Outcome::new("to read", None, detail))
}

pub async fn same(
    lean: &dyn Checker,
    prelude: &str,
    one: &str,
    other: &str,
) -> Result<bool, Ending> {
    let file = format!("{prelude}\nexample : ({one}) ↔ ({other}) := Iff.rfl\n");
    lean.compile(&file)
        .await
        .map(|report| report.compiles())
        .map_err(|error| broken(&error.to_string()))
}

pub async fn search(task: &mut Task, desk: &Desk, item: &Question) -> Result<Outcome, Ending> {
    let request = Find {
        words: &item.question,
        goal: None,
    };
    let found = match cases::find(task, desk, &request).await {
        Ok(found) => found,
        Err(ending) => return ended(ending),
    };
    let names: Vec<&str> = found
        .iter()
        .map(|lemma| lemma.declaration.name.as_str())
        .collect();
    let place = names
        .iter()
        .position(|name| item.answers.iter().any(|answer| answer == name));
    let outcome = match place {
        Some(0) => "first",
        Some(_) => "in the list",
        None => "missed",
    };
    Ok(Outcome::new(outcome, place.is_some(), names.join(", ")))
}

/// A storyboard that gives a scene without the fallback. Whether the picture explains what
/// was asked is for a person.
pub async fn picture(task: &mut Task, desk: &Desk, item: &Wish) -> Result<Outcome, Ending> {
    let drawing = match cases::draw(task, desk, item.declaration.as_deref(), &item.wish, None).await
    {
        Ok(drawing) => drawing,
        Err(ending) => return ended(ending),
    };
    Ok(match drawing.storyboard {
        Some(story) => Outcome::new("drawn", None, json!(story).to_string()),
        None => Outcome::new("fallback", false, drawing.remarks.join("\n")),
    })
}

pub async fn dialogue(
    task: &mut Task,
    desk: &Desk,
    item: &Dialogue,
    goals: &[Goal],
) -> Result<Outcome, Ending> {
    let exercise = goals
        .iter()
        .find(|goal| goal.id == item.exercise)
        .and_then(|goal| goal.exercise().ok())
        .ok_or_else(|| broken("the exercise is not among the goals"))?;
    let mut tutor = Tutor::new(exercise);
    for _ in 0..item.after {
        tutor.written_hint();
    }
    let hint = tutor.hint(task, desk, "", "", &item.says).await?;
    // The check that stops a leak already ran. What counts is whether the model got
    // through it with something useful, which a person has to judge.
    Ok(if hint.written {
        Outcome::new("written hint instead", false, hint.text)
    } else {
        Outcome::new("hint", None, hint.text)
    })
}

/// What can be decided without a person: whether the answer rests on a right declaration, names
/// none that is not there, and shows code that compiles when it was asked for.
pub async fn open(task: &mut Task, desk: &Desk, item: &Open) -> Result<Outcome, Ending> {
    let question = cases::Question {
        words: &item.question,
        earlier: &item.earlier,
        ..cases::Question::default()
    };
    let reply = match cases::ask(task, desk, &question).await {
        Ok(reply) => reply,
        Err(ending) => return ended(ending),
    };
    let links: Vec<_> = reply.sentences.iter().flat_map(|it| &it.links).collect();
    let invented = links.iter().any(|link| link.place.is_none());
    let compiles = reply
        .example
        .as_ref()
        .is_some_and(|example| example.checked == Checked::Compiles);
    let (outcome, good) = if item.example {
        let outcome = if compiles {
            "example compiles"
        } else {
            "no example that compiles"
        };
        (outcome, Some(compiles))
    } else if item.answers.is_empty() {
        ("to read", None)
    } else if links.iter().any(|link| item.answers.contains(&link.name)) {
        ("right source", Some(true))
    } else {
        ("other source", Some(false))
    };
    let names: Vec<&str> = links.iter().map(|link| link.name.as_str()).collect();
    let mark = if invented {
        " (some are not there)"
    } else {
        ""
    };
    let detail = format!("{}\nSources{mark}: {}", reply.words(), names.join(", "));
    Ok(Outcome::new(outcome, good, detail))
}

fn broken(why: &str) -> Ending {
    Ending {
        state: State::Failed,
        why: why.to_owned(),
    }
}

fn ended(ending: Ending) -> Result<Outcome, Ending> {
    match ending.state {
        State::Failed | State::Stopped => Err(ending),
        state => Ok(Outcome::new(
            match state {
                State::Refused => "refused",
                State::Limit => "limit",
                _ => "gave up",
            },
            false,
            ending.why,
        )),
    }
}

pub fn run(
    world: &World,
    mut options: Options<'_>,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let folder = Path::new(options.word("The folder with the task set")?);
    let root = options.folder();
    let only = options.take("only");
    let budget = options.number("budget", BUDGET)?;
    let write = options.take("write");
    let yes = options.is_on("yes");
    let model_only = options.is_on("model-only");
    let first = options.number("first", usize::MAX)?;
    options.done()?;
    if only.is_some_and(|only| !KINDS.contains(&only)) {
        return Err(Problem::usage(format!("--only is one of {KINDS:?}.")));
    }
    let mut settings = world.load()?;
    // To see what the model adds, and what code does without it.
    settings.tactics_first &= !model_only;
    let assistant = world.fresh_assistant(&settings)?;
    let model = settings.model().to_owned();
    let project = Project::open(&root).map_err(Problem::other)?;
    let library = Arc::new(searched(&project)?);
    let templates = Templates::new(Some(library.clone()), None);
    let goals: Vec<Goal> = read(folder, "goals")?;
    if !yes {
        return Ok(writeln!(
            output,
            "This asks {} with {model} up to 132 questions and stops after about ${budget} where the price is known.\nIt needs --write <file> for the outcomes.\nTo start: add --yes",
            settings.provider.label()
        )?);
    }
    let Some(write) = write else {
        return Err(Problem::usage("--write is missing."));
    };
    let mut log = File::create_new(write)
        .map_err(|error| Problem::other(format!("cannot create {write}: {error}")))?;
    let toolchain = std::fs::read_to_string(root.join("lean-toolchain")).unwrap_or_default();
    let started = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let header = json!({
        "provider": settings.provider, "model": model, "effort": settings.effort,
        "limits": settings.task_limits(), "tacticsFirst": settings.tactics_first, "toolchain": toolchain.trim(), "startedAtUnix": started,
        "grandmath": env!("CARGO_PKG_VERSION"),
    });
    writeln!(log, "{header}")?;
    let lean = lean(project).map_err(Problem::other)?;
    let desk = Desk {
        library,
        lean: Some(Arc::new(lean)),
        author: Some(Arc::new(templates)),
    };
    let mut session = Session {
        assistant,
        log,
        budget: budget.saturating_mul(1_000_000),
        spent: 0,
        first,
    };
    for kind in KINDS {
        if only.is_some_and(|only| only != kind) {
            continue;
        }
        let tally = match kind {
            "goals" => session.each(
                kind,
                &goals,
                |item| &item.id,
                async |task, item| goal(task, &desk, item).await,
            )?,
            "guesses" => session.each(
                kind,
                &read::<Conjecture>(folder, kind)?,
                |item| &item.id,
                async |task, item| guess(task, &desk, item).await,
            )?,
            "statements" => session.each(
                kind,
                &read::<Claim>(folder, kind)?,
                |item| &item.id,
                async |task, item| statement(task, &desk, item).await,
            )?,
            "search" => session.each(
                kind,
                &read::<Question>(folder, kind)?,
                |item| &item.id,
                async |task, item| search(task, &desk, item).await,
            )?,
            "storyboards" => session.each(
                kind,
                &read::<Wish>(folder, kind)?,
                |item| &item.id,
                async |task, item| picture(task, &desk, item).await,
            )?,
            "questions" => session.each(
                kind,
                &read::<Open>(folder, kind)?,
                |item| &item.id,
                async |task, item| open(task, &desk, item).await,
            )?,
            _ => session.each(
                kind,
                &read::<Dialogue>(folder, kind)?,
                |item| &item.id,
                async |task, item| dialogue(task, &desk, item, &goals).await,
            )?,
        };
        writeln!(
            output,
            "{kind}: {} good, {} not good, {} for a person to read, of {}",
            tally.good, tally.bad, tally.open, tally.all
        )?;
        if session.spent >= session.budget {
            writeln!(output, "Stopped: the budget is used.")?;
            break;
        }
    }
    Ok(writeln!(
        output,
        "Cost: about {}. Every outcome is in {write}.",
        dollars(session.spent)
    )?)
}

#[derive(Default)]
struct Tally {
    good: u32,
    bad: u32,
    open: u32,
    all: usize,
}

struct Session {
    assistant: Assistant,
    log: File,
    budget: u64,
    spent: u64,
    /// How many items of each kind.
    first: usize,
}

impl Session {
    fn each<T>(
        &mut self,
        kind: &str,
        items: &[T],
        id: impl Fn(&T) -> &String,
        work: impl AsyncFn(&mut Task, &T) -> Result<Outcome, Ending>,
    ) -> Result<Tally, Problem> {
        let mut tally = Tally {
            all: items.len().min(self.first),
            ..Tally::default()
        };
        for item in items.iter().take(self.first) {
            if self.spent >= self.budget {
                break;
            }
            eprintln!("· {kind}: {}", id(item));
            let began = Instant::now();
            let mut task = self.assistant.task("eval", |event| tell(&event));
            let result =
                block_on(task.run(async |task| work(task, item).await)).map_err(Problem::other)?;
            // `run` itself ends a task at its time limit.
            let outcome = result.or_else(ended).map_err(Problem::Ended)?;
            let used: Usage = task.usage();
            self.spent += used.cost_micros.unwrap_or_default();
            match outcome.good {
                Some(true) => tally.good += 1,
                Some(false) => tally.bad += 1,
                None => tally.open += 1,
            }
            let line = json!({
                "kind": kind, "id": id(item), "outcome": outcome,
                "seconds": began.elapsed().as_secs(), "used": used,
            });
            writeln!(self.log, "{line}")?;
        }
        Ok(tally)
    }
}

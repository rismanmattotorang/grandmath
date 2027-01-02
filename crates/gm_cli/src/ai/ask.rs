//! One command for each use case. Results go to standard output, as text or as JSON.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use gm_ai::cases::{
    self, Blueprint, ChangeKind, Checked, ClaimFacts, Draft, Exercise, Explanation, Find, Guess,
    Level, Progress, Question, RustFunction, Sentence, Subject, TopicKind, Turn, Tutor,
};
use gm_ai::library::{Folder, not_here};
use gm_ai::storyboard::Storyboard;
use gm_ai::{Desk, Ending, Settings, Task, block_on};
use gm_desk::Tracer;
use gm_extract::Consent;
use gm_verify::text::Signature;
use serde::Serialize;

use super::options::Options;
use super::{Problem, World, clean, desk, spent, tell};

/// The output tokens a long proof may use in all, over all its turns.
const LONG_PROOF_TOKENS: u64 = 2_000_000;

/// Runs one task, and says what it used whatever its end.
pub fn ask<T>(
    world: &World,
    settings: &Settings,
    case: &'static str,
    work: impl AsyncFnOnce(&mut Task) -> Result<T, Ending>,
) -> Result<T, Problem> {
    let mut task = world.assistant(settings)?.task(case, |event| tell(&event));
    let result = block_on(task.run(work)).map_err(Problem::other)?;
    eprintln!("· used {}", spent(task.usage()));
    result.map_err(Problem::Ended)
}

fn read(file: &str) -> Result<String, Problem> {
    std::fs::read_to_string(file)
        .map_err(|error| Problem::other(format!("cannot read {file}: {error}")))
}

/// Creates a file. It never replaces one (`GM-AGT-8`).
pub fn create(file: &str, text: &str) -> Result<(), Problem> {
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .and_then(|mut opened| opened.write_all(text.as_bytes()))
        .map_err(|error| Problem::other(format!("cannot create {file}: {error}")))
}

fn show<T: Serialize>(
    output: &mut impl Write,
    json: bool,
    result: &T,
    text: impl FnOnce(&T) -> String,
) -> Result<(), Problem> {
    if json {
        let json = serde_json::to_string_pretty(result).map_err(Problem::other)?;
        writeln!(output, "{json}")?;
    } else {
        writeln!(output, "{}", clean(text(result).trim_end()))?;
    }
    Ok(())
}

pub fn run(
    world: &World,
    case: &str,
    mut options: Options<'_>,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let folder = options.folder();
    let json = options.is_on("json");
    let settings = world.load()?;
    let open = || open(&folder);
    match case {
        "ask" => question(world, &settings, options, &folder, json, output),
        "explain" => {
            let level = match options.take("level") {
                None | Some("new") => Level::New,
                Some("familiar") => Level::Familiar,
                Some("expert") => Level::Expert,
                Some(_) => {
                    return Err(Problem::usage("The level is new, familiar or expert."));
                }
            };
            let question = options.take("question");
            let subject = match options.take("error") {
                Some(message) => Subject::Error {
                    message: message.to_owned(),
                    code: read(options.needed("file")?)?,
                },
                None => Subject::Declaration(options.word("The declaration")?.to_owned()),
            };
            options.done()?;
            let desk = open()?;
            let found = ask(world, &settings, "explain", async |task| {
                cases::explain(task, &desk, &subject, level, question).await
            })?;
            show(output, json, &found, |found: &Explanation| {
                sentences(&found.sentences)
            })
        }
        "find" => {
            let words = options.word("What to look for")?;
            let hole = options.hole()?;
            let source = options.take("file").map(read).transpose()?;
            options.done()?;
            let desk = open()?;
            let request = Find {
                words,
                goal: source.as_deref().map(|source| (source, hole)),
            };
            let found = ask(world, &settings, "find", async |task| {
                cases::find(task, &desk, &request).await
            })?;
            show(output, json, &found, |found| {
                found.iter().fold(String::new(), |mut text, lemma| {
                    let applies = match lemma.applies {
                        Some(true) => "\n  Lean can apply it to the goal.",
                        Some(false) => "\n  Lean could not apply it to the goal directly.",
                        None => "",
                    };
                    let declared = &lemma.declaration;
                    let _ = writeln!(
                        text,
                        "{}  ({}:{})\n  {}\n  {}{applies}\n",
                        declared.name,
                        declared.path,
                        declared.line,
                        declared.statement.replace('\n', "\n  "),
                        lemma.why
                    );
                    text
                })
            })
        }
        "draw" => draw(world, &settings, options, &folder, json, output),
        "finish" => {
            let file = options.word("The Lean file")?;
            let hole = options.hole()?;
            let wish = options.take("wish");
            let write = options.take("write");
            options.done()?;
            let source = read(file)?;
            let desk = open()?;
            let found = ask(world, &settings, "finish", async |task| {
                cases::finish(task, &desk, &source, hole, wish).await
            })?;
            if let Some(file) = write {
                create(file, &found.file)?;
            }
            show(output, json, &found, |found| {
                format!(
                    "{}\n\n{}\n\n{}",
                    found.proof,
                    found.idea,
                    checked(&found.verdict)
                )
            })
        }
        "long" => long(world, settings, options, &folder, json, output),
        "guess" => {
            let statement =
                Signature::parse(options.word("The statement")?).map_err(Problem::other)?;
            let prelude = prelude(&mut options)?;
            options.done()?;
            let desk = open()?;
            let found = ask(world, &settings, "guess", async |task| {
                cases::test_guess(task, &desk, &prelude, &statement).await
            })?;
            show(output, json, &found, |found| match found {
                Guess::False {
                    proof,
                    idea,
                    verdict,
                } => {
                    format!("False\n{idea}\n\n{proof}\n\n{}", checked(verdict))
                }
                Guess::Proved {
                    proof,
                    idea,
                    verdict,
                } => {
                    format!("Proved\n{idea}\n\n{proof}\n\n{}", checked(verdict))
                }
                Guess::NotSettled { tried } => format!("Not settled\n{tried}"),
            })
        }
        "state" => {
            let words = options.word("What to state")?;
            let prelude = prelude(&mut options)?;
            options.done()?;
            let desk = open()?;
            let draft = ask(world, &settings, "state", async |task| {
                cases::draft_statement(task, &desk, &prelude, words).await
            })?;
            show(output, json, &draft, drafted)
        }
        "specify" => {
            let rust = read(options.word("The Rust file")?)?;
            let lean = read(options.word("The Lean file")?)?;
            let name = options.word("The name of the function in Lean")?;
            let words = options.word("What it should do")?;
            options.done()?;
            let desk = open()?;
            let function = RustFunction {
                rust: &rust,
                lean: &lean,
                name,
            };
            let draft = ask(world, &settings, "specify", async |task| {
                cases::draft_specification(task, &desk, function, words).await
            })?;
            show(output, json, &draft, drafted)
        }
        "claim" => {
            let name = options.word("The declaration")?;
            options.done()?;
            let desk = open()?;
            let declaration = desk
                .library
                .declaration(name)
                .ok_or_else(|| Problem::other(not_here(desk.library.as_ref(), name)))?;
            let facts = ClaimFacts {
                declaration,
                axioms: None,
                checked_by_others: Vec::new(),
                revision: desk.library.origin().revision,
            };
            let claim = ask(world, &settings, "claim", async |task| {
                cases::read_claim(task, &desk, facts).await
            })?;
            show(output, json, &claim, |claim| {
                let mut text = String::new();
                for (title, part) in [
                    ("What the Lean says", &claim.statement),
                    ("What its parts mean", &claim.parts),
                    (
                        "What the repository's own text says",
                        &claim.repository_says,
                    ),
                ] {
                    let _ = writeln!(text, "{title}\n{}", sentences(part));
                }
                let _ = write!(
                    text,
                    "Checked here\nNothing. The axioms are not known from the source text alone."
                );
                text
            })
        }
        "changes" => changes(world, &settings, options, &folder, json, output),
        "hint" => hint(world, &settings, options, &folder, json, output),
        "explain-back" => {
            let topic = options.word("The topic")?;
            let points: Vec<String> = read(options.needed("points")?)?
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_owned)
                .collect();
            let explanation = read(options.needed("file")?)?;
            options.done()?;
            let feedback = ask(world, &settings, "explain-back", async |task| {
                cases::explain_back(task, topic, &points, &explanation).await
            })?;
            show(output, json, &feedback, |feedback| {
                let mut text = feedback.says.clone();
                if let Some(question) = &feedback.question {
                    let _ = write!(text, "\n\n{question}");
                }
                text
            })
        }
        "path" => {
            let goal = options.word("The goal")?;
            let known = options.take("known").unwrap_or("school mathematics");
            options.done()?;
            let desk = open()?;
            let lessons = BTreeMap::new();
            let path = ask(world, &settings, "path", async |task| {
                cases::plan_path(task, &desk, &lessons, goal, known).await
            })?;
            show(output, json, &path, |path| {
                let mut text = format!("{}\n", path.title);
                for (index, topic) in path.topics.iter().enumerate() {
                    let source = match &topic.kind {
                        TopicKind::Lesson(id) => format!("lesson {id}"),
                        TopicKind::Declaration(name) => name.clone(),
                        TopicKind::Missing(_) => "no lesson yet".into(),
                    };
                    let _ = write!(
                        text,
                        "\n{}. {} ({source})\n   {}",
                        index + 1,
                        topic.title,
                        topic.why
                    );
                }
                text
            })
        }
        _ => Err(Problem::usage(format!("`ai {case}` is not known."))),
    }
}

fn open(folder: &Path) -> Result<Desk, Problem> {
    let (desk, missing) = desk(folder, None)?;
    if let Some(missing) = missing {
        eprintln!("· {missing}");
    }
    Ok(desk)
}

/// Answers an open question (A14). `--talk` names a file that holds the conversation, so that
/// the next question can go on from it.
fn question(
    world: &World,
    settings: &Settings,
    mut options: Options<'_>,
    folder: &Path,
    json: bool,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let words = options.word("The question")?;
    let (at_cursor, talk) = (options.take("about"), options.take("talk"));
    options.done()?;
    let mut earlier: Vec<Turn> = match talk.map(|file| (file, std::fs::read(file))) {
        None => Vec::new(),
        Some((file, Ok(bytes))) => serde_json::from_slice(&bytes)
            .map_err(|error| Problem::other(format!("{file} is not a conversation: {error}")))?,
        Some((_, Err(error))) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Some((file, Err(error))) => {
            return Err(Problem::other(format!("cannot read {file}: {error}")));
        }
    };
    let desk = open(folder)?;
    let asked = Question {
        words,
        earlier: &earlier,
        at_cursor,
        in_exercise: false,
    };
    let reply = ask(world, settings, "ask", async |task| {
        cases::ask(task, &desk, &asked).await
    })?;
    if let Some(file) = talk {
        earlier.push(Turn {
            question: words.to_owned(),
            answer: reply.words(),
        });
        let text = serde_json::to_string_pretty(&earlier).map_err(Problem::other)?;
        std::fs::write(file, text)
            .map_err(|error| Problem::other(format!("cannot write {file}: {error}")))?;
    }
    show(output, json, &reply, |reply| {
        let mut text = sentences(&reply.sentences);
        if let Some(example) = &reply.example {
            let checked = match example.checked {
                Checked::Compiles => "Lean accepts this example.",
                Checked::Unfinished => "Lean accepts this example, but a proof in it is missing.",
                Checked::Wrong => "Lean does not accept this example.",
                Checked::Not => "Lean did not check this example.",
            };
            let _ = write!(text, "\n{}\n\n{checked}", example.code);
        }
        text
    })
}

/// Draws an idea or a declaration (A3). `--run` is the learner's consent to run the
/// library's own functions (`GM-EXT-5`).
fn draw(
    world: &World,
    settings: &Settings,
    mut options: Options<'_>,
    folder: &Path,
    json: bool,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let wish = options.word("What to draw")?;
    let declaration = options.maybe_word();
    let earlier: Option<Storyboard> = options
        .take("change")
        .map(|file| {
            serde_json::from_str(&read(file)?)
                .map_err(|error| Problem::other(format!("{file} is not a storyboard: {error}")))
        })
        .transpose()?;
    let (write, story) = (options.take("write"), options.take("story"));
    let run = options.is_on("run");
    options.done()?;
    let (desk, missing) = desk(folder, run.then(|| tracer(folder)).transpose()?)?;
    if let Some(missing) = missing {
        eprintln!("· {missing}");
    }
    if let Some(name) = declaration
        && desk.library.declaration(name).is_none()
    {
        return Err(Problem::other(not_here(desk.library.as_ref(), name)));
    }
    let drawing = ask(world, settings, "draw", async |task| {
        cases::draw(task, &desk, declaration, wish, earlier.as_ref()).await
    })?;
    if let Some(file) = write {
        let scene = serde_json::to_string_pretty(&drawing.scene).map_err(Problem::other)?;
        create(file, &scene)?;
    }
    if let (Some(file), Some(storyboard)) = (story, &drawing.storyboard) {
        let text = serde_json::to_string_pretty(storyboard).map_err(Problem::other)?;
        create(file, &text)?;
    }
    show(output, json, &drawing, |drawing| {
        let mut text = format!("{}\n", drawing.scene.title);
        for (number, step) in (1..).zip(&drawing.scene.steps) {
            let changed = if drawing.changed_steps.contains(&number) {
                " (changed)"
            } else {
                ""
            };
            let _ = write!(text, "\n{number}. {}{changed}", step.title);
            for line in step.say.iter().chain(&step.ask) {
                let _ = write!(text, "\n   {line}");
            }
        }
        for remark in &drawing.remarks {
            let _ = write!(text, "\n\nNot right yet: {remark}");
        }
        text
    })
}

/// Lean for the calls of a recursion, in the library's own folder.
fn tracer(folder: &Path) -> Result<Tracer, Problem> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let root = folder
        .canonicalize()
        .map_err(|error| Problem::other(format!("cannot read {}: {error}", folder.display())))?;
    let scratch = std::env::temp_dir().join(format!("grandmath-trace-{}", std::process::id()));
    Ok(Box::new(move |module, function, arguments| {
        let consent = Consent::given_for(&root);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        gm_extract::Lean::new(&consent, &root, &scratch, &NEVER)
            .and_then(|lean| lean.trace(module, function, &arguments))
            .map_err(|error| error.to_string())
    }))
}

fn prelude(options: &mut Options<'_>) -> Result<String, Problem> {
    Ok(options
        .take("with")
        .map(read)
        .transpose()?
        .unwrap_or_default())
}

/// Works on a long proof for one turn. The plan file holds everything, so the same command
/// goes on where the last one ended, also after the program was killed.
fn long(
    world: &World,
    mut settings: Settings,
    mut options: Options<'_>,
    folder: &Path,
    json: bool,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let file = options.word("The Lean file")?;
    let plan = Path::new(options.needed("plan")?);
    let hole = options.hole()?;
    let tokens = options.number("tokens", LONG_PROOF_TOKENS)?;
    let write = options.take("write");
    options.done()?;
    let source = read(file)?;
    let mut blueprint = match Blueprint::load(plan) {
        Ok(blueprint) if blueprint.source != source => {
            return Err(Problem::other(format!(
                "{} belongs to another version of this file",
                plan.display()
            )));
        }
        Ok(blueprint) => blueprint,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            Blueprint::new(&source, hole, tokens)
        }
        Err(error) => {
            return Err(Problem::other(format!(
                "cannot read {}: {error}",
                plan.display()
            )));
        }
    };
    let desk = open(folder)?;
    settings.limits.output_tokens = blueprint.next_share();
    eprintln!(
        "· this turn may use {} output tokens; {} of {} are used",
        blueprint.next_share(),
        blueprint.used,
        blueprint.allowed
    );
    let progress = ask(world, &settings, "long", async |task| {
        cases::work_on(task, &desk, &mut blueprint, &mut |now| now.save(plan)).await
    })?;
    if let (Some(file), Progress::Finished { file: text, .. }) = (write, &progress) {
        create(file, text)?;
    }
    show(output, json, &progress, |progress| match progress {
        Progress::Paused => {
            let mut text = format!(
                "Paused. {} of {} output tokens are used. Run the same command to go on.\n",
                blueprint.used, blueprint.allowed
            );
            for lemma in &blueprint.lemmas {
                let _ = write!(text, "\n{:?}  {}", lemma.state, lemma.name);
            }
            text
        }
        Progress::Finished { file, verdict } => format!("{file}\n{}", checked(verdict)),
    })
}

fn changes(
    world: &World,
    settings: &Settings,
    mut options: Options<'_>,
    folder: &Path,
    json: bool,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let older = Path::new(options.word("The older folder")?);
    options.done()?;
    let read = |folder: &Path| {
        Folder::read(folder)
            .map_err(|error| Problem::other(format!("cannot read {}: {error}", folder.display())))
    };
    let (before, after) = (read(older)?, read(folder)?);
    let changes = cases::differences(before.declarations(), after.declarations());
    if changes.is_empty() {
        return Ok(writeln!(output, "No statement changed.")?);
    }
    let desk = open(folder)?;
    let matters: BTreeSet<String> = changes.iter().map(|change| change.name.clone()).collect();
    let notes = ask(world, settings, "changes", async |task| {
        cases::describe_changes(task, &desk, &changes, &matters).await
    })?;
    if json {
        return show(
            output,
            true,
            &serde_json::json!({ "changes": changes, "notes": notes }),
            |_| String::new(),
        );
    }
    show(output, false, &changes, |changes| {
        changes.iter().fold(String::new(), |mut text, change| {
            let kind = match change.kind {
                ChangeKind::Added => "new",
                ChangeKind::Removed => "removed",
                ChangeKind::Changed => "changed",
            };
            let note = notes
                .iter()
                .find(|note| note.change.name == change.name)
                .map_or("", |note| &note.note);
            let _ = writeln!(text, "{} ({kind})\n  {note}", change.name);
            text
        })
    })
}

fn hint(
    world: &World,
    settings: &Settings,
    mut options: Options<'_>,
    folder: &Path,
    json: bool,
    output: &mut impl Write,
) -> Result<(), Problem> {
    let file = options.word("The exercise")?;
    let exercise: Exercise = serde_json::from_str(&read(file)?)
        .map_err(|error| Problem::other(format!("{file} is not an exercise: {error}")))?;
    let attempt = options
        .take("attempt")
        .map(read)
        .transpose()?
        .unwrap_or_default();
    let says = options.take("say").unwrap_or_default();
    let seen: u8 = options.number("after", 0)?;
    options.done()?;
    let desk = open(folder)?;
    let mut tutor = Tutor::new(exercise);
    for _ in 0..seen.min(4) {
        tutor.written_hint();
    }
    let given = ask(world, settings, "hint", async |task| {
        let lean_says = match &desk.lean {
            Some(lean) if !attempt.is_empty() => match lean.compile(&attempt).await {
                Ok(report) => report
                    .messages
                    .iter()
                    .map(|message| format!("line {}: {}\n", message.position.line, message.text))
                    .collect(),
                Err(error) => error.to_string(),
            },
            _ => String::new(),
        };
        tutor.hint(task, &desk, &attempt, &lean_says, says).await
    })?;
    show(output, json, &given, |given| given.text.clone())
}

/// Sentences with what they rest on. One without support says so (`GM-AGT-15`).
fn sentences(sentences: &[Sentence]) -> String {
    let mut text = String::new();
    for sentence in sentences {
        let _ = write!(text, "{}", sentence.text);
        for link in &sentence.links {
            let _ = match &link.place {
                Some(place) => write!(text, " [{}, {}:{}]", link.name, place.path, place.line),
                None => write!(text, " [{} was not found]", link.name),
            };
        }
        if sentence.general {
            text.push_str(" [general knowledge]");
        } else if !sentence.is_supported() {
            text.push_str(" [no source]");
        }
        text.push('\n');
    }
    text
}

fn drafted(draft: &Draft) -> String {
    let mut text = format!(
        "{}\n\nIn words, by a reader who saw only the Lean:\n{}\n",
        draft.statement, draft.reading.says
    );
    for line in &draft.reading.hypotheses {
        let _ = writeln!(text, "- given: {line}");
    }
    for line in &draft.reading.careful {
        let _ = writeln!(text, "- careful: {line}");
    }
    for instance in &draft.instances {
        let holds = match instance.holds {
            Some(true) => "holds",
            Some(false) => "does not hold",
            None => "not calculated",
        };
        let _ = writeln!(
            text,
            "- at {}: {} ({holds})",
            instance.arguments, instance.says
        );
    }
    if draft.warnings.is_empty() {
        text.push_str("\nNo problem found. That does not mean that it says what you meant.");
    }
    for warning in &draft.warnings {
        let _ = write!(text, "\nWarning: {warning}");
    }
    text
}

fn checked(verdict: &gm_verify::Verdict) -> String {
    let mut axioms: Vec<&str> = verdict
        .finished
        .iter()
        .flat_map(|proved| proved.axioms.iter().map(String::as_str))
        .collect();
    axioms.sort_unstable();
    axioms.dedup();
    let axioms = if axioms.is_empty() {
        "no axioms".to_owned()
    } else {
        format!("the axioms {}", axioms.join(", "))
    };
    format!(
        "Checked by the kernel of Lean {} with {axioms}.",
        verdict.toolchain
    )
}

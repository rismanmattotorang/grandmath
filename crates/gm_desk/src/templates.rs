//! Storyboards to scenes. The templates compute every position, time and number; the
//! storyboard chooses the moments and the words (`GM-AGT-18`, `GM-AGT-19`).

use std::collections::BTreeMap;
use std::sync::Arc;

use gm_ai::storyboard::{Author, StoryStep, Storyboard, TemplateInfo};
use gm_author::{Picture, Subject, Template, Trace, declaration_picture, text_width};
use gm_compute::Dispatcher;
use gm_explore::Exploration;
use gm_scene::{Anchor, Canvas, Kind, Node, Origin, Profile, Role, Scene, Source, Status, Step};
use serde_json::{Value, json};

use crate::Indexed;

const MOST_STEPS: usize = 12;

/// Runs a function of the library in Lean. Give one only after the learner agreed that the
/// library's code may run here (`GM-EXT-5`). It gets the module, the function and its
/// arguments.
pub type Tracer = Box<dyn Fn(&str, &str, &[String]) -> Result<Trace, String> + Send + Sync>;

#[derive(Default)]
pub struct Templates {
    library: Option<Arc<Indexed>>,
    tracer: Option<Tracer>,
}

type Problems = Vec<String>;

/// A moment of a picture that a storyboard may name.
struct Part {
    name: String,
    title: String,
}

impl Templates {
    pub fn new(library: Option<Arc<Indexed>>, tracer: Option<Tracer>) -> Self {
        Self { library, tracer }
    }

    fn about(&self, story: &Storyboard) -> Result<(&Indexed, gm_index::Declaration), Problems> {
        let problem = |text: String| Err(vec![text]);
        let Some(library) = &self.library else {
            return problem("No library is open, so only lessons can be drawn.".into());
        };
        let Some(name) = story.declaration.as_deref() else {
            return problem(format!("{} needs `declaration`.", story.template));
        };
        match library.find(name) {
            Some(found) => Ok((library, found)),
            None => problem(gm_ai::library::not_here(library.as_ref(), name)),
        }
    }

    fn of_declaration(&self, story: &Storyboard, which: Template) -> Result<Scene, Problems> {
        no_parameters(story)?;
        let (library, found) = self.about(story)?;
        let (subject, picture) =
            declaration_picture(&library.index, &found, &library.from, Some(which))
                .map_err(|error| vec![error.to_string()])?;
        told(story, &subject, picture)
    }

    fn of_calls(&self, story: &Storyboard, tracer: &Tracer) -> Result<Scene, Problems> {
        let (library, found) = self.about(story)?;
        let arguments = match story.parameters.as_slice() {
            [only] if only.name == "arguments" => arguments(&only.value)?,
            _ => return Err(vec!["T-recursion has one parameter, `arguments`.".into()]),
        };
        let uses = library.index.uses(std::slice::from_ref(&found));
        let uses = uses.map_err(|error| vec![error.to_string()])?.pop();
        let Some(uses) = uses.flatten() else {
            return Err(vec![format!("The file of {} has changed.", found.name)]);
        };
        let module = library.index.module_name(found.module);
        let trace = tracer(module, &found.name, &arguments).map_err(|error| vec![error])?;
        let subject = gm_author::subject(&library.index, &found, &uses, &library.from);
        let picture = gm_author::recursion(&subject, &uses.excerpt.source, &trace)
            .map_err(|error| vec![error.to_string()])?;
        told(story, &subject, picture)
    }

    /// Gives steps the places that the storyboard names.
    fn anchor(&self, scene: &mut Scene, story: &Storyboard, kept: &[usize]) {
        for (at, step) in kept.iter().zip(&story.steps) {
            let found = step.anchor.as_deref().and_then(|name| {
                let library = self.library.as_ref()?;
                gm_ai::library::Library::declaration(library.as_ref(), name)
            });
            if let (Some(found), Some(step)) = (found, scene.steps.get_mut(*at)) {
                step.anchor = Some(Anchor {
                    path: found.path,
                    line: u32::try_from(found.line).ok(),
                    declaration: Some(found.name),
                });
            }
        }
    }
}

fn no_parameters(story: &Storyboard) -> Result<(), Problems> {
    match story.parameters.first() {
        None => Ok(()),
        Some(first) => Err(vec![format!(
            "{} has no parameter {:?}.",
            story.template, first.name
        )]),
    }
}

/// The arguments as Lean text. Only numbers, truth values and lists of them: everything else
/// would be code that a model wrote, and that never runs outside of the sandbox (`GM-AI-4`).
fn arguments(value: &str) -> Result<Vec<String>, Problems> {
    fn lean(value: &Value) -> Option<String> {
        match value {
            Value::Bool(value) => Some(value.to_string()),
            Value::Number(number) if number.is_u64() => Some(number.to_string()),
            Value::Number(number) if number.is_i64() => Some(format!("({number})")),
            Value::Array(items) => {
                let items: Option<Vec<String>> = items.iter().map(lean).collect();
                Some(format!("[{}]", items?.join(", ")))
            }
            _ => None,
        }
    }
    let parsed: Option<Vec<Value>> = serde_json::from_str(value).ok();
    parsed
        .and_then(|items| items.iter().map(lean).collect())
        .ok_or_else(|| {
            vec!["`arguments` is a JSON array of whole numbers, truth values or lists of them, such as [48, 18].".into()]
        })
}

/// Small slips that code can put right, so that nobody waits minutes for another try: a part
/// named together with its title, a question that no part can answer, and steps that say more
/// about a picture after its last part.
fn mended(story: &Storyboard, parts: &[Part]) -> Storyboard {
    let mend = |name: &mut String| {
        let meant = parts.iter().find(|part| {
            name.trim() == part.title
                || name
                    .trim()
                    .strip_prefix(part.name.as_str())
                    .is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
        });
        if let Some(part) = meant {
            part.name.clone_into(name);
        }
    };
    let mut story = story.clone();
    for step in &mut story.steps {
        mend(&mut step.show);
        if let Some(question) = &mut step.question {
            mend(&mut question.answer_from);
            if !parts.iter().any(|part| part.name == question.answer_from) {
                step.question = None;
            }
        }
    }
    let mut last = None;
    let in_order: Vec<StoryStep> = story
        .steps
        .iter()
        .filter(|step| {
            let at = parts.iter().position(|part| part.name == step.show);
            let later = at.is_some() && at > last;
            if later {
                last = at;
            }
            later
        })
        .cloned()
        .collect();
    // With one step left the plan was for another picture, and its author should hear that.
    if in_order.len() > 1 {
        story.steps = in_order;
    }
    story
}

/// Checks that the steps name parts of the picture, each after the one before, and that
/// every question is answered by a part that is still to come.
fn order(story: &Storyboard, parts: &[Part]) -> Result<Vec<usize>, Problems> {
    let place = |name: &str| parts.iter().position(|part| part.name == name);
    let mut problems = Vec::new();
    let mut places = Vec::new();
    if story.steps.len() > MOST_STEPS {
        problems.push(format!("Use at most {MOST_STEPS} steps."));
    }
    let known = || {
        let names: Vec<String> = parts
            .iter()
            .map(|part| format!("{} ({})", part.name, part.title))
            .collect();
        names.join(", ")
    };
    for (number, step) in story.steps.iter().enumerate() {
        let number = number + 1;
        let Some(at) = place(&step.show) else {
            problems.push(format!(
                "Step {number}: there is no part {:?}. The parts are: {}.",
                step.show,
                known()
            ));
            continue;
        };
        if places.last().is_some_and(|last| *last >= at) {
            problems.push(format!("Step {number}: {:?} comes earlier.", step.show));
        }
        places.push(at);
        if let Some(question) = &step.question {
            match place(&question.answer_from) {
                Some(answer) if answer >= at => {}
                Some(_) => problems.push(format!(
                    "Step {number}: the answer in {:?} is shown before the question.",
                    question.answer_from
                )),
                // `mended` dropped the questions that no part answers.
                None => {}
            }
        }
    }
    if problems.is_empty() {
        Ok(places)
    } else {
        Err(problems)
    }
}

fn ask(step: &StoryStep) -> Option<String> {
    step.question.as_ref().map(|question| question.ask.clone())
}

/// A storyboard without steps has the template's own words.
fn told(story: &Storyboard, subject: &Subject, picture: Picture) -> Result<Scene, Problems> {
    if story.steps.is_empty() {
        return gm_author::scene(subject, picture).map_err(|error| vec![error.to_string()]);
    }
    let parts: Vec<Part> = gm_author::moments(&picture)
        .iter()
        .map(|moment| Part {
            name: moment.name.clone(),
            title: moment.title.clone(),
        })
        .collect();
    let story = &mended(story, &parts);
    order(story, &parts)?;
    let steps: Vec<gm_author::StoryStep> = story
        .steps
        .iter()
        .map(|step| gm_author::StoryStep {
            show: step.show.clone(),
            title: step.title.clone(),
            narration: step.narration.clone(),
            ask: ask(step),
        })
        .collect();
    gm_author::told(subject, picture, &steps).map_err(|error| vec![error.to_string()])
}

/// A lesson with the numbers and the words of a storyboard.
fn retold(story: &Storyboard, lesson: &Exploration) -> Result<Scene, Problems> {
    let mut chosen = BTreeMap::new();
    for parameter in &story.parameters {
        let value = serde_json::from_str::<i32>(&parameter.value)
            .map_err(|_| vec![format!("`{}` is a whole number.", parameter.name)])?;
        chosen.insert(parameter.name.clone(), value);
    }
    let mut scene = lesson
        .scene(&chosen, &Dispatcher::processor())
        .map_err(|error| vec![error.to_string()])?;
    if story.steps.is_empty() {
        return Ok(scene);
    }
    let parts = lesson_parts(&scene);
    let story = &mended(story, &parts);
    let places = order(story, &parts)?;
    let mut steps = Vec::new();
    for (at, old) in scene.steps.iter().enumerate() {
        match places.iter().position(|place| *place == at) {
            Some(told) => {
                let step = &story.steps[told];
                steps.push(Step {
                    title: step.title.clone(),
                    say: (!step.narration.is_empty()).then(|| step.narration.clone()),
                    ask: ask(step),
                    ..old.clone()
                });
            }
            // A scene starts with a step, so the first keeps its own words.
            None if at == 0 => steps.push(old.clone()),
            None => {}
        }
    }
    scene.steps = steps;
    Ok(scene)
}

fn lesson_parts(scene: &Scene) -> Vec<Part> {
    let steps = scene.steps.iter().enumerate();
    steps
        .map(|(at, step)| Part {
            name: format!("step:{}", at + 1),
            title: step.title.clone(),
        })
        .collect()
}

fn lesson_info(lesson: &Exploration) -> Option<TemplateInfo> {
    let scene = lesson
        .scene(&BTreeMap::new(), &Dispatcher::processor())
        .ok()?;
    let parameters: serde_json::Map<String, Value> = lesson
        .parameters
        .iter()
        .map(|known| {
            let about = json!({ "type": "integer", "title": known.label, "minimum": known.min, "maximum": known.max, "default": known.start });
            (known.id.to_owned(), about)
        })
        .collect();
    let parts = lesson_parts(&scene);
    let parts: Vec<String> = parts
        .into_iter()
        .map(|part| format!("{}: {}", part.name, part.title))
        .collect();
    Some(TemplateInfo {
        name: lesson.id.to_owned(),
        description: match &scene.summary {
            Some(summary) => format!("{}. {summary}", scene.title),
            None => scene.title.clone(),
        },
        parameters: Value::Object(parameters),
        parts: parts.join("; "),
    })
}

impl Author for Templates {
    fn templates(&self) -> Vec<TemplateInfo> {
        let mut all = Vec::new();
        if self.library.is_some() {
            all.push(TemplateInfo {
                name: "T-statement".into(),
                description: "What a declaration says, part by part, beside its source. Needs `declaration`.".into(),
                parameters: json!({}),
                parts: "statement; given:0, given:1 and so on, one for each thing that is given; conclusion".into(),
            });
            all.push(TemplateInfo {
                name: "T-proof".into(),
                description: "What a theorem rests on, as layers of a graph that grow up to it. Needs `declaration`, a theorem whose text names others of the library.".into(),
                parameters: json!({}),
                parts: "statement; then the layers, which the first try lists".into(),
            });
            if self.tracer.is_some() {
                all.push(TemplateInfo {
                    name: "T-recursion".into(),
                    description: "The calls that a recursive function makes, beside its code. Lean runs it. Needs `declaration`.".into(),
                    parameters: json!({ "arguments": { "type": "array", "description": "All explicit arguments: whole numbers, truth values or lists of them. Small ones, for at most 24 calls." } }),
                    parts: "definition; call:0, call:1 and so on; values".into(),
                });
            }
        }
        all.extend(gm_explore::all().filter_map(lesson_info));
        all
    }

    fn build(&self, story: &Storyboard) -> Result<Scene, Problems> {
        let mut scene = match (story.template.as_str(), &self.tracer) {
            ("T-statement", _) => self.of_declaration(story, Template::Statement),
            ("T-proof", _) => self.of_declaration(story, Template::Proof),
            ("T-recursion", Some(tracer)) => self.of_calls(story, tracer),
            (name, _) => match gm_explore::find(name) {
                Ok(lesson) => retold(story, lesson),
                Err(_) => Err(vec![format!(
                    "There is no template {name:?}. Use the `name` of one of those you were given."
                )]),
            },
        }?;
        if !story.title.is_empty() {
            story.title.clone_into(&mut scene.title);
        }
        // The first step stays when the storyboard starts later.
        let before = scene.steps.len().saturating_sub(story.steps.len());
        let kept: Vec<usize> = (before..scene.steps.len()).collect();
        self.anchor(&mut scene, story, &kept);
        Ok(scene)
    }

    fn check_layout(&self, scene: &Scene) -> Problems {
        gm_author::check_layout(scene)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn fallback(&self, declaration: Option<&str>, title: &str) -> Scene {
        let drawn = declaration.and_then(|name| {
            let library = self.library.as_ref()?;
            let found = library.find(name)?;
            gm_author::declaration_scene(&library.index, &found, &library.from).ok()
        });
        drawn.unwrap_or_else(|| words(title))
    }
}

/// A scene that only says its title.
fn words(title: &str) -> Scene {
    const CANVAS: Canvas = Canvas {
        w: 1_600_000,
        h: 900_000,
    };
    const ROOM: i32 = 1_400_000;
    let mut title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        "No picture yet".clone_into(&mut title);
    }
    let mut size = 60_000;
    while size > 24_000 && text_width(&title, size) > ROOM {
        size -= 4_000;
    }
    let mut shown = title.clone();
    while text_width(&shown, size) > ROOM {
        shown.pop();
    }
    let node = Node {
        x: Some((CANVAS.w - text_width(&shown, size)) / 2),
        y: Some((CANVAS.h - size) / 2),
        size: Some(size),
        fill: Some(Role::Ink),
        text: Some(shown),
        ..Node::new("title", Kind::Text)
    };
    Scene {
        format: "grandmath.scene".into(),
        version: 1,
        id: "words".into(),
        title: title.clone(),
        summary: None,
        profile: Profile::Core,
        canvas: CANVAS,
        duration: 2_000,
        source: Source {
            origin: Origin::Ai,
            status: Status::Illustration,
            repo: None,
            rev: None,
            module: None,
            declaration: None,
            toolchain: None,
            axioms: None,
            content_hash: None,
        },
        nodes: vec![node],
        tracks: Vec::new(),
        steps: vec![Step {
            t: 0,
            title,
            say: Some("There is no template yet that can draw this.".into()),
            anchor: None,
            ask: None,
        }],
    }
}

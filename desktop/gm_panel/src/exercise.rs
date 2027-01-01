//! An exercise as a file in the editor. The learner edits it like any other Lean file; the
//! proof gate decides whether it is solved.

use std::path::PathBuf;
use std::sync::Arc;

use editor::Editor;
use gm_learn::Topic;
use gm_verify::{Lean, Limits, Project, Sandbox, VerifyError};
use gpui::{App, Context, Window};
use workspace::{OpenOptions, OpenVisible, Workspace};

/// The version that every exercise was checked with.
const TOOLCHAIN: &str = include_str!("../../../proofs/lean-toolchain");
const LAKEFILE: &str = "name = \"exercises\"\n";

/// A Lean project of GrandMath's own, next to its other data.
pub(crate) fn folder() -> PathBuf {
    paths::data_dir().join("exercises")
}

fn file(topic: &Topic) -> PathBuf {
    folder().join(format!("{}.lean", topic.id))
}

/// Writes the exercise if it is not there yet. What the learner wrote stays.
fn prepare(topic: &Topic) -> std::io::Result<PathBuf> {
    let folder = folder();
    std::fs::create_dir_all(&folder)?;
    let file = file(topic);
    for (path, text) in [
        (folder.join("lean-toolchain"), TOOLCHAIN),
        (folder.join("lakefile.toml"), LAKEFILE),
        (file.clone(), topic.file.trim_start()),
    ] {
        if !path.exists() {
            std::fs::write(path, text)?;
        }
    }
    Ok(file)
}

/// Opens the exercise next to its lesson.
pub(crate) fn open(
    workspace: &mut Workspace,
    topic: &Topic,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let file = match prepare(topic) {
        Ok(file) => file,
        Err(error) => {
            workspace.show_error(format!("The exercise could not be written: {error}"), cx);
            return;
        }
    };
    let pane = workspace.adjacent_pane(window, cx);
    let options = OpenOptions {
        visible: Some(OpenVisible::None),
        ..OpenOptions::default()
    };
    log::debug!("the exercise {} opens", topic.id);
    let opening = workspace.open_paths(vec![file], options, Some(pane.downgrade()), window, cx);
    cx.spawn(async move |this, cx| {
        for opened in opening.await.into_iter().flatten() {
            if let Err(error) = opened {
                this.update(cx, |workspace, cx| {
                    workspace.show_error(format!("The exercise could not open: {error}"), cx);
                })
                .ok();
            }
        }
    })
    .detach();
}

/// What the learner has written: in the editor if it is open there, or else in the file.
pub(crate) fn attempt(workspace: &Workspace, topic: &Topic, cx: &App) -> Option<String> {
    let file = file(topic);
    let open = workspace.items_of_type::<Editor>(cx).find(|editor| {
        let buffer = editor.read(cx).buffer().read(cx).as_singleton();
        let open = buffer.and_then(|buffer| {
            let open = buffer.read(cx).file()?.as_local()?;
            Some(open.abs_path(cx))
        });
        open.as_ref() == Some(&file)
    });
    match open {
        Some(editor) => Some(editor.read(cx).text(cx)),
        None => std::fs::read_to_string(file).ok(),
    }
}

/// What Lean made of an attempt, in words for the learner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// With the axioms that the proof rests on.
    Solved {
        toolchain: String,
        axioms: Vec<String>,
    },
    NotYet(String),
    /// Lean could not run here. This says nothing about the proof.
    Unavailable(String),
}

/// Lean for a folder, in a sandbox. The sentence says what is missing.
pub(crate) async fn lean(project: Project) -> Result<Lean, String> {
    let sandbox = Sandbox::detect().await.map_err(|error| error.to_string())?;
    Ok(Lean::new(project, sandbox, Limits::default()))
}

/// The folder of the exercises as a Lean project, which has Lean's own library.
pub(crate) fn project() -> Result<Project, String> {
    let folder = folder();
    std::fs::create_dir_all(&folder)
        .and_then(|()| std::fs::write(folder.join("lean-toolchain"), TOOLCHAIN))
        .map_err(|error| error.to_string())?;
    Project::open(&folder).map_err(|error| {
        format!("{error}. Run this in a terminal: elan toolchain install {TOOLCHAIN}")
    })
}

/// Runs the gate (`GM-VER-1`). It takes seconds, so call it in the background.
pub(crate) fn check(topic: &Topic, attempt: &str) -> Outcome {
    let run = async {
        let project = project();
        let lean = match project {
            Ok(project) => lean(project).await,
            Err(why) => Err(why),
        };
        let lean = match lean {
            Ok(lean) => Arc::new(lean),
            Err(why) => return Outcome::Unavailable(why),
        };
        match lean.gate(&topic.file, attempt).await {
            Ok(verdict) if verdict.accepted => {
                let proved = verdict.finished.into_iter();
                let mut axioms: Vec<_> = proved.flat_map(|proved| proved.axioms).collect();
                axioms.sort_unstable();
                axioms.dedup();
                Outcome::Solved {
                    toolchain: verdict.toolchain,
                    axioms,
                }
            }
            Ok(verdict) => {
                let problems = verdict.problems.iter().map(ToString::to_string);
                Outcome::NotYet(problems.collect::<Vec<_>>().join("\n"))
            }
            Err(error @ VerifyError::CandidateBroken(_)) => Outcome::NotYet(error.to_string()),
            Err(error) => Outcome::Unavailable(error.to_string()),
        }
    };
    gm_ai::block_on(run).unwrap_or_else(|error| Outcome::Unavailable(error.to_string()))
}

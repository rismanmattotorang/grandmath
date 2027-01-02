//! "Try it with": runs a recursive function on the learner's inputs and shows its calls
//! (`T-recursion`). Lean runs it, after a question (`GM-EXT-5`).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gm_extract::{Consent, Lean, arguments};
use gm_scene::Scene;
use gpui::{
    AnyElement, AsyncWindowContext, Context, PromptLevel, SharedString, WeakEntity, Window,
};
use ui::prelude::*;

use super::lens::Lens;
use crate::reach::{self, Label};
use crate::{Opening, Stage};

struct Sample {
    /// The folder with the lakefile.
    folder: PathBuf,
    file: PathBuf,
    /// From the folder to the file, with `/`.
    path: String,
    line: u32,
    function: String,
    arguments: Vec<String>,
}

impl Lens {
    pub(super) fn try_it(&self, cx: &mut Context<Self>) -> AnyElement {
        let running = self.building.is_some();
        v_flex()
            .gap_1()
            .child(
                Label::new("Try it with")
                    .size(LabelSize::Small)
                    .color(Color::Muted),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(self.sample.clone()))
                    .child(
                        reach::button("run-sample", "Show calls")
                            .style(ButtonStyle::Outlined)
                            .disabled(running)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_sample(window, cx);
                            })),
                    ),
            )
            .children(self.refusal.clone().map(|refusal| {
                Label::new(refusal)
                    .size(LabelSize::Small)
                    .color(Color::Error)
            }))
            .into_any_element()
    }

    pub(super) fn run_sample(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.building.is_some() {
            return;
        }
        self.refusal = None;
        cx.notify();
        let sample = match self.sample(cx) {
            Ok(sample) => sample,
            Err(refusal) => {
                self.refusal = Some(refusal.into());
                return;
            }
        };
        let allowed = self.allowed.contains(&sample.folder);
        cx.spawn_in(window, async move |this, cx| {
            if !allowed && !may_run(&sample, cx).await {
                return;
            }
            this.update(cx, |this, _| {
                this.allowed.insert(sample.folder.clone());
            })
            .ok();
            let made = run(&this, sample, cx).await;
            this.update_in(cx, |this, window, cx| {
                this.building = None;
                match made {
                    Ok(scene) => {
                        log::debug!("{} called itself: {} steps", scene.id, scene.steps.len());
                        this.workspace
                            .update(cx, |workspace, cx| {
                                let scene = Arc::new(scene);
                                Stage::open(workspace, scene, Opening::Beside, window, cx);
                            })
                            .ok();
                    }
                    Err(refusal) => this.refusal = Some(refusal.into()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn sample(&self, cx: &mut Context<Self>) -> Result<Sample, String> {
        let arguments = arguments(&self.sample.read(cx).text(cx));
        if arguments.is_empty() {
            return Err("Write its inputs first, with a space between them.".into());
        }
        // That question also says what the build costs.
        if self.needs_build() {
            return Err("Build what this file imports first.".into());
        }
        let here = self.here(cx).ok_or("Put the cursor in the function.")?;
        let buffer = here.buffer.read(cx);
        if buffer.is_dirty() {
            return Err("Save the file first. Lean reads it from the disk.".into());
        }
        let line = here.position.row + 1;
        let function = gm_author::calls_itself(&buffer.text(), line)
            .ok_or("Put the cursor in a function that calls itself.")?;
        let folder = here.file.parent().and_then(gm_lean::project);
        let folder = folder.ok_or("This file is not in a Lean project.")?;
        let below = here.file.strip_prefix(folder).unwrap_or(&here.file);
        Ok(Sample {
            folder: folder.to_path_buf(),
            path: slashes(below),
            line,
            function,
            arguments,
            file: here.file,
        })
    }
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

async fn may_run(sample: &Sample, cx: &mut AsyncWindowContext) -> bool {
    let question = format!("Run {} on this computer?", sample.function);
    let detail = "Lean builds this file, if that is not done yet, and then runs the function. This runs the project's own code and can take long. You can stop it.";
    let answer = cx.update(|window, cx| {
        let answers = &["Run", "Cancel"];
        window.prompt(PromptLevel::Info, &question, Some(detail), answers, cx)
    });
    log::debug!("the lens asks before it runs {}", sample.function);
    match answer {
        Ok(answer) => answer.await == Ok(0),
        Err(_) => false,
    }
}

/// Runs the function in the background and shows what Lake says meanwhile.
async fn run(
    lens: &WeakEntity<Lens>,
    sample: Sample,
    cx: &mut AsyncWindowContext,
) -> Result<Scene, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, mut heard) = futures::channel::mpsc::unbounded::<String>();
    let stopped = stop.clone();
    let working = cx.background_spawn(async move {
        let scratch = std::env::temp_dir().join(format!("grandmath-{}", std::process::id()));
        let module = sample.path.trim_end_matches(".lean").replace('/', ".");
        let given: Vec<&str> = sample.arguments.iter().map(String::as_str).collect();
        let consent = Consent::given_for(&sample.folder);
        let trace = Lean::new(&consent, &sample.folder, &scratch, &stopped)
            .and_then(|lean| {
                lean.build(&module, &mut |line| {
                    sender.unbounded_send(line.to_owned()).ok();
                })?;
                sender
                    .unbounded_send(format!("Running {}…", sample.function))
                    .ok();
                lean.trace(&module, &sample.function, &given)
            })
            .map_err(|error| error.to_string());
        std::fs::remove_dir_all(&scratch).ok();
        let trace = trace?;
        let text = std::fs::read_to_string(&sample.file).map_err(|error| error.to_string())?;
        gm_author::calls_scene(&text, &sample.path, sample.line, &trace)
            .ok_or("The function is not in the file any more.")?
            .map_err(|error| error.to_string())
    });
    let say = |line: SharedString, cx: &mut AsyncWindowContext| {
        lens.update(cx, |lens, cx| {
            lens.building = Some((line, stop.clone()));
            cx.notify();
        })
        .ok();
    };
    say("Asking Lean…".into(), cx);
    while let Some(line) = futures::StreamExt::next(&mut heard).await {
        say(line.into(), cx);
    }
    working.await
}

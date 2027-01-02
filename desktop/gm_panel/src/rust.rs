//! From a Rust function to Lean, next to its code (`SPECS.md`, section 7.3). Nothing is
//! compiled before the learner agrees, and they hear first what will not work (`GM-R2L-2`).

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use editor::Editor;
use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use gm_rust2lean::{
    Concern, Consent, Project, Tools, TranslateError, Translation, concerns, translated_scene,
};
use gm_scene::Scene;
use gpui::{
    App, AppContext as _, AsyncWindowContext, Context, Global, PromptLevel, TaskExt as _, Window,
};
use language::Point;
use workspace::notifications::NotificationId;
use workspace::{OpenOptions, OpenVisible, Toast, Workspace};

use crate::{Opening, Stage};

/// The packages that the learner allowed to compile, until the app closes.
#[derive(Default)]
struct Allowed(HashSet<PathBuf>);
impl Global for Allowed {}

struct Translating;

/// The function at the cursor.
struct Here {
    package: PathBuf,
    /// Below the package, with `/`.
    path: String,
    /// From the open folder to the package, with `/`. Empty if they are the same.
    below: String,
    line: u32,
}

fn folder() -> PathBuf {
    // Where tests and people who build the tools themselves have them.
    std::env::var_os("GRANDMATH_AENEAS").map_or_else(
        || {
            let commit = &gm_rust2lean::AENEAS[..7];
            paths::data_dir().join(format!("tools/aeneas-{commit}"))
        },
        PathBuf::from,
    )
}

fn slashes(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

impl Here {
    fn find(workspace: &Workspace, cx: &mut Context<Workspace>) -> Result<Self, &'static str> {
        const NO_CURSOR: &str = "Put the cursor on a Rust function first.";
        let editor = workspace.active_item_as::<Editor>(cx).ok_or(NO_CURSOR)?;
        let (line, file, unsaved) = editor.update(cx, |editor, cx| {
            let snapshot = editor.display_snapshot(cx);
            let cursor = editor.selections.newest::<Point>(&snapshot).head();
            let unsaved = editor.buffer().read(cx).is_dirty(cx);
            (cursor.row + 1, editor.target_file_abs_path(cx), unsaved)
        });
        let file = file
            .filter(|file| file.extension().is_some_and(|end| end == "rs"))
            .ok_or(NO_CURSOR)?;
        if unsaved {
            return Err("Save the file first. The translation reads it from the disk.");
        }
        let package = file
            .ancestors()
            .find(|folder| folder.join("Cargo.toml").is_file())
            .ok_or("This file is not in a Rust package: there is no Cargo.toml above it.")?
            .to_path_buf();
        let below = workspace
            .visible_worktrees(cx)
            .filter_map(|tree| package.strip_prefix(tree.read(cx).abs_path()).ok())
            .map(slashes)
            .next()
            .unwrap_or_default();
        Ok(Self {
            path: slashes(file.strip_prefix(&package).unwrap_or(&file)),
            package,
            below,
            line,
        })
    }
}

/// Translates the package around the cursor and opens the scene of the function there.
pub(crate) fn translate_at_cursor(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let here = match Here::find(workspace, cx) {
        Ok(here) => here,
        Err(why) => return workspace.show_error(why.to_owned(), cx),
    };
    cx.spawn_in(window, async move |this, cx| {
        let made = make(&this, &here, cx).await;
        this.update_in(cx, |workspace, window, cx| {
            workspace.dismiss_toast(&NotificationId::unique::<Translating>(), cx);
            match made {
                Ok(Some((scene, translation))) => {
                    log::debug!("{} is a scene with {} steps", scene.id, scene.steps.len());
                    Stage::open(workspace, Arc::new(scene), Opening::Beside, window, cx);
                    offer_proofs(workspace, &translation, cx);
                }
                Ok(None) => {}
                Err(error) => workspace.show_error(short(&error), cx),
            }
        })
        .ok();
    })
    .detach();
}

/// What a compiler says can be many pages.
fn short(error: &TranslateError) -> String {
    const LINES: usize = 12;
    let text = error.to_string();
    let lines: Vec<&str> = text.lines().take(LINES).collect();
    lines.join("\n")
}

type This = gpui::WeakEntity<Workspace>;

/// Nothing if the learner said no or stopped it.
async fn make(
    this: &This,
    here: &Here,
    cx: &mut AsyncWindowContext,
) -> Result<Option<(Scene, Translation)>, TranslateError> {
    let package = here.package.clone();
    let (found, missing) = cx
        .background_spawn(async move {
            let found = concerns(&package)?;
            let stop = AtomicBool::new(false);
            match Tools::open(&folder(), &stop) {
                Ok(_) => Ok((found, false)),
                Err(TranslateError::NoTools) if Tools::available() => Ok((found, true)),
                Err(TranslateError::NoTools) => Err(TranslateError::NoRelease),
                Err(error) => Err(error),
            }
        })
        .await?;
    if !may_run(here, &found, missing, cx).await {
        return Ok(None);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, mut heard) = unbounded::<String>();
    let (stopped, package) = (stop.clone(), here.package.clone());
    let (path, line, below) = (here.path.clone(), here.line, here.below.clone());
    let working = cx.background_spawn(async move {
        let mut listen = |line: &str| {
            sender.unbounded_send(line.to_owned()).ok();
        };
        let tools = if missing {
            Tools::install(&folder(), &stopped, &mut listen)?
        } else {
            Tools::open(&folder(), &stopped)?
        };
        let consent = Consent::given_for(&package);
        let project = Project::new(&consent, &package, &tools, &stopped)?;
        let translation = project.translate(&mut listen)?;
        let mut scene = translated_scene(&translation, &path, line)?;
        if !below.is_empty() {
            for anchor in scene
                .steps
                .iter_mut()
                .filter_map(|step| step.anchor.as_mut())
            {
                anchor.path = format!("{below}/{}", anchor.path);
            }
        }
        Ok((scene, translation))
    });
    say(this, "Translating to Lean…", &stop, cx);
    while let Some(line) = heard.next().await {
        let line: String = line.chars().take(160).collect();
        say(this, &line, &stop, cx);
    }
    match working.await {
        Ok(made) => Ok(Some(made)),
        Err(TranslateError::Stopped) => Ok(None),
        Err(error) => Err(error),
    }
}

fn say(this: &This, line: &str, stop: &Arc<AtomicBool>, cx: &mut AsyncWindowContext) {
    let (line, stop) = (line.to_owned(), stop.clone());
    this.update(cx, |workspace, cx| {
        let toast = Toast::new(NotificationId::unique::<Translating>(), line)
            .on_click("Stop", move |_, _| stop.store(true, Ordering::Relaxed));
        workspace.show_toast(toast, cx);
    })
    .ok();
}

async fn may_run(
    here: &Here,
    found: &[Concern],
    missing: bool,
    cx: &mut AsyncWindowContext,
) -> bool {
    let known = cx
        .update(|_, cx| {
            let allowed = cx.try_global::<Allowed>();
            allowed.is_some_and(|allowed| allowed.0.contains(&here.package))
        })
        .unwrap_or_default();
    // What was agreed to stays agreed, but news about the code is always told.
    if known && !missing && found.is_empty() {
        return true;
    }
    let detail = question(found, missing);
    log::debug!(
        "GrandMath asks before it translates, with {} concerns",
        found.len()
    );
    let answer = cx.update(|window, cx| {
        window.prompt(
            PromptLevel::Info,
            "Translate this package to Lean?",
            Some(&detail),
            &["Translate", "Cancel"],
            cx,
        )
    });
    let agreed = match answer {
        Ok(answer) => answer.await == Ok(0),
        Err(_) => false,
    };
    if agreed {
        cx.update(|_, cx: &mut App| {
            cx.default_global::<Allowed>()
                .0
                .insert(here.package.clone());
        })
        .ok();
    }
    agreed
}

fn question(found: &[Concern], missing: bool) -> String {
    const MOST: usize = 4;
    let mut parts = Vec::new();
    if !found.is_empty() {
        let places: Vec<String> = found
            .iter()
            .take(MOST)
            .map(|one| format!("- {}, line {}: {}", one.path, one.line, one.reason))
            .collect();
        let more = match found.len().saturating_sub(MOST) {
            0 => String::new(),
            more => format!("\n- and {more} more"),
        };
        parts.push(format!(
            "These parts will most likely not work. The rest is translated.\n\n{}{more}",
            places.join("\n")
        ));
    }
    parts.push(
        "The package is compiled, which runs its build script and its macros. Its own files stay as they are."
            .to_owned(),
    );
    if missing {
        parts.push(
            "GrandMath first downloads the translators Charon and Aeneas, 160 MB, and the Rust compiler that they need."
                .to_owned(),
        );
    }
    parts.join("\n\n")
}

/// The learner's theorems are one click away.
fn offer_proofs(workspace: &mut Workspace, made: &Translation, cx: &mut Context<Workspace>) {
    struct Translated;
    let words = match made.problems.len() {
        0 => "The package is in Lean now. A file has a theorem to fill in for each function."
            .to_owned(),
        1 => {
            "One part could not be translated. The other functions each have a theorem to fill in."
                .to_owned()
        }
        parts => format!(
            "{parts} problems came up. The functions that were translated each have a theorem to fill in."
        ),
    };
    let (file, this) = (made.proofs.clone(), cx.entity().downgrade());
    let toast = Toast::new(NotificationId::unique::<Translated>(), words).on_click(
        "Open theorems",
        move |window, cx| {
            let file = file.clone();
            this.update(cx, |workspace, cx| {
                let options = OpenOptions {
                    visible: Some(OpenVisible::None),
                    ..OpenOptions::default()
                };
                workspace
                    .open_abs_path(file, options, window, cx)
                    .detach_and_log_err(cx);
            })
            .ok();
        },
    );
    workspace.show_toast(toast.autohide(), cx);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gm_rust2lean::Reason;

    #[test]
    fn the_question_says_what_will_not_work_and_what_runs() {
        let concern = |line| Concern {
            path: "src/lib.rs".into(),
            line,
            reason: Reason::Unsafe,
        };
        let text = question(&(1..=6).map(concern).collect::<Vec<_>>(), true);
        assert!(text.contains("src/lib.rs, line 1: unsafe code"), "{text}");
        assert!(
            text.contains("and 2 more") && text.contains("160 MB"),
            "{text}"
        );
        let text = question(&[], false);
        assert!(
            text.contains("build script") && !text.contains("160 MB"),
            "{text}"
        );
    }
}

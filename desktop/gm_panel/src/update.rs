//! "Check for Updates…" (`SPECS.md`, section 4.4). GrandMath looks only when the learner
//! chooses this, downloads after a question and installs when it restarts (`GM-UPD-1`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use futures::StreamExt as _;
use futures::channel::mpsc::unbounded;
use gm_update::{Place, Release, UpdateError, Waiting, newest};
use gpui::{App, AppContext as _, AsyncWindowContext, Context, Global, PromptLevel, Window};
use util::ResultExt as _;
use workspace::notifications::NotificationId;
use workspace::{Toast, Workspace};

struct Updating;

/// The version that the next restart installs.
struct Next(Option<Waiting>);
impl Global for Next {}

type This = gpui::WeakEntity<Workspace>;

fn place() -> Result<Place, UpdateError> {
    std::env::current_exe()
        .map_err(|_| UpdateError::NotAPackage)
        .and_then(|program| Place::of(&program))
}

/// Removes what the last update left behind.
pub(crate) fn tidy(cx: &mut App) {
    cx.background_spawn(async {
        if let Ok(place) = place() {
            place.tidy().log_err();
        }
    })
    .detach();
}

pub(crate) fn check(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if cx.try_global::<Next>().is_some_and(|next| next.0.is_some()) {
        return workspace::reload(cx);
    }
    say(workspace, "Looking for a newer GrandMath…", None, cx);
    cx.spawn_in(window, async move |this, cx| {
        let ended = update(&this, cx).await;
        quiet(&this, cx);
        this.update(cx, |workspace, cx| match ended {
            Ok(()) | Err(UpdateError::Stopped) => {}
            Err(error) => {
                log::debug!("no update: {error}");
                workspace.show_error(error.to_string(), cx);
            }
        })
        .ok();
    })
    .detach();
}

fn say(
    workspace: &mut Workspace,
    words: &str,
    stop: Option<&Arc<AtomicBool>>,
    cx: &mut Context<Workspace>,
) {
    let mut toast = Toast::new(NotificationId::unique::<Updating>(), words.to_owned());
    if let Some(stop) = stop.cloned() {
        toast = toast.on_click("Stop", move |_, _| stop.store(true, Ordering::Relaxed));
    }
    workspace.show_toast(toast, cx);
}

fn quiet(this: &This, cx: &mut AsyncWindowContext) {
    this.update(cx, |workspace, cx| {
        workspace.dismiss_toast(&NotificationId::unique::<Updating>(), cx);
    })
    .ok();
}

async fn ask(
    title: &str,
    detail: &str,
    answers: &[&str],
    cx: &mut AsyncWindowContext,
) -> Option<usize> {
    let answer =
        cx.update(|window, cx| window.prompt(PromptLevel::Info, title, Some(detail), answers, cx));
    answer.ok()?.await.ok()
}

async fn update(this: &This, cx: &mut AsyncWindowContext) -> Result<(), UpdateError> {
    let (place, found) = cx
        .background_spawn(async {
            let place = place()?;
            // Tests have a release of their own.
            let address = std::env::var("GRANDMATH_RELEASES");
            let address = address.as_deref().unwrap_or(gm_update::RELEASES);
            let found = newest(address, env!("CARGO_PKG_VERSION"), place.package())?;
            Ok::<_, UpdateError>((place, found))
        })
        .await?;
    quiet(this, cx);
    let Some(release) = found else {
        let detail = concat!("You have version ", env!("CARGO_PKG_VERSION"), ".");
        ask("GrandMath is up to date", detail, &["Good"], cx).await;
        return Ok(());
    };
    log::debug!("GrandMath {} is there", release.version);
    let title = format!("GrandMath {} is ready to download", release.version);
    let answers = ["Download", "See what is new", "Not now"];
    match ask(&title, &offer(&release), &answers, cx).await {
        Some(0) => {}
        Some(1) => {
            cx.update(|_, cx| cx.open_url(&release.page)).ok();
            return Ok(());
        }
        _ => return Ok(()),
    }
    let waiting = fetch(this, place, release, cx).await?;
    quiet(this, cx);
    log::debug!("the update waits for a restart");
    let ready = prepare(waiting, cx);
    let detail = "GrandMath asks about unsaved work before it closes. You can also go on and choose Check for Updates again later.";
    let answer = ask("The update is ready", detail, &["Restart", "Later"], cx).await;
    if ready && answer == Some(0) {
        cx.update(|_, cx| workspace::reload(cx)).ok();
    }
    Ok(())
}

fn offer(release: &Release) -> String {
    format!(
        "You have version {}. The download has {} MB and comes from GitHub. It is compared with the checksum that GitHub names.",
        env!("CARGO_PKG_VERSION"),
        release.package.bytes.div_ceil(1_000_000),
    )
}

async fn fetch(
    this: &This,
    place: Place,
    release: Release,
    cx: &mut AsyncWindowContext,
) -> Result<Waiting, UpdateError> {
    let stop = Arc::new(AtomicBool::new(false));
    let (sender, mut heard) = unbounded::<u64>();
    let stopped = stop.clone();
    let working = cx.background_spawn(async move {
        let packed = release.package.download(&stopped, &mut |share| {
            sender.unbounded_send(share).ok();
        })?;
        place.unpack(&packed)
    });
    while let Some(share) = heard.next().await {
        let words = format!("Downloading GrandMath: {share} %");
        this.update(cx, |workspace, cx| say(workspace, &words, Some(&stop), cx))
            .ok();
    }
    working.await
}

/// The new version takes its place at the moment of the restart. The running one still starts
/// itself to talk to Lean, and must not find another version there.
fn prepare(waiting: Waiting, cx: &mut AsyncWindowContext) -> bool {
    cx.update(|_, cx| {
        // On macOS an app is started by its folder, which GPUI knows.
        if !cfg!(target_os = "macos") {
            cx.set_restart_path(waiting.program());
        }
        cx.set_global(Next(Some(waiting)));
        cx.on_app_restart(|cx| {
            if let Some(waiting) = cx.global_mut::<Next>().0.take() {
                waiting.install().log_err();
            }
        })
        .detach();
    })
    .is_ok()
}

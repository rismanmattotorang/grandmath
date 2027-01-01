//! The models of this computer, shared by the whole app (`GM-LOC-4`, `GM-LOC-8`).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::Duration;

use gm_ai::LocalSettings;
use gm_local::{Activity, CancellationToken, Launch, LocalAi, Model, Progress, Store};

/// The app starts this program again to run a model.
pub use gm_local::serve as serve_model;

static LOCAL: Mutex<Option<Arc<LocalAi>>> = Mutex::new(None);
static DOWNLOAD: Mutex<Option<Download>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Local AI with these settings. Other settings than before start it anew.
pub(super) fn ai(settings: &LocalSettings) -> Result<Arc<LocalAi>, String> {
    let mut local = lock(&LOCAL);
    if let Some(local) = local.as_ref()
        && local.settings() == settings
    {
        return Ok(local.clone());
    }
    let launch = Launch::this_program().map_err(|error| error.to_string())?;
    let new = Arc::new(LocalAi::new(settings.clone(), launch));
    let watched = Arc::downgrade(&new);
    std::thread::spawn(move || rest(&watched));
    *local = Some(new.clone());
    Ok(new)
}

/// Gives the memory of an idle model back.
fn rest(local: &Weak<LocalAi>) {
    loop {
        std::thread::sleep(Duration::from_secs(30));
        let Some(local) = local.upgrade() else {
            return;
        };
        local.rest();
    }
}

/// What the model of this computer is doing, for a learner who waits.
pub(super) fn activity() -> Option<String> {
    let local = lock(&LOCAL).clone()?;
    Some(match local.activity() {
        Activity::Off | Activity::Ready => return None,
        Activity::Loading => "The model is being read from the disk. That is needed once.".into(),
        Activity::Reading => "The model reads the question and what was found.".into(),
        Activity::Writing(tokens) => format!("The model writes: {tokens} tokens so far."),
    })
}

/// A model on its way from Hugging Face. It goes on when the settings are closed.
#[derive(Clone)]
pub(super) struct Download {
    pub model: &'static Model,
    pub progress: Option<Progress>,
    /// Set at the end, with what went wrong if something did.
    pub ended: Option<Result<(), String>>,
    stop: CancellationToken,
}

pub(super) fn download() -> Option<Download> {
    lock(&DOWNLOAD).clone()
}

pub(super) fn stop() {
    if let Some(download) = lock(&DOWNLOAD).as_ref() {
        download.stop.cancel();
    }
}

/// One at a time, so that each is as quick as it can be.
pub(super) fn start(store: &Store, model: &'static Model) {
    let mut current = lock(&DOWNLOAD);
    if current.as_ref().is_some_and(|it| it.ended.is_none()) {
        return;
    }
    let stop = CancellationToken::new();
    *current = Some(Download {
        model,
        progress: None,
        ended: None,
        stop: stop.clone(),
    });
    let store = store.clone();
    std::thread::spawn(move || {
        let change = |change: &dyn Fn(&mut Download)| {
            if let Some(download) = lock(&DOWNLOAD).as_mut() {
                change(download);
            }
        };
        let fetched = gm_ai::block_on(store.download(model, &stop, |progress| {
            change(&|download| download.progress = Some(progress));
        }));
        let ended = match fetched {
            Ok(Ok(_)) => Ok(()),
            // The learner stopped it and knows.
            Ok(Err(_)) if stop.is_cancelled() => Ok(()),
            Ok(Err(error)) => Err(error.to_string()),
            Err(error) => Err(error.to_string()),
        };
        if let Err(why) = &ended {
            log::warn!("{} was not downloaded: {why}", model.name);
        }
        change(&|download| download.ended = Some(ended.clone()));
    });
}

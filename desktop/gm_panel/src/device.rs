//! The devices that compute the sums behind a picture (`SPECS.md`, section 10). The graphics
//! card is found and timed once, in the background, and the processor serves until then.

use std::path::{Path, PathBuf};
use std::sync::{LazyLock, OnceLock};

use gm_compute::{Backend, Calibration, Dispatcher, Gpu};
use gpui::{App, AppContext as _};

static PROCESSOR: LazyLock<Dispatcher> = LazyLock::new(Dispatcher::processor);
static MEASURED: OnceLock<Dispatcher> = OnceLock::new();

/// Gives each sum to the device that should finish first (`GM-CMP-1`).
pub(crate) fn devices() -> &'static Dispatcher {
    MEASURED.get().unwrap_or(&PROCESSOR)
}

pub(crate) fn prepare(cx: &App) {
    cx.background_spawn(async {
        MEASURED.get_or_init(|| measured(&file()));
    })
    .detach();
}

fn file() -> PathBuf {
    paths::data_dir().join("devices.json")
}

fn measured(file: &Path) -> Dispatcher {
    let card = match Gpu::new(false) {
        Ok(card) => vec![Box::new(card) as Box<dyn Backend>],
        Err(error) => {
            log::info!("sums stay on the processor: {error}");
            return Dispatcher::processor();
        }
    };
    // A damaged file only means measuring again.
    let known: Calibration = std::fs::read(file)
        .ok()
        .and_then(|text| serde_json::from_slice(&text).ok())
        .unwrap_or_default();
    let dispatcher = Dispatcher::new(card, &known);
    let found = dispatcher.calibration();
    log::info!("sums can use {:?}", found.costs);
    if found != known
        && let Ok(text) = serde_json::to_vec(&found)
        && let Err(error) = std::fs::write(file, text)
    {
        log::warn!("the times of the devices were not kept: {error}");
    }
    dispatcher
}

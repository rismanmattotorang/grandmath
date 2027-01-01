//! What a host and a stage say to each other (`SPECS.md`, section 5.4).

use gm_explore::Setting;
use gm_scene::{Anchor, Scene};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ToStage<'a> {
    Load {
        scene: &'a Scene,
        parameters: &'a [Setting],
        /// Keep the place in the timeline, for the same lesson with another number.
        keep: bool,
    },
    Seek {
        tick: i32,
    },
    Play,
    Pause,
    Theme {
        dark: bool,
    },
}

impl ToStage<'_> {
    /// The call that hands the message to the page. JSON is a part of JavaScript, except
    /// for what ends a script element, which cannot occur here.
    pub fn script(&self) -> serde_json::Result<String> {
        let message = serde_json::to_string(self)?;
        Ok(format!("window.grandmath?.receive({message})"))
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum FromStage {
    Ready,
    Tick {
        tick: i32,
    },
    Select {
        node: String,
    },
    OpenAnchor {
        #[serde(flatten)]
        anchor: Anchor,
    },
    Set {
        parameter: String,
        value: i32,
    },
    Error {
        message: String,
    },
}

/// No message of a stage is longer.
const LONGEST: usize = 16 * 1024;

/// A message of the page, or nothing if this host does not know it.
pub fn read(text: &str) -> Option<FromStage> {
    (text.len() <= LONGEST)
        .then(|| serde_json::from_str(text).ok())
        .flatten()
}

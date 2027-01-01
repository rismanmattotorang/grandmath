//! The whole exchange of a task, kept on this computer for the learner (`GM-AGT-3`,
//! `GM-AGT-37`). Headers, and so keys, are never part of it.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::json;

#[derive(Debug)]
pub(crate) struct Record {
    file: Option<File>,
}

impl Record {
    pub fn none() -> Self {
        Self { file: None }
    }

    pub fn create(folder: &Path, case: &str) -> io::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let file = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(folder.join(format!("{now}-{case}.jsonl")))?;
        Ok(Self { file: Some(file) })
    }

    /// Adds a line. A full disk must not end a task, so the record simply stops.
    pub fn add(&mut self, kind: &str, what: &impl Serialize) {
        if let Some(file) = &mut self.file
            && writeln!(file, "{}", json!({ "kind": kind, "what": what })).is_err()
        {
            self.file = None;
        }
    }
}

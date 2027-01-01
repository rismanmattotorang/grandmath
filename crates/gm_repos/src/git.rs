//! Runs the system's `git`. Arguments are always an array, never a shell line, and nothing
//! from a repository can make git run a program (`GM-REPO-5`).

use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::RepoError;

/// Runs git for one repository.
pub(crate) struct Git<'a> {
    /// The bare repository that holds the history.
    pub folder: &'a Path,
    /// `https` and `ssh`. Tests add `file`.
    pub protocols: &'a [&'a str],
    /// Set by another thread to stop.
    pub stop: &'a AtomicBool,
    /// Gets what git says about its progress.
    pub progress: &'a (dyn Fn(&str) + Sync),
}

impl Git<'_> {
    /// Runs one command and returns what it printed.
    pub fn run(&self, step: &'static str, arguments: &[&str]) -> Result<String, RepoError> {
        let mut command = Command::new("git");
        command.arg("--git-dir").arg(self.folder);
        // Hooks, filters from attributes, and every other protocol are off.
        for setting in [
            "core.hooksPath=/dev/null",
            "core.fsmonitor=false",
            "core.symlinks=false",
            "core.longpaths=true",
            "core.autocrlf=false",
            "submodule.recurse=false",
            "fetch.recurseSubmodules=false",
            "protocol.allow=never",
            "gc.auto=0",
            "maintenance.auto=false",
            "advice.detachedHead=false",
        ] {
            command.arg("-c").arg(setting);
        }
        for protocol in self.protocols {
            command
                .arg("-c")
                .arg(format!("protocol.{protocol}.allow=always"));
        }
        command
            .args(arguments)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .env("LC_ALL", "C")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = command.spawn().map_err(RepoError::NoGit)?;
        let (output, errors) = (child.stdout.take(), child.stderr.take());
        let (printed, message, finished) = std::thread::scope(|scope| {
            let printed = scope.spawn(|| {
                let mut printed = Vec::new();
                if let Some(mut output) = output {
                    // A pipe that breaks ends the text; the exit code tells the rest.
                    let _ = output.read_to_end(&mut printed);
                }
                String::from_utf8_lossy(&printed).into_owned()
            });
            let message =
                scope.spawn(|| errors.map_or_else(String::new, |errors| self.listen(errors)));
            let finished = loop {
                if self.stop.load(Ordering::Relaxed) {
                    // It may have ended by itself just now.
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(RepoError::Stopped);
                }
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => std::thread::sleep(Duration::from_millis(20)),
                    Err(error) => break Err(RepoError::NoGit(error)),
                }
            };
            (
                printed.join().unwrap_or_default(),
                message.join().unwrap_or_default(),
                finished,
            )
        });
        if finished?.success() {
            Ok(printed)
        } else {
            Err(RepoError::Git { step, message })
        }
    }

    /// Passes progress on and returns the last lines that are not progress.
    fn listen(&self, errors: impl Read) -> String {
        const KEPT: usize = 4;
        let mut lines: Vec<String> = Vec::new();
        let mut line = Vec::new();
        for byte in BufReader::new(errors).bytes() {
            let Ok(byte) = byte else { break };
            if byte != b'\r' && byte != b'\n' {
                line.push(byte);
                continue;
            }
            let text = String::from_utf8_lossy(&line).trim().to_owned();
            line.clear();
            if text.contains('%') {
                (self.progress)(&text);
            } else if !text.is_empty() {
                lines.push(text);
            }
        }
        lines.extend((!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned()));
        lines.drain(..lines.len().saturating_sub(KEPT));
        lines.join(" ")
    }
}

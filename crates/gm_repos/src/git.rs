//! Runs the system's `git`. Arguments are always an array, never a shell line, and nothing
//! from a repository can make git run a program (`GM-REPO-5`).

use std::path::Path;
use std::process::Command;
use std::sync::atomic::AtomicBool;

use gm_process::ProcessError;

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
            .env_remove("GIT_INDEX_FILE");
        let mut lines: Vec<String> = Vec::new();
        let printed = gm_process::run(&mut command, self.stop, &mut |line| {
            if line.contains('%') {
                (self.progress)(line);
            } else {
                lines.push(line.to_owned());
            }
        });
        match printed {
            Ok(printed) => Ok(printed),
            Err(ProcessError::Start { source, .. }) => Err(RepoError::NoGit(source)),
            Err(ProcessError::Stopped) => Err(RepoError::Stopped),
            Err(ProcessError::Failed { .. }) => {
                const KEPT: usize = 4;
                lines.drain(..lines.len().saturating_sub(KEPT));
                Err(RepoError::Git {
                    step,
                    message: lines.join(" "),
                })
            }
        }
    }
}

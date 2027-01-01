//! Compiles Lean in the sandbox, and runs the gate.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use tokio::io::{AsyncRead, AsyncReadExt};

use crate::project::Project;
use crate::sandbox::{Access, Sandbox};

/// The name both versions of a file are compiled under. It is the same for both, because
/// the names of private declarations contain it.
const MODULE: &str = "GmTarget";
const GATE: &str = include_str!("../../../lean/gate/Gate.lean");

/// What one run of Lean may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    pub time: Duration,
    pub memory_megabytes: u32,
    /// Output beyond this ends the run.
    pub output_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            time: Duration::from_secs(120),
            memory_megabytes: 4096,
            output_bytes: 1 << 20,
        }
    }
}

/// Lean for one project, confined.
#[derive(Clone, Debug)]
pub struct Lean {
    project: Project,
    sandbox: Sandbox,
    limits: Limits,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warning,
    Information,
}

/// A place in a source file, as Lean counts it: lines from 1, columns from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

/// Something Lean said about a file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub severity: Severity,
    #[serde(rename = "pos")]
    pub position: Position,
    #[serde(rename = "data")]
    pub text: String,
}

/// The result of compiling a file. It is not a verdict.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    pub messages: Vec<Message>,
}

impl Report {
    pub fn errors(&self) -> impl Iterator<Item = &Message> {
        self.messages
            .iter()
            .filter(|message| message.severity == Severity::Error)
    }

    /// Whether the file compiled. Unfinished proofs are warnings, so they compile.
    pub fn compiles(&self) -> bool {
        self.errors().next().is_none()
    }
}

/// A goal that was open in the original and is proved in the candidate.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Proved {
    pub name: String,
    pub statement: String,
    pub axioms: Vec<String>,
}

/// One reason why a candidate was rejected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub code: String,
    pub name: String,
    pub detail: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { code, name, detail } = self;
        match code.as_str() {
            "still-unfinished" => write!(
                formatter,
                "the proof is not finished: it still rests on `sorry`"
            ),
            "statement-changed" => write!(formatter, "the statement of {name} was changed"),
            "definition-changed" => write!(formatter, "the definition {name} was changed"),
            "missing" => write!(formatter, "{name} is no longer there"),
            "forbidden-axiom" => write!(
                formatter,
                "{name} rests on the axiom {detail}, which is not allowed"
            ),
            "new-axiom" => write!(formatter, "the axiom {name} was added"),
            "imports-changed" => write!(formatter, "the imports were changed"),
            "kernel-rejected" => write!(formatter, "Lean's kernel rejected it: {detail}"),
            _ => write!(formatter, "{code}: {name} {detail}"),
        }
    }
}

/// What the gate decided.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Verdict {
    pub accepted: bool,
    pub finished: Vec<Proved>,
    pub problems: Vec<Problem>,
    /// The version of Lean that decided.
    pub toolchain: String,
}

#[derive(Debug)]
pub enum VerifyError {
    /// The run took longer, or said more, than allowed.
    Limit(&'static str),
    /// A file could not be written, or Lean could not be started.
    Io(io::Error),
    /// The original does not compile, so there is nothing to compare with.
    OriginalBroken(Report),
    /// The candidate does not compile.
    CandidateBroken(Report),
    /// The gate itself failed. This is never a proof.
    Gate(String),
}

impl fmt::Display for VerifyError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let first = |report: &Report| {
            report
                .errors()
                .next()
                .map_or_else(String::new, |message| format!(": {}", message.text))
        };
        match self {
            Self::Limit(what) => write!(formatter, "Lean used more {what} than allowed"),
            Self::Io(error) => write!(formatter, "Lean could not run: {error}"),
            Self::OriginalBroken(report) => {
                write!(formatter, "the file has errors of its own{}", first(report))
            }
            Self::CandidateBroken(report) => {
                write!(formatter, "the proof does not compile{}", first(report))
            }
            Self::Gate(why) => write!(formatter, "the proof check failed to run: {why}"),
        }
    }
}

impl std::error::Error for VerifyError {}

impl From<io::Error> for VerifyError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

struct Run {
    output: String,
    errors: String,
    success: bool,
}

impl Lean {
    pub fn new(project: Project, sandbox: Sandbox, limits: Limits) -> Self {
        Self {
            project,
            sandbox,
            limits,
        }
    }

    /// Compiles a file and returns what Lean says about it.
    pub async fn compile(&self, source: &str) -> Result<Report, VerifyError> {
        let folder = work_folder()?;
        self.compile_in(folder.path(), source).await
    }

    /// Decides whether `candidate` proves a goal that `original` leaves open, and changes
    /// nothing that `original` states.
    ///
    /// The caller supplies `original`. It must never come from the model (`GM-AGT-23`).
    pub async fn gate(&self, original: &str, candidate: &str) -> Result<Verdict, VerifyError> {
        let (before, after) = (work_folder()?, work_folder()?);
        let (first, second) = tokio::join!(
            self.compile_in(before.path(), original),
            self.compile_in(after.path(), candidate)
        );
        let (first, second) = (first?, second?);
        if !first.compiles() {
            return Err(VerifyError::OriginalBroken(first));
        }
        if !second.compiles() {
            return Err(VerifyError::CandidateBroken(second));
        }
        let folder = work_folder()?;
        let script = folder.path().join("Gate.lean");
        std::fs::write(&script, GATE)?;
        let (before, after) = (before.path().canonicalize()?, after.path().canonicalize()?);
        let arguments: Vec<&std::ffi::OsStr> = vec![
            "--run".as_ref(),
            script.as_os_str(),
            before.as_os_str(),
            after.as_os_str(),
            MODULE.as_ref(),
        ];
        let run = self
            .run(folder.path(), &[before.clone(), after.clone()], &arguments)
            .await?;
        let verdict = run
            .output
            .lines()
            .last()
            .and_then(|line| serde_json::from_str(line).ok());
        match verdict {
            Some(verdict) if run.success => Ok(verdict),
            _ => Err(VerifyError::Gate(shorten(&format!(
                "{}{}",
                run.output, run.errors
            )))),
        }
    }

    async fn compile_in(&self, folder: &Path, source: &str) -> Result<Report, VerifyError> {
        let file = format!("{MODULE}.lean");
        std::fs::write(folder.join(&file), source)?;
        let compiled = format!("{MODULE}.olean");
        let arguments = ["--json", "-o", &compiled, &file].map(std::ffi::OsStr::new);
        let run = self.run(folder, &[], &arguments).await?;
        let mut report = Report {
            messages: run
                .output
                .lines()
                .filter_map(|line| serde_json::from_str(line).ok())
                .collect(),
        };
        // Lean can fail without a message, for example when an import is not built.
        if !run.success && report.compiles() {
            report.messages.push(Message {
                severity: Severity::Error,
                position: Position { line: 1, column: 0 },
                text: shorten(if run.errors.trim().is_empty() {
                    "Lean stopped without saying why"
                } else {
                    run.errors.trim()
                }),
            });
        }
        Ok(report)
    }

    async fn run(
        &self,
        folder: &Path,
        readable: &[PathBuf],
        arguments: &[&std::ffi::OsStr],
    ) -> Result<Run, VerifyError> {
        let folder = folder.canonicalize()?;
        let programs = self.project.toolchain.join("bin");
        let mut read = vec![self.project.toolchain.clone()];
        read.extend(self.project.libraries.iter().cloned());
        read.extend(readable.iter().cloned());
        let access = Access {
            read: &read,
            write: &folder,
        };
        // `env` sets variables for the confined program only, in the same way everywhere.
        let mut command = self.sandbox.command(Path::new("/usr/bin/env"), &access);
        let libraries = std::env::join_paths(&self.project.libraries)
            .map_err(|error| VerifyError::Gate(error.to_string()))?;
        for (name, value) in [
            ("PATH", programs.as_os_str()),
            ("LEAN_PATH", &libraries),
            ("HOME", folder.as_os_str()),
            ("TMPDIR", folder.as_os_str()),
        ] {
            let mut pair = std::ffi::OsString::from(name);
            pair.push("=");
            pair.push(value);
            command.arg(pair);
        }
        command.arg(programs.join("lean"));
        command.arg(format!("--memory={}", self.limits.memory_megabytes));
        command.args(arguments);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = command.spawn()?;
        let (output, errors) = (child.stdout.take(), child.stderr.take());
        let limit = self.limits.output_bytes;
        // Dropping the child, here or when the caller gives up, ends the process.
        let finished = tokio::time::timeout(self.limits.time, async {
            let (output, errors) =
                tokio::try_join!(read_up_to(output, limit), read_up_to(errors, limit))?;
            Ok::<_, VerifyError>((output, errors, child.wait().await?))
        })
        .await;
        let (output, errors, status) = finished.map_err(|_| VerifyError::Limit("time"))??;
        Ok(Run {
            output,
            errors,
            success: status.success(),
        })
    }
}

async fn read_up_to(
    stream: Option<impl AsyncRead + Unpin>,
    limit: u64,
) -> Result<String, VerifyError> {
    let mut bytes = Vec::new();
    if let Some(stream) = stream {
        stream.take(limit + 1).read_to_end(&mut bytes).await?;
    }
    if bytes.len() as u64 > limit {
        return Err(VerifyError::Limit("output"));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn work_folder() -> io::Result<TempDir> {
    tempfile::Builder::new().prefix("grandmath-").tempdir()
}

fn shorten(text: &str) -> String {
    const LONGEST: usize = 2000;
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text.to_owned(),
    }
}

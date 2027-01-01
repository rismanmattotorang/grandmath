//! Tier E of `SPECS.md` section 7.2: what Lean itself says. Two small Lean programs run
//! with the toolchain of the repository, over modules that are compiled already.
//!
//! Loading a compiled module can run its code, and building it always does. So everything
//! here needs a [`Consent`] (`GM-EXT-5`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::AtomicBool;

use gm_author::{Call, Trace};
use gm_process::ProcessError;
use serde::Deserialize;
use serde::de::DeserializeOwned;

const EXTRACT: &str = include_str!("../../../lean/extractor/Extract.lean");
const TRACE: &str = include_str!("../../../lean/extractor/Trace.lean");

/// The learner has agreed that this repository's code may run on this computer. Make one
/// only from that answer, never from what a repository or a model says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Consent {
    folder: PathBuf,
}

impl Consent {
    pub fn given_for(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
        }
    }
}

/// A declaration as Lean knows it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Declaration {
    pub name: String,
    pub kind: String,
    pub module: String,
    #[serde(rename = "type")]
    pub statement: String,
    pub doc: Option<String>,
    pub line: Option<u32>,
    pub uses_in_type: Vec<String>,
    /// Without those that the type uses already.
    pub uses_in_value: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Axioms {
    pub name: String,
    pub axioms: Vec<String>,
}

#[derive(Deserialize)]
struct TracedCall {
    parent: Option<usize>,
    arguments: Vec<String>,
    value: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ExtractError {
    #[error("Lean was not found. Install it from lean-lang.org, then try again")]
    NoLean,
    #[error("this is not the repository that you allowed to run")]
    NoConsent,
    #[error("{0:?} is not a name in Lean")]
    Name(String),
    #[error("stopped")]
    Stopped,
    #[error("Lean says: {0}")]
    Lean(String),
    #[error("Lean printed something unexpected: {0}")]
    Format(String),
    #[error("cannot write {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// Lean in the folder of one library.
pub struct Lean<'a> {
    folder: PathBuf,
    /// Where the two programs are written. Never inside the library.
    scratch: PathBuf,
    stop: &'a AtomicBool,
}

impl<'a> Lean<'a> {
    /// `folder` has the lakefile. A folder without one can still ask about Lean's own
    /// library.
    pub fn new(
        consent: &Consent,
        folder: &Path,
        scratch: &Path,
        stop: &'a AtomicBool,
    ) -> Result<Self, ExtractError> {
        if !folder.starts_with(&consent.folder) {
            return Err(ExtractError::NoConsent);
        }
        Ok(Self {
            folder: folder.to_path_buf(),
            scratch: scratch.to_path_buf(),
            stop,
        })
    }

    /// Builds one module and what it imports (`GM-EXT-2`). `listen` gets Lake's progress.
    pub fn build(&self, module: &str, listen: &mut dyn FnMut(&str)) -> Result<(), ExtractError> {
        let mut command = self.tool("lake")?;
        command.args(["--no-ansi", "build", name(module)?]);
        self.run(command, listen).map(drop)
    }

    /// Gets Mathlib's built files, so that they need not be built here (`GM-EXT-3`).
    pub fn fetch_mathlib(&self, listen: &mut dyn FnMut(&str)) -> Result<(), ExtractError> {
        let mut command = self.tool("lake")?;
        command.args(["exe", "cache", "get"]);
        self.run(command, listen).map(drop)
    }

    /// Everything that the modules below `prefix` declare. A declaration comes after those
    /// it uses (`GM-EXT-4`).
    pub fn declarations(&self, prefix: &str) -> Result<Vec<Declaration>, ExtractError> {
        let found = self.ask(EXTRACT, "Extract.lean", &[name(prefix)?])?;
        Ok(ordered(found))
    }

    /// The axioms that theorems of a module rest on, directly or not.
    pub fn axioms(&self, module: &str, theorems: &[&str]) -> Result<Vec<Axioms>, ExtractError> {
        let mut arguments = vec!["--axioms", name(module)?];
        for theorem in theorems {
            arguments.push(name(theorem)?);
        }
        self.ask(EXTRACT, "Extract.lean", &arguments)
    }

    /// The calls of a recursive function with these arguments, written in Lean.
    pub fn trace(
        &self,
        module: &str,
        function: &str,
        arguments: &[&str],
    ) -> Result<Trace, ExtractError> {
        let mut all = vec![name(module)?, name(function)?];
        all.extend(arguments);
        let calls: Vec<TracedCall> = self.ask(TRACE, "Trace.lean", &all)?;
        Ok(Trace {
            calls: calls
                .into_iter()
                .map(|call| Call {
                    parent: call.parent,
                    arguments: call.arguments,
                    value: call.value,
                })
                .collect(),
        })
    }

    fn ask<T: DeserializeOwned>(
        &self,
        program: &str,
        file: &str,
        arguments: &[&str],
    ) -> Result<Vec<T>, ExtractError> {
        let path = self.scratch.join(file);
        std::fs::create_dir_all(&self.scratch)
            .and_then(|()| std::fs::write(&path, program))
            .map_err(|source| ExtractError::Write {
                path: path.clone(),
                source,
            })?;
        let is_project = ["lakefile.toml", "lakefile.lean"]
            .iter()
            .any(|file| self.folder.join(file).exists());
        let mut command = if is_project {
            let mut command = self.tool("lake")?;
            command.args(["env", "lean"]);
            command
        } else {
            self.tool("lean")?
        };
        command.arg("--run").arg(&path).args(arguments);
        let printed = self.run(command, &mut |_| {})?;
        printed
            .lines()
            .map(|line| {
                serde_json::from_str(line)
                    .map_err(|error| ExtractError::Format(format!("{error} in {line:.80}")))
            })
            .collect()
    }

    /// An app that was opened with a click does not get the search path of the terminal.
    fn tool(&self, name: &str) -> Result<Command, ExtractError> {
        let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let elan = std::env::var_os("ELAN_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::home_dir().map(|home| home.join(".elan")))
            .map(|elan| elan.join("bin"));
        let listed = std::env::var_os("PATH").unwrap_or_default();
        let program = std::env::split_paths(&listed)
            .chain(elan)
            .map(|folder| folder.join(&file))
            .find(|program| program.is_file())
            .ok_or(ExtractError::NoLean)?;
        let mut command = Command::new(program);
        command.current_dir(&self.folder);
        Ok(command)
    }

    fn run(
        &self,
        mut command: Command,
        listen: &mut dyn FnMut(&str),
    ) -> Result<String, ExtractError> {
        const KEPT: usize = 12;
        let mut said: Vec<String> = Vec::new();
        let result = gm_process::run(&mut command, self.stop, &mut |line| {
            listen(line);
            if said.len() == KEPT {
                said.remove(0);
            }
            said.push(line.to_owned());
        });
        result.map_err(|error| match error {
            ProcessError::Start { .. } => ExtractError::NoLean,
            ProcessError::Stopped => ExtractError::Stopped,
            ProcessError::Failed { printed } => {
                // Lean prints mistakes in a program to the normal output.
                said.extend(printed.lines().take(KEPT).map(str::to_owned));
                ExtractError::Lean(said.join("\n"))
            }
        })
    }
}

/// Cuts what the learner wrote, such as `3 (n + 1) [1, 2]`, into arguments.
pub fn arguments(written: &str) -> Vec<String> {
    let mut found = vec![String::new()];
    let (mut depth, mut in_text) = (0_usize, false);
    for c in written.chars() {
        match c {
            '"' => in_text = !in_text,
            '(' | '[' | '{' | '⟨' if !in_text => depth += 1,
            ')' | ']' | '}' | '⟩' if !in_text => depth = depth.saturating_sub(1),
            _ => {}
        }
        if c.is_whitespace() && depth == 0 && !in_text {
            found.push(String::new());
        } else if let Some(last) = found.last_mut() {
            last.push(c);
        }
    }
    found.retain(|argument| !argument.is_empty());
    found
}

/// Names become arguments of Lean and Lake, so nothing that looks like an option passes.
fn name(text: &str) -> Result<&str, ExtractError> {
    let good = !text.is_empty()
        && !text.starts_with('-')
        && !text.contains(|c: char| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '@' | ':')
        });
    if good {
        Ok(text)
    } else {
        Err(ExtractError::Name(text.to_owned()))
    }
}

/// Puts each declaration after those it uses. Those that use each other, such as a type
/// and its constructors, stay in the order of the file.
pub fn ordered(declarations: Vec<Declaration>) -> Vec<Declaration> {
    let places: HashMap<&str, usize> = declarations
        .iter()
        .enumerate()
        .map(|(at, found)| (found.name.as_str(), at))
        .collect();
    let uses: Vec<Vec<usize>> = declarations
        .iter()
        .enumerate()
        .map(|(at, found)| {
            found
                .uses_in_type
                .iter()
                .chain(&found.uses_in_value)
                .filter_map(|name| places.get(name.as_str()).copied())
                .filter(|used| *used != at)
                .collect()
        })
        .collect();
    let mut order = Vec::with_capacity(declarations.len());
    let mut seen = vec![false; declarations.len()];
    for start in 0..declarations.len() {
        // The walk keeps its own stack: chains can be longer than the thread's.
        let mut walk = vec![(start, 0)];
        if std::mem::replace(&mut seen[start], true) {
            continue;
        }
        while let Some((at, next)) = walk.last_mut() {
            match uses[*at].get(*next).copied() {
                None => {
                    order.push(*at);
                    walk.pop();
                }
                Some(used) => {
                    *next += 1;
                    if !std::mem::replace(&mut seen[used], true) {
                        walk.push((used, 0));
                    }
                }
            }
        }
    }
    let mut declarations: Vec<Option<Declaration>> = declarations.into_iter().map(Some).collect();
    order
        .into_iter()
        .filter_map(|at| declarations[at].take())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declaration(name: &str, uses: &[&str]) -> Declaration {
        Declaration {
            name: name.into(),
            kind: "def".into(),
            module: "M".into(),
            statement: String::new(),
            doc: None,
            line: None,
            uses_in_type: Vec::new(),
            uses_in_value: uses.iter().map(ToString::to_string).collect(),
        }
    }

    #[test]
    fn what_is_used_comes_first_even_with_cycles() {
        let found = ordered(vec![
            declaration("c", &["b", "elsewhere", "c"]),
            declaration("b", &["a"]),
            declaration("a", &[]),
            declaration("x", &["y"]),
            declaration("y", &["x"]),
        ]);
        let names: Vec<&str> = found.iter().map(|found| found.name.as_str()).collect();
        assert_eq!(names, ["a", "b", "c", "y", "x"]);
    }

    #[test]
    fn a_name_cannot_be_an_option_or_a_path() {
        for bad in ["", "--run", "a b", "../x", "@pkg/x", "x:static", "a\nb"] {
            assert!(name(bad).is_err(), "{bad:?}");
        }
        assert!(name("Mathlib.Data.Nat.«odd»'").is_ok());
    }

    #[test]
    fn what_stays_together_is_one_argument() {
        assert_eq!(
            arguments(" 3 (1 + 2)  [1, 2] \"a b\" "),
            ["3", "(1 + 2)", "[1, 2]", "\"a b\""]
        );
        assert!(arguments("  ").is_empty());
    }

    #[test]
    fn consent_is_for_one_folder() {
        let stop = AtomicBool::new(false);
        let consent = Consent::given_for("/repos/a");
        let lean = |folder: &str| Lean::new(&consent, Path::new(folder), Path::new("/tmp"), &stop);
        assert!(lean("/repos/a/lean").is_ok());
        assert!(matches!(lean("/repos/b"), Err(ExtractError::NoConsent)));
        assert!(matches!(lean("/repos/ab"), Err(ExtractError::NoConsent)));
    }
}

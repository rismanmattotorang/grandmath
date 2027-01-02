//! One Rust package and its translation. Everything that is generated goes to
//! [`TRANSLATED`], and the learner's theorems to [`PROOFS`] (`GM-R2L-4`).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use serde::Deserialize;

use crate::tools::{plain, run};
use crate::{Tools, TranslateError, at};

/// Written anew by every translation.
pub const TRANSLATED: &str = ".grandmath/rust2lean";
/// Written once, and then the learner's.
pub const PROOFS: &str = ".grandmath/proofs";

/// The learner has agreed that this package may run here: compiling it runs its build
/// script and its macros (`GM-EXT-5`). Make one only from that answer.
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

/// A function or a type, in Rust and in Lean.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// Such as `euclid::gcd`.
    pub rust: String,
    /// Such as `euclid.gcd`.
    pub lean: String,
    /// Below the folder of the package.
    pub path: String,
    /// Lines of the Rust source, counted from 1.
    pub lines: [u32; 2],
    /// The Lean file, below [`TRANSLATED`].
    pub lean_path: String,
    pub is_type: bool,
    /// It may stop with an error, such as an overflow or a division by zero.
    pub can_fail: bool,
    /// It may run forever, as far as Aeneas can tell.
    pub can_diverge: bool,
    /// A loop of a function, not the function itself.
    pub is_part: bool,
}

#[derive(Clone, Debug)]
pub struct Translation {
    /// The package.
    pub package: PathBuf,
    pub items: Vec<Item>,
    /// What Aeneas could not do. The functions it names have `sorry` instead of a body.
    pub problems: Vec<String>,
    /// The file with the learner's theorems.
    pub proofs: PathBuf,
}

#[derive(Deserialize)]
struct Written {
    functions: Vec<Entry>,
    types: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    lean_name: String,
    lean_file: String,
    rust_name: String,
    is_local: bool,
    source: Option<Place>,
    #[serde(default)]
    can_fail: bool,
    #[serde(default)]
    can_diverge: bool,
    #[serde(rename = "loop")]
    part: Option<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Place {
    file: String,
    begin_line: u32,
    end_line: u32,
}

impl Entry {
    fn item(self, is_type: bool) -> Option<Item> {
        let source = self.source.filter(|_| self.is_local)?;
        Some(Item {
            rust: self.rust_name,
            lean: self.lean_name,
            path: source.file,
            lines: [source.begin_line, source.end_line],
            lean_path: self.lean_file,
            is_type,
            can_fail: self.can_fail,
            can_diverge: self.can_diverge,
            is_part: self.part.is_some(),
        })
    }
}

/// A package that may be translated.
pub struct Project<'a> {
    package: PathBuf,
    tools: &'a Tools,
    stop: &'a AtomicBool,
}

impl<'a> Project<'a> {
    pub fn new(
        consent: &Consent,
        package: &Path,
        tools: &'a Tools,
        stop: &'a AtomicBool,
    ) -> Result<Self, TranslateError> {
        if !package.starts_with(&consent.folder) {
            return Err(TranslateError::NoConsent);
        }
        if !package.join("Cargo.toml").is_file() {
            return Err(TranslateError::NotAPackage(package.to_path_buf()));
        }
        Ok(Self {
            package: package.to_path_buf(),
            tools,
            stop,
        })
    }

    /// Runs Charon and then Aeneas. The package's own files stay as they are.
    pub fn translate(&self, listen: &mut dyn FnMut(&str)) -> Result<Translation, TranslateError> {
        let to = self.package.join(TRANSLATED);
        if to.exists() {
            fs::remove_dir_all(&to).map_err(at(&to))?;
        }
        fs::create_dir_all(&to).map_err(at(&to))?;
        // The learner's own version control should not see what is generated.
        let ignore = to.join(".gitignore");
        fs::write(&ignore, "*\n").map_err(at(&ignore))?;
        let read = to.join("package.llbc");
        let mut charon = self.tools.command("charon");
        charon
            .current_dir(&self.package)
            .env("CARGO_TARGET_DIR", to.join("target"))
            .args(["cargo", "--preset=aeneas", "--dest-file"])
            .arg(&read)
            .args(["--", "--lib"]);
        run(&mut charon, "Charon", self.stop, listen)?;

        let name = self.module(&read)?;
        let mut aeneas = self.tools.command("aeneas");
        aeneas
            .current_dir(&self.package)
            .args([
                "-backend",
                "lean",
                "-split-files",
                "-emit-json",
                "-no-progress-bar",
            ])
            .args(["-subdir", &name, "-dest"])
            .arg(&to)
            .arg(&read);
        // With a function that it cannot translate it writes the others, and then fails.
        let problems = match run(&mut aeneas, "Aeneas", self.stop, listen) {
            Ok(_) => Vec::new(),
            Err(TranslateError::Refused { said, .. }) if to.join("translation.json").is_file() => {
                problems(&said)
            }
            Err(error) => return Err(error),
        };
        let written = to.join("translation.json");
        let text = fs::read(&written).map_err(at(&written))?;
        let written: Written = serde_json::from_slice(&text)?;
        let mut items: Vec<Item> = Vec::new();
        items.extend(
            written
                .types
                .into_iter()
                .filter_map(|entry| entry.item(true)),
        );
        items.extend(
            written
                .functions
                .into_iter()
                .filter_map(|entry| entry.item(false)),
        );
        for item in &mut items {
            if !to.join(&item.lean_path).is_file() {
                item.lean_path = format!("{name}/{}", item.lean_path);
            }
        }
        self.lake(&to, &name)?;
        let proofs = self.proofs(&to, &name, &items)?;
        Ok(Translation {
            package: self.package.clone(),
            items,
            problems,
            proofs,
        })
    }

    /// The name of the Lean library: the crate's, in capitals at each word.
    fn module(&self, read: &Path) -> Result<String, TranslateError> {
        #[derive(Deserialize)]
        struct Read {
            translated: Translated,
        }
        #[derive(Deserialize)]
        struct Translated {
            crate_name: String,
        }
        let text = fs::read(read).map_err(at(read))?;
        let read: Read = serde_json::from_slice(&text)?;
        let words = read.translated.crate_name;
        Ok(words
            .split(|sign: char| !sign.is_alphanumeric())
            .filter_map(|word| {
                let mut signs = word.chars();
                Some(
                    signs
                        .next()?
                        .to_uppercase()
                        .chain(signs)
                        .collect::<String>(),
                )
            })
            .collect())
    }

    /// A Lean project around the translation, so that an editor and `lake` can open it.
    fn lake(&self, to: &Path, name: &str) -> Result<(), TranslateError> {
        let library = self.tools.lean_library();
        let toolchain = library.join("lean-toolchain");
        let to_toolchain = to.join("lean-toolchain");
        fs::copy(&toolchain, &to_toolchain).map_err(at(&toolchain))?;
        let quoted = |text: &str| serde_json::Value::from(text).to_string();
        let lakefile = format!(
            "# Written by GrandMath. Put your theorems into ../proofs.\n\
             name = \"translated\"\n\
             defaultTargets = [{module}]\n\n\
             [[require]]\n\
             name = \"aeneas\"\n\
             path = {library}\n\n\
             [[lean_lib]]\n\
             name = {module}\n\
             globs = [{below}]\n\n\
             [[lean_lib]]\n\
             name = {proofs}\n\
             srcDir = \"../proofs\"\n",
            module = quoted(name),
            below = quoted(&format!("{name}.+")),
            library = quoted(&library.to_string_lossy()),
            proofs = quoted(&format!("{name}Proofs")),
        );
        let file = to.join("lakefile.toml");
        fs::write(&file, lakefile).map_err(at(&file))
    }

    /// A theorem to fill in for each function. A file that is there already is the
    /// learner's, and stays.
    fn proofs(&self, to: &Path, name: &str, items: &[Item]) -> Result<PathBuf, TranslateError> {
        let folder = self.package.join(PROOFS);
        let file = folder.join(format!("{name}Proofs.lean"));
        if file.exists() {
            return Ok(file);
        }
        fs::create_dir_all(&folder).map_err(at(&folder))?;
        let mut text = format!(
            "import {name}.Funs\n\n\
             /-! What the functions of this package do. This file is yours: GrandMath never\n\
             changes it. A theorem here is about the translated function, not about the\n\
             compiled program. -/\n\n\
             open Aeneas Aeneas.Std Result\n"
        );
        for item in items {
            if item.is_type || item.is_part {
                continue;
            }
            let source = to.join(&item.lean_path);
            let lean = fs::read_to_string(&source).map_err(at(&source))?;
            if let Some(stub) = lean_source(&lean, &item.lean)
                .and_then(|(_, excerpt)| stub(item, &excerpt.statement))
            {
                text.push_str(&stub);
            }
        }
        fs::write(&file, text).map_err(at(&file))?;
        Ok(file)
    }
}

/// The errors in what Aeneas said, one line each.
fn problems(said: &str) -> Vec<String> {
    let said = plain(said);
    let found = said
        .lines()
        .filter_map(|line| line.trim().strip_prefix("[Error] "));
    found.map(str::to_owned).collect()
}

/// A declaration in a generated file, with its line.
pub(crate) fn lean_source(text: &str, name: &str) -> Option<(u32, gm_index::Excerpt)> {
    let all = gm_index::scan(text).declarations;
    let line = all.iter().find(|found| found.name == name)?.line;
    Some((line, gm_index::excerpt(text, line)?))
}

/// A theorem with a hole, in the form that Aeneas's tactics expect.
fn stub(item: &Item, statement: &str) -> Option<String> {
    let after_name = statement.split_whitespace().nth(1)?;
    let start = statement.find(after_name)? + after_name.len();
    let rest = &statement[start..];
    // The result follows the last colon outside of brackets.
    let (mut depth, mut end) = (0_i32, None);
    for (at, sign) in rest.char_indices() {
        match sign {
            '(' | '{' | '[' | '⟨' => depth += 1,
            ')' | '}' | ']' | '⟩' => depth -= 1,
            ':' if depth == 0 => {
                end = Some(at);
                break;
            }
            _ => {}
        }
    }
    let given = rest[..end?]
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    let mut names = Vec::new();
    for part in given.split('(').skip(1) {
        let before = part.split(':').next().unwrap_or_default();
        names.extend(before.split_whitespace());
    }
    let call = std::iter::once(item.lean.as_str())
        .chain(names)
        .collect::<Vec<_>>()
        .join(" ");
    let space = if given.is_empty() { "" } else { " " };
    Some(format!(
        "\n/-- Say what `{}` returns in place of `True`, and when. Then prove it. -/\n\
         theorem {}_spec{space}{given} :\n    ∃ result, {call} = ok result ∧ True := by\n  sorry\n",
        item.rust, item.lean
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item() -> Item {
        Item {
            rust: "euclid::gcd".into(),
            lean: "euclid.gcd".into(),
            path: "src/lib.rs".into(),
            lines: [4, 6],
            lean_path: "Euclid/Funs.lean".into(),
            is_type: false,
            can_fail: true,
            can_diverge: true,
            is_part: false,
        }
    }

    #[test]
    fn a_theorem_to_fill_in_repeats_the_arguments() {
        let statement = "def gcd\n  (a : Std.U32) (b : Std.U32) : Result Std.U32";
        let made = stub(&item(), statement).unwrap();
        assert!(made.contains(
            "theorem euclid.gcd_spec (a : Std.U32) (b : Std.U32) :\n    ∃ result, euclid.gcd a b = ok result ∧ True := by\n  sorry"
        ), "{made}");
        let made = stub(&item(), "def gcd {T : Type} (x : T) : Result T").unwrap();
        assert!(made.contains("euclid.gcd x = ok"), "{made}");
        assert!(
            stub(&item(), "def gcd : Result Std.U32")
                .unwrap()
                .contains("gcd_spec :")
        );
    }

    #[test]
    fn errors_are_read_from_what_aeneas_says() {
        let said = "[\u{1b}[91mError\u{1b}[39m] No raw pointers.\nSource: here\n[\u{1b}[93mWarn\u{1b}[39m ] and\n";
        assert_eq!(problems(said), ["No raw pointers."]);
    }
}

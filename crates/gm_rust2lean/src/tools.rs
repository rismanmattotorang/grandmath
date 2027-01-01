//! Charon and Aeneas at fixed commits (`GM-R2L-1`). They come from the release that Aeneas
//! publishes for the commit, and are checked against a checksum that is part of this code.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use gm_process::ProcessError;
use sha2::{Digest as _, Sha256};

use crate::{TranslateError, at};

/// The commit of Aeneas.
pub const AENEAS: &str = "f06cd91e15348b9f52dd41a932ba96f5c3cfbb95";
/// The commit of Charon that this Aeneas names in its `charon-pin`.
pub const CHARON: &str = "bea3fcc27f625ee05ffe2a1acd1d761e8d2f32b9";
/// The Rust compiler that this Charon is built with.
pub const RUST: &str = "nightly-2026-11-25";

const RELEASE: &str =
    "https://github.com/AeneasVerif/aeneas/releases/download/nightly-2026.12.31-f06cd91/";

/// The file of the release for this computer, and its SHA-256.
fn archive() -> Option<(&'static str, &'static str)> {
    Some(match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => (
            "aeneas-linux-x86_64.tar.gz",
            "e9972ba2e1ab3a93dc7fe93fe63b45a1e408c76436a005bed049377f5cb4511b",
        ),
        ("linux", "aarch64") => (
            "aeneas-linux-aarch64.tar.gz",
            "c0449fce719dcb5a5838a8bbd2909a5ecaf12cc1c6f9e01f4985f9d8c499516a",
        ),
        ("macos", "aarch64") => (
            "aeneas-macos-aarch64.tar.gz",
            "3bc4226627d18f7dfbf400bd0edc0a9249a213f53571213f8500f07f01b628eb",
        ),
        _ => return None,
    })
}

/// The two programs, after their versions were checked.
#[derive(Clone, Debug)]
pub struct Tools {
    folder: PathBuf,
}

impl Tools {
    /// Whether GrandMath can get them for this computer.
    pub fn available() -> bool {
        archive().is_some()
    }

    /// The tools in `folder`. Another version is an error, never a guess.
    pub fn open(folder: &Path, stop: &AtomicBool) -> Result<Self, TranslateError> {
        let tools = Self {
            folder: folder.to_path_buf(),
        };
        if !tools.program("charon").is_file() || !tools.program("aeneas").is_file() {
            return Err(TranslateError::NoTools);
        }
        let charon = tools.version("charon", "version", stop)?;
        if !charon.contains(CHARON) {
            return Err(TranslateError::Version {
                program: "Charon",
                found: charon,
                wanted: CHARON,
            });
        }
        let aeneas = tools.version("aeneas", "-version", stop)?;
        // A release says the first 7 digits of the commit, a program built by hand all of them.
        let named = aeneas
            .split(|sign: char| !sign.is_ascii_alphanumeric())
            .any(|word| word.len() >= 7 && AENEAS.starts_with(word));
        if !named {
            return Err(TranslateError::Version {
                program: "Aeneas",
                found: aeneas,
                wanted: AENEAS,
            });
        }
        Ok(tools)
    }

    /// Aeneas's library for Lean.
    pub fn lean_library(&self) -> PathBuf {
        self.folder.join("backends/lean")
    }

    fn program(&self, name: &str) -> PathBuf {
        self.folder
            .join(name)
            .with_extension(std::env::consts::EXE_EXTENSION)
    }

    fn version(
        &self,
        program: &str,
        ask: &str,
        stop: &AtomicBool,
    ) -> Result<String, TranslateError> {
        let mut command = self.command(program);
        command.arg(ask);
        match gm_process::run(&mut command, stop, &mut |_| {}) {
            Ok(said) => Ok(said.trim().chars().take(120).collect()),
            Err(ProcessError::Stopped) => Err(TranslateError::Stopped),
            Err(ProcessError::Start { program, source }) => {
                Err(TranslateError::Start { program, source })
            }
            Err(ProcessError::Failed { .. }) => Ok(String::new()),
        }
    }

    /// One of the programs, without settings that would choose another Rust compiler.
    pub(crate) fn command(&self, program: &str) -> Command {
        let mut command = with_rustup(self.program(program));
        for setting in ["RUSTUP_TOOLCHAIN", "RUSTFLAGS", "RUSTC_WRAPPER", "RUSTC"] {
            command.env_remove(setting);
        }
        command
    }

    /// Downloads the tools into `folder`, and the Rust compiler that they need through
    /// rustup. `listen` hears what is going on. Ask the learner first: it is more than half
    /// a gigabyte.
    pub fn install(
        folder: &Path,
        stop: &AtomicBool,
        listen: &mut dyn FnMut(&str),
    ) -> Result<Self, TranslateError> {
        let (file, checksum) = archive().ok_or(TranslateError::NoRelease)?;
        let parent = folder.parent().unwrap_or(folder);
        fs::create_dir_all(parent).map_err(at(parent))?;
        let packed = download(&format!("{RELEASE}{file}"), stop, listen)?;
        let found = Sha256::digest(&packed);
        let found: String = found.iter().map(|byte| format!("{byte:02x}")).collect();
        if found != checksum {
            return Err(TranslateError::Checksum);
        }
        listen("Unpacking");
        // Only a whole copy gets the final name.
        let fresh = tempfile::tempdir_in(parent).map_err(at(parent))?;
        let mut files = tar::Archive::new(flate2::read::GzDecoder::new(packed.as_slice()));
        files.unpack(fresh.path()).map_err(at(fresh.path()))?;
        if folder.exists() {
            fs::remove_dir_all(folder).map_err(at(folder))?;
        }
        fs::rename(fresh.keep(), folder).map_err(at(folder))?;
        listen("Getting the Rust compiler that Charon uses");
        let mut rustup = with_rustup("rustup");
        rustup.args([
            "toolchain",
            "install",
            RUST,
            "--profile",
            "minimal",
            "--component",
            "rustc-dev,llvm-tools,rust-src,miri",
        ]);
        run(&mut rustup, "rustup", stop, listen)?;
        Self::open(folder, stop)
    }
}

/// A command that finds rustup also where it usually is. An app that is started with a click
/// may not have the search path of the learner's terminal.
fn with_rustup(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    let usual = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".cargo")))
        .map(|cargo| cargo.join("bin"));
    let listed = std::env::var_os("PATH").unwrap_or_default();
    let folders = std::env::split_paths(&listed).chain(usual);
    if let Ok(path) = std::env::join_paths(folders) {
        command.env("PATH", path);
    }
    command
}

/// Runs a program to its end. What it said last explains a failure.
pub(crate) fn run(
    command: &mut Command,
    name: &'static str,
    stop: &AtomicBool,
    listen: &mut dyn FnMut(&str),
) -> Result<String, TranslateError> {
    const LAST: usize = 30;
    let mut said: Vec<String> = Vec::new();
    let ended = gm_process::run(command, stop, &mut |line| {
        let line = plain(line);
        listen(&line);
        if said.len() == LAST {
            said.remove(0);
        }
        said.push(line);
    });
    ended.map_err(|error| match error {
        ProcessError::Stopped => TranslateError::Stopped,
        ProcessError::Start { program, source } => TranslateError::Start { program, source },
        ProcessError::Failed { printed } => {
            let printed = plain(&printed);
            let said = if printed.trim().is_empty() {
                said.join("\n")
            } else {
                printed
            };
            TranslateError::Refused {
                program: name,
                said,
            }
        }
    })
}

/// Text without the codes that colour a terminal.
pub(crate) fn plain(text: &str) -> String {
    let mut signs = text.chars();
    let mut plain = String::with_capacity(text.len());
    while let Some(sign) = signs.next() {
        if sign != '\u{1b}' {
            plain.push(sign);
            continue;
        }
        if signs.next() == Some('[') {
            // The code ends with its first letter.
            signs.by_ref().find(|sign| sign.is_ascii_alphabetic());
        }
    }
    plain
}

fn download(
    address: &str,
    stop: &AtomicBool,
    listen: &mut dyn FnMut(&str),
) -> Result<Vec<u8>, TranslateError> {
    /// The largest release so far has 160 MB.
    const LARGEST: usize = 600 * 1024 * 1024;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(at("the network"))?;
    runtime.block_on(async {
        let client = reqwest::Client::builder()
            .user_agent("grandmath")
            .https_only(true)
            .build()?;
        let mut reply = client.get(address).send().await?.error_for_status()?;
        let all = reply.content_length().unwrap_or_default();
        let (mut packed, mut told) = (Vec::new(), 0);
        while let Some(part) = reply.chunk().await? {
            if stop.load(Ordering::Relaxed) {
                return Err(TranslateError::Stopped);
            }
            packed.extend_from_slice(&part);
            if packed.len() > LARGEST {
                return Err(TranslateError::Checksum);
            }
            let share = (packed.len() as u64 * 100).checked_div(all).unwrap_or(0);
            if share >= told + 5 {
                told = share;
                listen(&format!("Downloading Charon and Aeneas: {share} %"));
            }
        }
        Ok(packed)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    fn stand_in(folder: &Path, name: &str, says: &str) {
        use std::os::unix::fs::PermissionsExt as _;
        let file = folder.join(name);
        fs::write(&file, format!("#!/bin/sh\necho '{says}'\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn another_version_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let stop = AtomicBool::new(false);
        let open = || Tools::open(folder.path(), &stop);
        assert!(matches!(open(), Err(TranslateError::NoTools)));
        stand_in(folder.path(), "charon", &format!("0.1.343 ({CHARON})"));
        stand_in(folder.path(), "aeneas", "aeneas nightly-2026.12.31-f06cd91");
        open().unwrap();
        stand_in(folder.path(), "aeneas", "aeneas nightly-2026.01.01-1234567");
        assert!(matches!(
            open(),
            Err(TranslateError::Version {
                program: "Aeneas",
                ..
            })
        ));
        stand_in(folder.path(), "charon", "0.1.343 (unknown)");
        assert!(matches!(
            open(),
            Err(TranslateError::Version {
                program: "Charon",
                ..
            })
        ));
    }

    #[test]
    fn colours_of_a_terminal_are_taken_out() {
        assert_eq!(plain("[\u{1b}[91mError\u{1b}[39m] no"), "[Error] no");
        assert_eq!(plain("\u{1b}[?25hdone"), "done");
    }
}

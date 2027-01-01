//! Runs a program without network, able to read only what it is given and to write only in
//! one folder (`GM-AGT-9`).

use std::fmt;
use std::path::{Path, PathBuf};

use tokio::process::Command;

/// A way to confine a program, found on this computer and tried once.
#[derive(Clone, Debug)]
pub struct Sandbox {
    kind: Kind,
}

#[derive(Clone, Debug)]
enum Kind {
    /// Linux namespaces through the `bwrap` command.
    Bubblewrap(PathBuf),
    /// The sandbox of macOS through `sandbox-exec`.
    Seatbelt(PathBuf),
}

/// This computer offers no sandbox, so untrusted Lean cannot be compiled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SandboxUnavailable(pub String);

impl fmt::Display for SandboxUnavailable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "AI-written Lean cannot be checked here: {}",
            self.0
        )
    }
}

impl std::error::Error for SandboxUnavailable {}

/// What a confined program may touch.
pub(crate) struct Access<'a> {
    pub read: &'a [PathBuf],
    pub write: &'a Path,
}

const SYSTEM: [&str; 6] = [
    "/usr",
    "/bin",
    "/sbin",
    "/lib",
    "/lib64",
    "/etc/alternatives",
];

impl Sandbox {
    /// Finds the sandbox of this system and checks that it starts.
    pub async fn detect() -> Result<Self, SandboxUnavailable> {
        let (kind, missing) = if cfg!(target_os = "linux") {
            (
                find("bwrap").map(Kind::Bubblewrap),
                "the program bwrap (package bubblewrap) is not installed",
            )
        } else if cfg!(target_os = "macos") {
            let path = PathBuf::from("/usr/bin/sandbox-exec");
            (
                path.is_file().then_some(Kind::Seatbelt(path)),
                "sandbox-exec is missing",
            )
        } else {
            (None, "there is no sandbox for this system yet")
        };
        let sandbox = Self {
            kind: kind.ok_or_else(|| SandboxUnavailable(missing.into()))?,
        };
        sandbox.try_out().await?;
        Ok(sandbox)
    }

    async fn try_out(&self) -> Result<(), SandboxUnavailable> {
        let failed = |why: String| SandboxUnavailable(format!("its sandbox does not start: {why}"));
        let folder = tempfile::tempdir().map_err(|error| failed(error.to_string()))?;
        let work = folder
            .path()
            .canonicalize()
            .map_err(|error| failed(error.to_string()))?;
        let access = Access {
            read: &[],
            write: &work,
        };
        let output = self
            .command(Path::new("/usr/bin/true"), &access)
            .output()
            .await
            .map_err(|error| failed(error.to_string()))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(failed(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ))
        }
    }

    /// A command that runs `program` inside. Its working folder is the writable one, and it
    /// gets an empty environment.
    pub(crate) fn command(&self, program: &Path, access: &Access<'_>) -> Command {
        let mut command = match &self.kind {
            Kind::Bubblewrap(bwrap) => {
                let mut command = Command::new(bwrap);
                command.args([
                    "--unshare-all",
                    "--die-with-parent",
                    "--new-session",
                    "--clearenv",
                ]);
                for folder in SYSTEM {
                    command.args(["--ro-bind-try", folder, folder]);
                }
                command.args(["--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]);
                for folder in access.read {
                    command.arg("--ro-bind").arg(folder).arg(folder);
                }
                command.arg("--bind").arg(access.write).arg(access.write);
                command.arg("--chdir").arg(access.write);
                command.arg("--");
                command
            }
            Kind::Seatbelt(program) => {
                let mut command = Command::new(program);
                command.arg("-p").arg(seatbelt_profile(access.read.len()));
                for (index, folder) in access.read.iter().enumerate() {
                    let mut value = std::ffi::OsString::from(format!("READ{index}="));
                    value.push(folder);
                    command.arg("-D").arg(value);
                }
                let mut value = std::ffi::OsString::from("WRITE=");
                value.push(access.write);
                command.arg("-D").arg(value);
                command.env_clear();
                command
            }
        };
        command
            .arg(program)
            .current_dir(access.write)
            .kill_on_drop(true);
        command
    }
}

/// Everything is refused except what is named. Folders are passed as parameters, so that a
/// strange folder name cannot change the rules.
fn seatbelt_profile(readable: usize) -> String {
    let mut profile = String::from(
        "(version 1)(deny default)(allow process-exec)(allow process-fork)(allow sysctl-read)\
         (allow signal (target self))(allow file-read-metadata)\
         (allow file-read* (literal \"/\") (subpath \"/usr\") (subpath \"/bin\") (subpath \"/System\")\
         (subpath \"/Library/Apple\") (subpath \"/private/var/db/dyld\") (subpath \"/dev\"))\
         (allow file-write* (literal \"/dev/null\"))\
         (allow file-read* file-write* (subpath (param \"WRITE\")))",
    );
    for index in 0..readable {
        profile.push_str(&format!(
            "(allow file-read* (subpath (param \"READ{index}\")))"
        ));
    }
    profile
}

fn find(program: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|folder| folder.join(program))
        .find(|path| path.is_file())
}

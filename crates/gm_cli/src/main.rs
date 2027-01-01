//! `grandmath-cli`: GrandMath's functions without a window.

mod author;
mod index;
mod repo;
mod scene;

use std::fmt;
use std::io::{self, Write};
use std::process::ExitCode;

/// A group of commands. Adding one means a source file of its own and a line in [`GROUPS`].
struct Group {
    /// The first argument.
    name: &'static str,
    usage: &'static str,
    /// Gets the arguments after the name.
    run: fn(&[&str], &mut dyn Write) -> Result<(), Failure>,
}

const GROUPS: [Group; 4] = [scene::GROUP, repo::GROUP, index::GROUP, author::GROUP];

enum Failure {
    Usage(String),
    /// Something the user can read and act on.
    Problem(String),
    Write(io::Error),
}

impl Failure {
    /// For commands that exist, with arguments that do not.
    fn unknown() -> Self {
        Self::Usage("This command is not known.".into())
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Self::Write(error)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(problem) => write!(formatter, "{problem}\n\n{}", usage()),
            Self::Problem(problem) => formatter.write_str(problem),
            Self::Write(error) => write!(formatter, "cannot write the result: {error}"),
        }
    }
}

fn usage() -> String {
    let groups: Vec<&str> = GROUPS.iter().map(|group| group.usage).collect();
    format!("Usage:\n{}", groups.join("\n"))
}

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&arguments, &mut io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        // The reader, such as `head`, has all it wanted.
        Err(Failure::Write(error)) if error.kind() == io::ErrorKind::BrokenPipe => {
            ExitCode::SUCCESS
        }
        Err(failure) => {
            eprintln!("{failure}");
            match failure {
                Failure::Usage(_) => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    match arguments {
        ["-h" | "--help" | "help"] => Ok(writeln!(output, "{}", usage())?),
        ["-V" | "--version"] => Ok(writeln!(
            output,
            "grandmath-cli {}",
            env!("CARGO_PKG_VERSION")
        )?),
        [] => Err(Failure::Usage("No command given.".into())),
        [name, rest @ ..] => GROUPS.iter().find(|group| group.name == *name).map_or_else(
            || Err(Failure::unknown()),
            |group| (group.run)(rest, output),
        ),
    }
}

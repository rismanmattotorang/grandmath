//! `grandmath-cli`: GrandMath's functions without a window.

mod ai;
mod author;
mod explore;
mod index;
mod local;
mod repo;
mod rust;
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

const GROUPS: [Group; 9] = [
    scene::GROUP,
    repo::GROUP,
    index::GROUP,
    author::GROUP,
    explore::GROUP,
    local::GROUP,
    rust::GROUP,
    Group {
        name: "ai",
        usage: "  grandmath-cli ai                            the assistant: its commands and settings",
        run: |rest, output| assistant("ai", rest, output),
    },
    Group {
        name: "mcp",
        usage: "  grandmath-cli mcp [--in <folder>]           serve the library and Lean to a local agent",
        run: |rest, output| assistant("mcp", rest, output),
    },
];

fn assistant(name: &str, rest: &[&str], mut output: &mut dyn Write) -> Result<(), Failure> {
    let arguments: Vec<&str> = std::iter::once(name).chain(rest.iter().copied()).collect();
    ai::run(&arguments, &ai::World::real(), &mut output).map_err(|problem| match problem {
        ai::Problem::Write(error) => Failure::Write(error),
        problem => Failure::Ai(problem),
    })
}

enum Failure {
    Usage(String),
    /// Something the user can read and act on.
    Problem(String),
    Write(io::Error),
    Ai(ai::Problem),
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
            Self::Ai(problem) => problem.fmt(formatter),
        }
    }
}

fn usage() -> String {
    let groups: Vec<&str> = GROUPS
        .iter()
        .map(|group| group.usage)
        .filter(|usage| !usage.is_empty())
        .collect();
    format!("Usage:\n{}", groups.join("\n"))
}

fn main() -> ExitCode {
    // GrandMath starts this program again to run a local model.
    if let Some(served) = gm_local::serve(std::env::args_os().skip(1)) {
        return match served {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("the local model ended: {error}");
                ExitCode::FAILURE
            }
        };
    }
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
                Failure::Usage(_) | Failure::Ai(ai::Problem::Usage(_)) => ExitCode::from(2),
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

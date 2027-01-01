//! `grandmath-cli`: GrandMath's functions without a window.

mod ai;

use std::fmt;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use gm_scene::{Scene, SceneError};

const USAGE: &str = "\
Usage:
  grandmath-cli scene check <file>            check a scene
  grandmath-cli scene eval <file> <tick>...   print the animated values at each tick
  grandmath-cli ai                            the assistant: its commands and settings
  grandmath-cli mcp [--in <folder>]           serve the library and Lean to a local agent";

enum Failure {
    Usage(String),
    Read(String, io::Error),
    Scene(String, SceneError),
    Write(io::Error),
    Ai(ai::Problem),
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(problem) => write!(formatter, "{problem}\n\n{USAGE}"),
            Self::Read(path, error) => write!(formatter, "cannot read {path}: {error}"),
            Self::Scene(path, error) => write!(formatter, "{path} is not a valid scene\n{error}"),
            Self::Write(error) => write!(formatter, "cannot write the result: {error}"),
            Self::Ai(problem) => problem.fmt(formatter),
        }
    }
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
                Failure::Usage(_) | Failure::Ai(ai::Problem::Usage(_)) => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

fn run(arguments: &[&str], output: &mut impl Write) -> Result<(), Failure> {
    match arguments {
        ["-h" | "--help" | "help"] => writeln!(output, "{USAGE}").map_err(Failure::Write),
        ["-V" | "--version"] => {
            writeln!(output, "grandmath-cli {}", env!("CARGO_PKG_VERSION")).map_err(Failure::Write)
        }
        ["scene", "check", file] => {
            let scene = load(file)?;
            writeln!(
                output,
                "ok: {} nodes={} tracks={} steps={}",
                scene.id,
                scene.nodes.len(),
                scene.tracks.len(),
                scene.steps.len()
            )
            .map_err(Failure::Write)
        }
        ["scene", "eval", file, ticks @ ..] if !ticks.is_empty() => {
            let ticks: Vec<i32> = ticks
                .iter()
                .map(|tick| {
                    tick.parse()
                        .map_err(|_| Failure::Usage(format!("{tick:?} is not a tick")))
                })
                .collect::<Result<_, _>>()?;
            let scene = load(file)?;
            for tick in ticks {
                print_values(&scene, tick, output).map_err(Failure::Write)?;
            }
            Ok(())
        }
        ["ai" | "mcp", ..] => match ai::run(arguments, &ai::World::real(), output) {
            Ok(()) => Ok(()),
            Err(ai::Problem::Write(error)) => Err(Failure::Write(error)),
            Err(problem) => Err(Failure::Ai(problem)),
        },
        [] => Err(Failure::Usage("No command given.".into())),
        _ => Err(Failure::Usage("This command is not known.".into())),
    }
}

fn load(file: &str) -> Result<Scene, Failure> {
    let bytes =
        std::fs::read(Path::new(file)).map_err(|error| Failure::Read(file.into(), error))?;
    Scene::from_json(&bytes).map_err(|error| Failure::Scene(file.into(), error))
}

/// One JSON object per line, as `spec/check_scene.py` prints it. Identifiers in a valid
/// scene need no escaping.
fn print_values(scene: &Scene, tick: i32, output: &mut impl Write) -> io::Result<()> {
    write!(output, "{{\"t\":{tick},\"values\":{{")?;
    for (index, (track, value)) in scene.values_at(tick).enumerate() {
        let separator = if index == 0 { "" } else { "," };
        write!(
            output,
            "{separator}\"{}.{}\":{value}",
            track.node,
            track.prop.name()
        )?;
    }
    writeln!(output, "}}}}")
}

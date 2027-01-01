//! `rust`: from a Rust package to Lean and to scenes.

use std::io::Write;
use std::path::Path;
use std::sync::atomic::AtomicBool;

use gm_rust2lean::{Consent, Project, Tools, TranslateError, concerns, translated_scene};

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "rust",
    usage: "  grandmath-cli rust check <package>          list what cannot be translated to Lean
  grandmath-cli rust tools <folder>           download Charon and Aeneas, 160 MB, into a new folder
  grandmath-cli rust scene <package> <file> <line> --tools <folder> --allow-build
                                              translate the package, which compiles it, and print a scene",
    run,
};

fn problem(error: TranslateError) -> Failure {
    Failure::Problem(error.to_string())
}

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    let stop = AtomicBool::new(false);
    match arguments {
        ["check", package] => {
            let found = concerns(Path::new(package)).map_err(problem)?;
            for concern in &found {
                writeln!(
                    output,
                    "{}:{}: {}",
                    concern.path, concern.line, concern.reason
                )?;
            }
            if found.is_empty() {
                return Ok(writeln!(output, "nothing in the way was found")?);
            }
            Err(Failure::Problem(format!("{} places", found.len())))
        }
        ["tools", folder] => {
            Tools::install(Path::new(folder), &stop, &mut |line| eprintln!("{line}"))
                .map_err(problem)?;
            Ok(writeln!(output, "ready")?)
        }
        [
            "scene",
            package,
            file,
            line,
            "--tools",
            folder,
            "--allow-build",
        ] => {
            let line = line
                .parse()
                .map_err(|_| Failure::Usage(format!("{line:?} is not a line number")))?;
            let package = Path::new(package);
            let tools = Tools::open(Path::new(folder), &stop).map_err(problem)?;
            let consent = Consent::given_for(package);
            let project = Project::new(&consent, package, &tools, &stop).map_err(problem)?;
            let made = project.translate(&mut |_| {}).map_err(problem)?;
            for said in &made.problems {
                eprintln!("Aeneas: {said}");
            }
            let scene = translated_scene(&made, file, line).map_err(problem)?;
            let text = serde_json::to_string(&scene)
                .map_err(|error| Failure::Problem(error.to_string()))?;
            Ok(writeln!(output, "{text}")?)
        }
        _ => Err(Failure::unknown()),
    }
}

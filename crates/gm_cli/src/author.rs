//! `author`: scenes from declarations, and the layout check.

use std::io::Write;
use std::path::Path;

use gm_author::{Provenance, check_layout, declaration_scene};
use gm_index::Library;

use crate::index::only;
use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "author",
    usage:
        "  grandmath-cli author scene <index> <name> [<module>]  print the scene of a declaration
  grandmath-cli author sample <index> <count>  make scenes of declarations from all over the library
  grandmath-cli author look <file>            check that a scene's texts can be read",
    run,
};

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    match arguments {
        ["scene", file, name, module @ ..] if module.len() < 2 => {
            let library = Library::open(Path::new(file))?;
            let found = only(&library, name, module.first().copied(), output)?;
            let scene = declaration_scene(&library, &found, &Provenance::default())
                .map_err(|error| Failure::Problem(error.to_string()))?;
            let text = serde_json::to_string(&scene)
                .map_err(|error| Failure::Problem(error.to_string()))?;
            Ok(writeln!(output, "{text}")?)
        }
        ["sample", file, count] => {
            let library = Library::open(Path::new(file))?;
            let count: usize = count
                .parse()
                .map_err(|_| Failure::Usage(format!("{count:?} is not a number")))?;
            sample(&library, count, output)
        }
        ["look", file] => {
            let problems = check_layout(&crate::scene::load(file)?);
            for problem in &problems {
                writeln!(output, "{problem}")?;
            }
            if problems.is_empty() {
                Ok(writeln!(output, "ok")?)
            } else {
                Err(Failure::Problem(format!("{} problems", problems.len())))
            }
        }
        _ => Err(Failure::unknown()),
    }
}

/// Every scene must be valid and readable, whatever the library holds.
fn sample(library: &Library, count: usize, output: &mut dyn Write) -> Result<(), Failure> {
    let modules = library.modules().len();
    let (mut made, mut bad) = (0, 0);
    for (module, _) in library.modules().step_by((modules / count.max(1)).max(1)) {
        let all: Vec<_> = library.declarations(module).collect();
        let Some(found) = all.get(all.len() / 2) else {
            continue;
        };
        made += 1;
        let problems: Vec<String> = match declaration_scene(library, found, &Provenance::default())
        {
            Ok(scene) => check_layout(&scene)
                .iter()
                .map(ToString::to_string)
                .collect(),
            Err(error) => vec![error.to_string()],
        };
        if !problems.is_empty() {
            bad += 1;
            writeln!(
                output,
                "{} {}: {}",
                library.module_name(module),
                found.name,
                problems.join("; ")
            )?;
        }
    }
    writeln!(output, "scenes={made} with problems={bad}")?;
    if bad > 0 {
        return Err(Failure::Problem("some scenes have problems".into()));
    }
    Ok(())
}

//! `index`: what the source text of a Lean library says.

use std::io::Write;
use std::path::Path;

use gm_index::{Declaration, IndexError, Library};

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "index",
    usage: "  grandmath-cli index build <folder> <index>  read a Lean library, or only what changed in it
  grandmath-cli index search <index> <word>...  find declarations by their name
  grandmath-cli index show <index> <name> [<module>]  print a declaration and what it names",
    run,
};

const SHOWN: usize = 30;

impl From<IndexError> for Failure {
    fn from(error: IndexError) -> Self {
        Self::Problem(error.to_string())
    }
}

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    match arguments {
        ["build", folder, file] => {
            let (folder, file) = (Path::new(folder), Path::new(file));
            // An index that cannot be read, or none, means reading everything.
            let library = match Library::open(file) {
                Ok(before) => before.update(folder)?,
                Err(_) => Library::scan(folder)?,
            };
            library.save(file)?;
            let found = library.statistics();
            Ok(writeln!(
                output,
                "modules={} imports={} declarations={} lines={} read={}",
                found.modules, found.imports, found.declarations, found.lines, found.files_read
            )?)
        }
        ["search", file, words @ ..] if !words.is_empty() => {
            let library = Library::open(Path::new(file))?;
            for found in library.search(&words.join(" "), SHOWN) {
                line(&library, &found, output)?;
            }
            Ok(())
        }
        ["show", file, name, module @ ..] if module.len() < 2 => {
            let library = Library::open(Path::new(file))?;
            let mut named = library.declarations_named(name);
            if let [module] = module {
                named.retain(|found| library.module_name(found.module) == *module);
            }
            let found = match named.as_slice() {
                [] => return Err(Failure::Problem(format!("there is no declaration {name}"))),
                [found] => found.clone(),
                several => {
                    for found in several {
                        line(&library, found, output)?;
                    }
                    return Err(Failure::Problem(format!(
                        "{} modules declare {name}: add the name of one",
                        several.len()
                    )));
                }
            };
            line(&library, &found, output)?;
            let Some(uses) = library.uses(&[found])?.pop().flatten() else {
                return Err(Failure::Problem(
                    "the file has changed since the index was made".into(),
                ));
            };
            if let Some(doc) = &uses.excerpt.doc {
                writeln!(output, "\n{doc}")?;
            }
            writeln!(output, "\n{}", uses.excerpt.statement)?;
            for (title, found) in [
                ("Named in the statement", &uses.in_statement),
                ("Named in the proof or value", &uses.in_value),
            ] {
                if !found.is_empty() {
                    writeln!(output, "\n{title}, from source text:")?;
                }
                for found in found {
                    line(&library, found, output)?;
                }
            }
            Ok(())
        }
        _ => Err(Failure::unknown()),
    }
}

fn line(library: &Library, found: &Declaration, output: &mut dyn Write) -> Result<(), Failure> {
    Ok(writeln!(
        output,
        "{} {}  {}:{}",
        found.kind.word(),
        found.name,
        library.module_path(found.module),
        found.line
    )?)
}

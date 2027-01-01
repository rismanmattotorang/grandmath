//! `index`: what the source text of a Lean library says.

use std::io::Write;
use std::path::Path;

use gm_index::{Declaration, IndexError, Library};

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "index",
    usage: "  grandmath-cli index build <folder> <index>  read a Lean library, or only what changed in it
  grandmath-cli index search <index> <word>...  find declarations by their name
  grandmath-cli index show <index> <name> [<module>]  print a declaration and what it names
  grandmath-cli index claims <index> <folder> <map>...  list the theorems that a repository puts forward",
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
            let found = only(&library, name, module.first().copied(), output)?;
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
        ["claims", file, folder, maps @ ..] if !maps.is_empty() => {
            let library = Library::open(Path::new(file))?;
            let maps: Vec<String> = maps.iter().map(ToString::to_string).collect();
            for found in library.claims(Path::new(folder), &maps) {
                line(&library, &found, output)?;
            }
            Ok(())
        }
        _ => Err(Failure::unknown()),
    }
}

/// The one declaration with this name. If several modules have one, lists them instead.
pub fn only(
    library: &Library,
    name: &str,
    module: Option<&str>,
    output: &mut dyn Write,
) -> Result<Declaration, Failure> {
    let mut named = library.declarations_named(name);
    named.retain(|found| module.is_none_or(|module| library.module_name(found.module) == module));
    match named.as_slice() {
        [] => Err(Failure::Problem(format!("there is no declaration {name}"))),
        [found] => Ok(found.clone()),
        several => {
            for found in several {
                line(library, found, output)?;
            }
            Err(Failure::Problem(format!(
                "{} places declare {name}: add the name of a module",
                several.len()
            )))
        }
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

//! `index`: what the source text of a Lean library says.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use gm_graph::{About, Format, Graph, Scope, View};
use gm_index::{Declaration, IndexError, Library};

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "index",
    usage: "  grandmath-cli index build <folder> <index>  read a Lean library, or only what changed in it
  grandmath-cli index search <index> <word>...  find declarations by their name
  grandmath-cli index show <index> <name> [<module>]  print a declaration and what it names
  grandmath-cli index topics <index>          what the library is about, without asking a model
  grandmath-cli index graph <index> <new file>  write its graph: .json, .ttl, .jsonld, .graphml, .nodes.csv or .links.csv
  grandmath-cli index picture <index> <new file.svg> [<name> [<name it rests on>]]  draw what it rests on, or one declaration and what belongs to it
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
        ["topics", file] => {
            let library = Library::open(Path::new(file))?;
            let graph = Graph::of(&library)?;
            for topic in graph.topics(SHOWN, 4) {
                let central = topic.central.iter().filter_map(|at| graph.node(*at));
                let names: Vec<&str> = central.map(|node| node.declaration.name.as_str()).collect();
                writeln!(
                    output,
                    "{} declarations  {}\n  {}",
                    topic.size,
                    topic.ideas.join(", "),
                    names.join(", ")
                )?;
            }
            Ok(())
        }
        ["graph", file, new] => {
            let format = Format::of_file(new).ok_or_else(|| {
                let endings = Format::ENDINGS.map(|(ending, _)| ending).join(", ");
                Failure::Problem(format!("the name of the new file must end in {endings}"))
            })?;
            let library = Library::open(Path::new(file))?;
            let name = library.folder().file_name();
            let name = name.map_or_else(String::new, |name| name.to_string_lossy().into_owned());
            let dump = Graph::of(&library)?.dump(&library, &name);
            if let Some(problem) = dump.problems().first() {
                return Err(Failure::Problem(format!(
                    "the graph does not keep to its schema: {problem}"
                )));
            }
            // Never replaces a file (GM-AGT-8).
            let cannot =
                |error: std::io::Error| Failure::Problem(format!("cannot write {new}: {error}"));
            let created = std::fs::File::create_new(new).map_err(cannot)?;
            let mut writer = std::io::BufWriter::new(created);
            dump.write(format, &mut writer).map_err(cannot)?;
            writer.flush().map_err(cannot)?;
            Ok(writeln!(
                output,
                "entities={} links={}",
                dump.entities.len(),
                dump.links.len()
            )?)
        }
        ["picture", file, new, about @ ..] if about.len() < 3 && new.ends_with(".svg") => {
            let library = Library::open(Path::new(file))?;
            let (view, title) = picture(library, about, output)?;
            let mut created = std::fs::File::create_new(new)
                .map_err(|error| Failure::Problem(format!("cannot write {new}: {error}")))?;
            created.write_all(view.svg(&title).as_bytes())?;
            Ok(writeln!(
                output,
                "things={} links={} of={}",
                view.things.len(),
                view.links.len(),
                view.of
            )?)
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

/// More circles than these are no picture on a page.
const OF_THE_WHOLE: usize = 90;
const AROUND_ONE: usize = 50;

fn picture(
    library: Library,
    about: &[&str],
    output: &mut dyn Write,
) -> Result<(View, String), Failure> {
    let library = Arc::new(library);
    let seen = HashMap::new();
    let mut named = Vec::new();
    for name in about {
        named.push(only(&library, name, None, output)?);
    }
    let scope = Scope::of(&library, named.first())?;
    let mut nodes = Vec::new();
    for found in &named {
        let missing = || Failure::Problem(format!("{} is too far away to be read", found.name));
        nodes.push(scope.find(found).ok_or_else(missing)?);
    }
    match nodes.as_slice() {
        [from, to, ..] => {
            let view = scope.view(About::Between(*from, *to), OF_THE_WHOLE, &seen);
            let (from, to) = (&named[0].name, &named[1].name);
            if view.things.is_empty() {
                let none = format!("nothing in the source text leads from {from} to {to}");
                return Err(Failure::Problem(none));
            }
            Ok((view, format!("How {from} rests on {to}")))
        }
        [one] => {
            let view = scope.view(About::One(*one), AROUND_ONE, &seen);
            Ok((view, format!("{} and what belongs to it", named[0].name)))
        }
        [] => {
            let view = scope.view(About::Whole, OF_THE_WHOLE, &seen);
            Ok((view, "What the library rests on".into()))
        }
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

#[cfg(test)]
mod tests {
    use super::run;

    /// `GM-KG-6`, `GM-KG-7`
    #[test]
    fn topics_are_listed_and_the_graph_goes_into_a_new_file_only() {
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name).to_str().unwrap().to_owned();
        std::fs::create_dir(path("lib")).unwrap();
        let text = "theorem N.add_comm : a := b\ntheorem N.add_assoc : a := N.add_comm\ntheorem N.add_swap : a := N.add_comm N.add_assoc\n";
        std::fs::write(path("lib/A.lean"), text).unwrap();
        let (library, index) = (path("lib"), path("index"));
        let say = |arguments: &[&str]| {
            let mut output = Vec::new();
            run(arguments, &mut output)
                .map(|()| String::from_utf8(output).unwrap())
                .map_err(|failure| failure.to_string())
        };
        say(&["build", &library, &index]).unwrap();
        let topics = say(&["topics", &index]).unwrap();
        assert!(topics.starts_with("3 declarations  addition"), "{topics}");
        assert!(topics.contains("N.add_comm, N.add_assoc"), "{topics}");
        let file = path("graph.ttl");
        say(&["graph", &index, &file]).unwrap();
        let written = std::fs::read_to_string(&file).unwrap();
        assert!(written.contains("gm:d1 gm:uses gm:d0 ."));
        assert!(say(&["graph", &index, &file]).is_err(), "it was replaced");
        assert!(say(&["graph", &index, &path("graph.xml")]).is_err());
        // `GM-KG-8`
        let picture = path("picture.svg");
        let drawn = say(&["picture", &index, &picture, "N.add_swap", "N.add_comm"]).unwrap();
        assert_eq!(drawn, "things=2 links=1 of=3\n");
        assert!(
            std::fs::read_to_string(&picture)
                .unwrap()
                .contains(">N.add_swap</text>")
        );
        assert!(
            say(&["picture", &index, &picture]).is_err(),
            "it was replaced"
        );
        let back = [
            "picture",
            &index,
            &path("b.svg"),
            "N.add_comm",
            "N.add_swap",
        ];
        assert!(say(&back).unwrap_err().contains("nothing in the source"));
    }
}

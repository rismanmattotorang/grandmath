//! `repo`: copies of repositories on this computer.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use gm_repos::{Registry, RepoError, Repository, Store, inspect};

use crate::{Failure, Group};

pub const GROUP: Group = Group {
    name: "repo",
    usage:
        "  grandmath-cli repo list <store>             show the repositories and the commits in use
  grandmath-cli repo add <store> <url>        add a repository by its address
  grandmath-cli repo attach <store> <folder>  use a folder of yours, which is only read
  grandmath-cli repo newer <store> <id>       look for newer commits
  grandmath-cli repo update <store> <id> [<commit>]  get a commit and use it",
    run,
};

/// Set by nothing here: ctrl-c ends the program, and the store copes with that.
static STOP: AtomicBool = AtomicBool::new(false);

impl From<RepoError> for Failure {
    fn from(error: RepoError) -> Self {
        Self::Problem(error.to_string())
    }
}

fn list_file(store: &str) -> PathBuf {
    Path::new(store).join("repos.toml")
}

fn known<'a>(registry: &'a Registry, id: &str) -> Result<&'a Repository, Failure> {
    registry
        .get(id)
        .ok_or_else(|| Failure::Problem(format!("there is no repository {id}")))
}

fn run(arguments: &[&str], output: &mut dyn Write) -> Result<(), Failure> {
    let progress = |line: &str| eprintln!("{line}");
    match arguments {
        ["list", folder] => {
            let store = Store::new(*folder);
            for repository in &Registry::open(&list_file(folder))?.repositories {
                let state = match (&repository.folder, store.current(repository)) {
                    (Some(own), _) => format!("your folder {}", own.display()),
                    (None, Some(rev)) => rev,
                    (None, None) => "not on this computer".into(),
                };
                writeln!(output, "{}  {state}  {}", repository.id, repository.url)?;
            }
            Ok(())
        }
        ["add" | "attach", folder, what] => {
            let file = list_file(folder);
            let mut registry = Registry::open(&file)?;
            let added = if arguments[0] == "add" {
                registry.add(what)?
            } else {
                registry.attach(Path::new(what))?
            };
            writeln!(output, "added {}", added.id)?;
            Ok(registry.save(&file)?)
        }
        ["newer", folder, id] => {
            let registry = Registry::open(&list_file(folder))?;
            let found = Store::new(*folder).newer(known(&registry, id)?, &STOP, &progress)?;
            match found {
                None => writeln!(output, "nothing newer")?,
                Some(found) => writeln!(
                    output,
                    "{} changes {} Lean files",
                    found.rev, found.changed_lean_files
                )?,
            }
            Ok(())
        }
        ["update", folder, id, rev @ ..] if rev.len() < 2 => {
            let registry = Registry::open(&list_file(folder))?;
            let repository = known(&registry, id)?;
            let store = Store::new(*folder);
            let rev = store.update(repository, rev.first().copied(), &STOP, &progress)?;
            let files = store.files(repository).unwrap_or_default();
            let found = inspect(&files);
            Ok(writeln!(
                output,
                "{rev} in {}\nlibrary={} toolchain={} maps={}",
                files.display(),
                found.lean_root.unwrap_or_default(),
                found.toolchain.unwrap_or_default(),
                found.index.join(",")
            )?)
        }
        _ => Err(Failure::unknown()),
    }
}

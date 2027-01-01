//! Ready-made maps (`GM-IDX-3`): the theorems that a repository itself puts forward, from
//! the files of Lean's `comparator`. They say where to start, and prove nothing.

use std::path::Path;

use serde::Deserialize;

use crate::{Declaration, Library};

/// The part of a comparator file that is read here.
#[derive(Deserialize)]
struct Comparator {
    solution_module: String,
    theorem_names: Vec<String>,
}

/// More than this is no help for a start.
const MOST: usize = 2_000;

impl Library {
    /// The main theorems of the repository in `files`, in the order of its own lists.
    /// `maps` are paths from there; the last part may have one `*`. What cannot be read or
    /// is not in the index is left out.
    pub fn claims(&self, files: &Path, maps: &[String]) -> Vec<Declaration> {
        let mut claims = Vec::new();
        for file in maps.iter().flat_map(|map| matching(files, map)) {
            let Some(comparator) = std::fs::read(&file)
                .ok()
                .and_then(|text| serde_json::from_slice::<Comparator>(&text).ok())
            else {
                continue;
            };
            claims.extend(
                comparator
                    .theorem_names
                    .into_iter()
                    .map(|name| (name, comparator.solution_module.clone())),
            );
        }
        claims.truncate(MOST);
        let names: Vec<&str> = claims.iter().map(|(name, _)| name.as_str()).collect();
        self.declarations_of(&names)
            .into_iter()
            .zip(&claims)
            .filter_map(|(mut found, (_, solution))| {
                // The challenge states the same theorem without its proof.
                let solved = found
                    .iter()
                    .position(|found| self.module_name(found.module) == solution)
                    .or_else(|| {
                        found
                            .iter()
                            .position(|found| !self.module_name(found.module).contains("Challenge"))
                    });
                match solved {
                    Some(at) => Some(found.swap_remove(at)),
                    None => found.into_iter().next(),
                }
            })
            .collect()
    }
}

fn matching(files: &Path, map: &str) -> Vec<std::path::PathBuf> {
    let Some((before, after)) = map.split_once('*') else {
        return vec![files.join(map)];
    };
    let (folder, start) = before.rsplit_once('/').unwrap_or(("", before));
    let mut found: Vec<_> = std::fs::read_dir(files.join(folder))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.len() >= start.len() + after.len()
                && name.starts_with(start)
                && name.ends_with(after)
        })
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

//! Which Lean files a folder has, and how to tell that one has not changed.

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use rayon::prelude::*;

use crate::IndexError;

/// Equal marks mean that the file need not be read again.
pub(crate) type Mark = [u8; 16];

pub(crate) struct File {
    /// Below the library's folder, with `/` on every system.
    pub path: String,
    pub mark: Mark,
}

/// Every `.lean` file below `folder`, in order of path. Hidden folders, such as `.lake` with
/// its copies of other libraries, are left out. Links are not followed, so a library cannot
/// point outside its own folder.
pub(crate) fn lean_files(folder: &Path) -> Result<Vec<File>, IndexError> {
    let mut files = visit(folder, String::new())?;
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

fn visit(folder: &Path, prefix: String) -> Result<Vec<File>, IndexError> {
    let read_error = |source| IndexError::Read {
        path: folder.to_path_buf(),
        source,
    };
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        // A name that is not Unicode cannot be a module.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let kind = entry.file_type().map_err(read_error)?;
        if kind.is_dir() && !name.starts_with('.') {
            folders.push((entry.path(), format!("{prefix}{name}/")));
        } else if kind.is_file() && name.ends_with(".lean") {
            let about = entry.metadata().map_err(read_error)?;
            let changed = about
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |time| {
                    u64::try_from(time.as_nanos() & u128::from(u64::MAX)).unwrap_or(0)
                });
            let mut mark = Mark::default();
            mark[..8].copy_from_slice(&about.len().to_le_bytes());
            mark[8..].copy_from_slice(&changed.to_le_bytes());
            files.push(File {
                path: format!("{prefix}{name}"),
                mark,
            });
        }
    }
    let below: Vec<Vec<File>> = folders
        .into_par_iter()
        .map(|(folder, prefix)| visit(&folder, prefix))
        .collect::<Result<_, _>>()?;
    files.extend(below.into_iter().flatten());
    Ok(files)
}

/// Folders that module names start from: the ones a Lake file names, then the library's own.
/// Each is empty or ends with `/`.
pub fn source_roots(folder: &Path) -> Vec<String> {
    let mut roots = Vec::new();
    for (file, assign) in [("lakefile.toml", "="), ("lakefile.lean", ":=")] {
        let Ok(text) = std::fs::read_to_string(folder.join(file)) else {
            continue;
        };
        for line in text.lines() {
            let Some(rest) = line.trim_start().strip_prefix("srcDir") else {
                continue;
            };
            let Some(value) = rest.trim_start().strip_prefix(assign) else {
                continue;
            };
            let Some(name) = value.trim().split('"').nth(1) else {
                continue;
            };
            let root = name.trim_start_matches("./").trim_matches('/');
            if !root.is_empty() && root != "." && folder.join(root).is_dir() {
                roots.push(format!("{root}/"));
            }
        }
    }
    roots.push(String::new());
    roots.dedup();
    roots
}

/// `src/A/B.lean` is the module `A.B` when `src/` is a root.
pub(crate) fn module_name(path: &str, roots: &[String]) -> String {
    let root = roots
        .iter()
        .filter(|root| path.starts_with(root.as_str()))
        .max_by_key(|root| root.len())
        .map_or("", String::as_str);
    path[root.len()..]
        .trim_end_matches(".lean")
        .replace('/', ".")
}

pub(crate) fn read(folder: &Path, path: &str) -> Result<String, IndexError> {
    let path: PathBuf = folder.join(path);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(String::from_utf8(bytes)
            .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())),
        Err(source) => Err(IndexError::Read { path, source }),
    }
}

//! One library: its modules, what they import, and what they declare.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::files::{self, File, Mark, module_name};
use crate::scan::{Excerpt, Kind, Scanned, excerpt, scan};
use crate::{IndexError, search, store};

/// The place of a module in the library, in order of path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ModuleId(pub u32);

impl ModuleId {
    fn index(self) -> usize {
        self.0 as usize
    }
}

/// Where a declaration is. Its text stays in the library until it is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declaration {
    pub name: String,
    pub kind: Kind,
    pub module: ModuleId,
    /// The line of the keyword, counted from 1.
    pub line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Statistics {
    pub modules: usize,
    /// Imports of modules in the same library.
    pub imports: usize,
    pub declarations: usize,
    pub lines: u64,
    /// How many files the last build or update read.
    pub files_read: usize,
}

/// Parts are kept side by side in plain arrays, because a library can hold millions of
/// declarations and opening it must take less than a second (`GM-PERF-5`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Library {
    pub(crate) folder: PathBuf,
    pub(crate) paths: Vec<String>,
    pub(crate) modules: Vec<String>,
    pub(crate) marks: Vec<Mark>,
    pub(crate) lines: Vec<u32>,
    /// For each module, where its imports start in `imports`. One more entry ends the last.
    pub(crate) import_starts: Vec<u32>,
    /// A number below the count of modules is a module here, a higher one is in `outside`.
    pub(crate) imports: Vec<u32>,
    pub(crate) outside: Vec<String>,
    /// Like `import_starts`, for the declarations.
    pub(crate) declaration_starts: Vec<u32>,
    pub(crate) names: search::Names,
    pub(crate) kinds: Vec<u8>,
    pub(crate) declaration_lines: Vec<u32>,
    pub(crate) files_read: usize,
}

/// What one file says, freshly read or from the index before.
struct Entry {
    imports: Vec<String>,
    lines: u32,
    /// The names with a line break after each, in one piece: millions of short strings would
    /// take several times their length in memory.
    names: String,
    kinds: Vec<u8>,
    declaration_lines: Vec<u32>,
    read: bool,
}

impl From<Scanned> for Entry {
    fn from(scanned: Scanned) -> Self {
        let found = &scanned.declarations;
        let length = found.iter().map(|found| found.name.len() + 1).sum();
        let mut names = String::with_capacity(length);
        for found in found {
            names.push_str(&found.name);
            names.push('\n');
        }
        Self {
            lines: scanned.lines,
            names,
            kinds: found.iter().map(|found| found.kind as u8).collect(),
            declaration_lines: found.iter().map(|found| found.line).collect(),
            imports: scanned.imports,
            read: true,
        }
    }
}

impl Library {
    /// Reads every Lean file below `folder`.
    pub fn scan(folder: &Path) -> Result<Self, IndexError> {
        Self::default().update(folder)
    }

    /// Reads only the files that changed since this index was made (`GM-IDX-1`).
    pub fn update(&self, folder: &Path) -> Result<Self, IndexError> {
        let files = files::lean_files(folder)?;
        if files.is_empty() {
            return Err(IndexError::Empty(folder.to_path_buf()));
        }
        let known: HashMap<&str, usize> = self
            .paths
            .iter()
            .enumerate()
            .map(|(index, path)| (path.as_str(), index))
            .collect();
        let entries: Vec<Entry> = files
            .par_iter()
            .map(|file| match known.get(file.path.as_str()) {
                Some(index) if self.marks[*index] == file.mark => Ok(self.entry(*index)),
                _ => files::read(folder, &file.path).map(|text| scan(&text).into()),
            })
            .collect::<Result<_, _>>()?;
        Self::assemble(folder, files, entries)
    }

    fn entry(&self, index: usize) -> Entry {
        let declarations = range(&self.declaration_starts, index);
        Entry {
            imports: self
                .imports_of(index)
                .iter()
                .map(|import| self.import_name(*import).to_owned())
                .collect(),
            lines: self.lines[index],
            names: self.names.lines(declarations.clone()).to_owned(),
            kinds: self.kinds[declarations.clone()].to_vec(),
            declaration_lines: self.declaration_lines[declarations].to_vec(),
            read: false,
        }
    }

    fn assemble(folder: &Path, files: Vec<File>, entries: Vec<Entry>) -> Result<Self, IndexError> {
        let number = |count: usize| u32::try_from(count).map_err(|_| IndexError::TooLarge);
        let roots = files::source_roots(folder);
        let modules: Vec<String> = files
            .iter()
            .map(|file| module_name(&file.path, &roots))
            .collect();
        let mut numbers: HashMap<String, u32> = HashMap::with_capacity(modules.len());
        for (index, module) in modules.iter().enumerate() {
            numbers.entry(module.clone()).or_insert(number(index)?);
        }
        let mut library = Self {
            folder: folder.to_path_buf(),
            modules,
            files_read: entries.iter().filter(|entry| entry.read).count(),
            ..Self::default()
        };
        for (file, entry) in files.into_iter().zip(entries) {
            library.paths.push(file.path);
            library.marks.push(file.mark);
            library.lines.push(entry.lines);
            library.import_starts.push(number(library.imports.len())?);
            let first = library.imports.len();
            for import in entry.imports {
                let next = number(library.modules.len() + library.outside.len())?;
                let target = *numbers.entry(import).or_insert_with_key(|name| {
                    library.outside.push(name.clone());
                    next
                });
                if !library.imports[first..].contains(&target) {
                    library.imports.push(target);
                }
            }
            library
                .declaration_starts
                .push(number(library.kinds.len())?);
            library.names.push_lines(&entry.names)?;
            library.kinds.extend(entry.kinds);
            library.declaration_lines.extend(entry.declaration_lines);
        }
        library.import_starts.push(number(library.imports.len())?);
        library
            .declaration_starts
            .push(number(library.kinds.len())?);
        library.names.finish();
        Ok(library)
    }

    /// Opens an index that [`Library::save`] wrote.
    pub fn open(file: &Path) -> Result<Self, IndexError> {
        store::open(file)
    }

    /// Writes the index so that a reader sees the old one or the new one, never a part.
    pub fn save(&self, file: &Path) -> Result<(), IndexError> {
        store::save(self, file)
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn statistics(&self) -> Statistics {
        let inside = self.modules.len();
        Statistics {
            modules: inside,
            imports: self
                .imports
                .iter()
                .filter(|import| (**import as usize) < inside)
                .count(),
            declarations: self.kinds.len(),
            lines: self.lines.iter().map(|lines| u64::from(*lines)).sum(),
            files_read: self.files_read,
        }
    }

    pub fn modules(&self) -> impl ExactSizeIterator<Item = (ModuleId, &str)> {
        self.modules
            .iter()
            .enumerate()
            .map(|(index, name)| (module_id(index), name.as_str()))
    }

    pub fn module(&self, name: &str) -> Option<ModuleId> {
        self.modules
            .iter()
            .position(|module| module == name)
            .map(module_id)
    }

    pub fn module_name(&self, module: ModuleId) -> &str {
        &self.modules[module.index()]
    }

    /// The file, below [`Library::folder`].
    pub fn module_path(&self, module: ModuleId) -> &str {
        &self.paths[module.index()]
    }

    pub fn module_lines(&self, module: ModuleId) -> u32 {
        self.lines[module.index()]
    }

    /// The modules of this library that `module` imports directly.
    pub fn imports(&self, module: ModuleId) -> impl Iterator<Item = ModuleId> {
        self.imports_of(module.index())
            .iter()
            .filter(|import| (**import as usize) < self.modules.len())
            .map(|import| ModuleId(*import))
    }

    /// Modules of other libraries that `module` imports directly.
    pub fn imports_outside(&self, module: ModuleId) -> impl Iterator<Item = &str> {
        self.imports_of(module.index())
            .iter()
            .filter(|import| (**import as usize) >= self.modules.len())
            .map(|import| self.import_name(*import))
    }

    /// Every module of the library that `module` imports, directly or not.
    pub fn everything_below(&self, module: ModuleId) -> Vec<ModuleId> {
        let mut seen = vec![false; self.modules.len()];
        let (mut found, mut next) = (Vec::new(), vec![module]);
        while let Some(module) = next.pop() {
            for import in self.imports(module) {
                if !std::mem::replace(&mut seen[import.index()], true) {
                    found.push(import);
                    next.push(import);
                }
            }
        }
        found
    }

    /// For every module, the modules that import it directly.
    pub fn importers(&self) -> Vec<Vec<ModuleId>> {
        let mut importers = vec![Vec::new(); self.modules.len()];
        for (module, _) in self.modules() {
            for import in self.imports(module) {
                importers[import.index()].push(module);
            }
        }
        importers
    }

    fn imports_of(&self, index: usize) -> &[u32] {
        &self.imports[range(&self.import_starts, index)]
    }

    fn import_name(&self, import: u32) -> &str {
        let index = import as usize;
        self.modules
            .get(index)
            .unwrap_or_else(|| &self.outside[index - self.modules.len()])
    }

    /// The declarations of a module in the order of its text.
    pub fn declarations(&self, module: ModuleId) -> impl Iterator<Item = Declaration> {
        range(&self.declaration_starts, module.index()).map(|at| self.declaration_at(at))
    }

    /// The declarations with exactly this name. There can be several: modules that are never
    /// imported together may use the same name, such as a challenge and its solution.
    pub fn declarations_named(&self, name: &str) -> Vec<Declaration> {
        self.names
            .find(name)
            .map(|at| self.declaration_at(at))
            .collect()
    }

    /// The same for many names, in one pass over the library.
    pub fn declarations_of(&self, names: &[&str]) -> Vec<Vec<Declaration>> {
        let found = self.names.find_all(&names.iter().copied().collect());
        names
            .iter()
            .map(|name| {
                let places = found.get(name).into_iter().flatten();
                places.map(|at| self.declaration_at(*at)).collect()
            })
            .collect()
    }

    /// The module in a file, by its path below [`Library::folder`].
    pub fn module_at(&self, path: &str) -> Option<ModuleId> {
        self.paths
            .iter()
            .position(|known| known == path)
            .map(module_id)
    }

    pub fn declaration(&self, name: &str, module: ModuleId) -> Option<Declaration> {
        self.declarations(module).find(|found| found.name == name)
    }

    /// Declarations whose name has every word of `query`, the best first. Words match
    /// anywhere, in upper or lower case.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Declaration> {
        self.names
            .search(query, limit)
            .into_iter()
            .map(|at| self.declaration_at(at))
            .collect()
    }

    /// Reads the declaration's text from its file. Nothing if the file has changed so that
    /// no declaration starts there any more.
    pub fn excerpt(&self, declaration: &Declaration) -> Result<Option<Excerpt>, IndexError> {
        let text = files::read(&self.folder, self.module_path(declaration.module))?;
        Ok(excerpt(&text, declaration.line))
    }

    pub(crate) fn declaration_at(&self, at: usize) -> Declaration {
        let module = self
            .declaration_starts
            .partition_point(|start| *start as usize <= at)
            - 1;
        Declaration {
            name: self.names.get(at).to_owned(),
            kind: Kind::ALL[usize::from(self.kinds[at])],
            module: module_id(module),
            line: self.declaration_lines[at],
        }
    }
}

fn range(starts: &[u32], index: usize) -> std::ops::Range<usize> {
    starts[index] as usize..starts[index + 1] as usize
}

fn module_id(index: usize) -> ModuleId {
    // `assemble` refuses a library with more modules than this can count.
    ModuleId(u32::try_from(index).unwrap_or(u32::MAX))
}

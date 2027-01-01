//! The index file: a name, then sections, each a length and plain bytes. Numbers are little
//! endian. A file that is cut off or from another version is refused, and the library is
//! scanned again.

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use crate::files::Mark;
use crate::scan::Kind;
use crate::search::Names;
use crate::{IndexError, Library};

const NAME: &[u8; 16] = b"grandmath index1";

pub(crate) fn save(library: &Library, file: &Path) -> Result<(), IndexError> {
    let fail = |source| IndexError::Write {
        path: file.to_path_buf(),
        source,
    };
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder).map_err(fail)?;
    }
    let partial = file.with_extension(format!("{}.part", std::process::id()));
    let write = || -> std::io::Result<()> {
        let mut output = std::io::BufWriter::new(std::fs::File::create(&partial)?);
        output.write_all(NAME)?;
        let mut section = |bytes: &[u8]| {
            output.write_all(&(bytes.len() as u64).to_le_bytes())?;
            output.write_all(bytes)
        };
        section(library.folder.to_string_lossy().as_bytes())?;
        section(lines(&library.paths).as_bytes())?;
        section(lines(&library.modules).as_bytes())?;
        section(library.marks.as_flattened())?;
        section(&numbers(&library.lines))?;
        section(&numbers(&library.import_starts))?;
        section(&numbers(&library.imports))?;
        section(lines(&library.outside).as_bytes())?;
        section(&numbers(&library.declaration_starts))?;
        section(library.names.text().as_bytes())?;
        section(&library.kinds)?;
        section(&numbers(&library.declaration_lines))?;
        output.into_inner()?.sync_all()
    };
    write()
        .and_then(|()| std::fs::rename(&partial, file))
        .map_err(|error| {
            // Nothing to do if the rest of a failed attempt cannot be removed either.
            let _ = std::fs::remove_file(&partial);
            fail(error)
        })
}

pub(crate) fn open(file: &Path) -> Result<Library, IndexError> {
    let fail = |source| IndexError::Read {
        path: file.to_path_buf(),
        source,
    };
    let input = std::fs::File::open(file).map_err(fail)?;
    let left = input.metadata().map_err(fail)?.len();
    read(Sections { input, left }).map_err(|problem| IndexError::Format {
        path: file.to_path_buf(),
        problem,
    })
}

/// Reads one section at a time, so that a large index is in memory only once.
struct Sections {
    input: std::fs::File,
    left: u64,
}

impl Sections {
    fn take(&mut self, length: u64) -> Result<Vec<u8>, &'static str> {
        const CUT: &str = "it is cut off";
        // Checked first, so that a damaged length cannot ask for all memory.
        self.left = self.left.checked_sub(length).ok_or(CUT)?;
        let mut bytes = vec![0; usize::try_from(length).map_err(|_| CUT)?];
        self.input.read_exact(&mut bytes).map_err(|_| CUT)?;
        Ok(bytes)
    }

    fn bytes(&mut self) -> Result<Vec<u8>, &'static str> {
        let length = self.take(8)?;
        let length = length
            .first_chunk()
            .map_or(0, |bytes| u64::from_le_bytes(*bytes));
        self.take(length)
    }

    fn text(&mut self) -> Result<String, &'static str> {
        String::from_utf8(self.bytes()?).map_err(|_| "its text is damaged")
    }

    fn lines(&mut self) -> Result<Vec<String>, &'static str> {
        Ok(self.text()?.lines().map(str::to_owned).collect())
    }

    fn numbers(&mut self) -> Result<Vec<u32>, &'static str> {
        Ok(self
            .bytes()?
            .as_chunks()
            .0
            .iter()
            .map(|number| u32::from_le_bytes(*number))
            .collect())
    }
}

fn read(mut sections: Sections) -> Result<Library, &'static str> {
    if sections.take(NAME.len() as u64)? != NAME {
        return Err("it starts with something else");
    }
    let library = Library {
        folder: PathBuf::from(sections.text()?),
        paths: sections.lines()?,
        modules: sections.lines()?,
        marks: sections
            .bytes()?
            .as_chunks::<{ size_of::<Mark>() }>()
            .0
            .to_vec(),
        lines: sections.numbers()?,
        import_starts: sections.numbers()?,
        imports: sections.numbers()?,
        outside: sections.lines()?,
        declaration_starts: sections.numbers()?,
        names: Names::from_text(sections.text()?).map_err(|_| "it is too large")?,
        kinds: sections.bytes()?,
        declaration_lines: sections.numbers()?,
        files_read: 0,
    };
    let modules = library.paths.len();
    let declarations = library.kinds.len();
    let targets = modules + library.outside.len();
    let fits = library.modules.len() == modules
        && library.marks.len() == modules
        && library.lines.len() == modules
        && starts_fit(&library.import_starts, modules, library.imports.len())
        && library
            .imports
            .iter()
            .all(|import| (*import as usize) < targets)
        && starts_fit(&library.declaration_starts, modules, declarations)
        && library.names.len() == declarations
        && library.declaration_lines.len() == declarations
        && library
            .kinds
            .iter()
            .all(|kind| usize::from(*kind) < Kind::ALL.len());
    if fits {
        Ok(library)
    } else {
        Err("its parts do not fit together")
    }
}

fn starts_fit(starts: &[u32], count: usize, end: usize) -> bool {
    starts.len() == count + 1
        && starts.first() == Some(&0)
        && starts.last().is_some_and(|last| *last as usize == end)
        && starts.is_sorted()
}

fn lines(parts: &[String]) -> String {
    let mut text = String::new();
    for part in parts {
        text.push_str(part);
        text.push('\n');
    }
    text
}

fn numbers(numbers: &[u32]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

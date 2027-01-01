//! Scanning, updating, saving and opening a small library on disk.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::{Path, PathBuf};

use gm_index::{IndexError, Kind, Library};

/// A folder that is removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("gm-index-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn example(name: &str) -> Folder {
    let folder = Folder::new(name);
    folder.write("lakefile.toml", "name = \"x\"\nsrcDir = \"src\"\n");
    folder.write(
        "src/A.lean",
        "import Mathlib.Data\n\n/-- One. -/\ndef one := 1\n",
    );
    folder.write(
        "src/A/B.lean",
        "import A\nimport A\n\nnamespace A\ntheorem two : one + one = 2 := rfl\nend A\n",
    );
    folder.write("Top.lean", "import A.B\n");
    folder.write(".lake/packages/other/Hidden.lean", "def hidden := 1\n");
    folder.write("notes.txt", "def no := 1\n");
    folder
}

fn modules(library: &Library) -> Vec<&str> {
    library.modules().map(|(_, name)| name).collect()
}

#[test]
fn finds_modules_imports_and_declarations() {
    let folder = example("finds");
    let library = Library::scan(&folder.0).unwrap();
    assert_eq!(modules(&library), ["Top", "A", "A.B"]);
    let b = library.module("A.B").unwrap();
    let imports: Vec<&str> = library.imports(b).map(|m| library.module_name(m)).collect();
    assert_eq!(imports, ["A"]);
    let a = library.module("A").unwrap();
    assert_eq!(
        library.imports_outside(a).collect::<Vec<_>>(),
        ["Mathlib.Data"]
    );
    assert_eq!(library.importers()[a.0 as usize], [b]);
    let top = library.module("Top").unwrap();
    assert_eq!(library.everything_below(top), [b, a]);

    let two = library.declarations_named("A.two").remove(0);
    assert_eq!((two.kind, two.module, two.line), (Kind::Theorem, b, 5));
    assert_eq!(library.module_path(b), "src/A/B.lean");
    let text = library.excerpt(&two).unwrap().unwrap();
    assert_eq!(text.statement, "theorem two : one + one = 2");
    assert_eq!(library.search("one", 5).len(), 1);
    assert_eq!(library.declarations_named("hidden"), []);
}

#[test]
fn an_update_reads_only_what_changed() {
    let folder = example("update");
    let first = Library::scan(&folder.0).unwrap();
    assert_eq!(first.statistics().files_read, 3);
    assert_eq!(first.update(&folder.0).unwrap().statistics().files_read, 0);

    folder.write("src/A.lean", "def one := 1\ndef eleven := 11\n");
    std::fs::remove_file(folder.0.join("Top.lean")).unwrap();
    let second = first.update(&folder.0).unwrap();
    assert_eq!(second.statistics().files_read, 1);
    assert_eq!(modules(&second), ["A", "A.B"]);
    assert!(
        !second.declarations_named("eleven").is_empty()
            && !second.declarations_named("A.two").is_empty()
    );
    // The same as starting again, apart from how much was read.
    let fresh = Library::scan(&folder.0).unwrap();
    let file = folder.0.join("index");
    let saved = |library: &Library| {
        library.save(&file).unwrap();
        std::fs::read(&file).unwrap()
    };
    assert_eq!(saved(&second), saved(&fresh));
}

#[test]
fn a_saved_index_opens_again_and_a_damaged_one_is_refused() {
    let folder = example("saved");
    let library = Library::scan(&folder.0).unwrap();
    let file = folder.0.join("below/index");
    library.save(&file).unwrap();
    let opened = Library::open(&file).unwrap();
    assert_eq!(opened.search("two", 5), library.search("two", 5));
    assert_eq!(opened.folder(), Path::new(&folder.0));

    let bytes = std::fs::read(&file).unwrap();
    for end in [0, 15, 16, 40, bytes.len() - 1] {
        std::fs::write(&file, &bytes[..end]).unwrap();
        assert!(
            matches!(Library::open(&file), Err(IndexError::Format { .. })),
            "{end}"
        );
    }
}

#[test]
fn a_folder_without_lean_is_an_error() {
    let folder = Folder::new("empty");
    assert!(matches!(
        Library::scan(&folder.0),
        Err(IndexError::Empty(_))
    ));
}

#[test]
fn finds_what_a_declaration_names_through_its_imports() {
    let folder = example("uses");
    folder.write(
        "src/A/C.lean",
        "import A.B\nopen A\n\nnamespace Z\ndef half := 0\ntheorem later : two = two := rfl\n\
         /-- Not one. -/\ntheorem use (h : one = 1) : half = 0 := by\n  simp [two, hidden, later2]\n\
         theorem later2 : 1 = 1 := rfl\nend Z\n",
    );
    // Nobody imports it, so its `one` cannot be meant.
    folder.write("src/Other.lean", "def Z.one := 2\n");
    let library = Library::scan(&folder.0).unwrap();
    let declaration = library.declarations_named("Z.use").remove(0);
    let uses = library.uses(&[declaration]).unwrap().remove(0).unwrap();
    let names = |found: &[gm_index::Declaration]| -> Vec<String> {
        found.iter().map(|found| found.name.clone()).collect()
    };
    assert_eq!(names(&uses.in_statement), ["one", "Z.half"]);
    assert_eq!(names(&uses.in_value), ["A.two"]);
}

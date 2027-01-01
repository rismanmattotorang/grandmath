//! Where this GrandMath is installed, and how another version takes its place.

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use crate::{UpdateError, at};

/// A package holds this file. It says which download the installation came from, such as
/// `GrandMath-linux-x86_64.tar.gz`. A copy from the source code or from a system's own package
/// has none, and is left alone.
const LABEL: &str = "grandmath-package";
/// Holds the version before, until its program has ended.
const BEFORE: &str = ".before-update";
/// Holds the version that waits for the restart. It is inside the installation, so that it is
/// on the same disk and the files can change places at once.
const NEXT: &str = ".next-update";

/// An installation that can update itself.
#[derive(Clone, Debug)]
pub struct Place {
    /// The folder that the package unpacks to.
    folder: PathBuf,
    /// Below the folder.
    program: PathBuf,
    package: String,
}

/// A new version that is unpacked and checked, next to the installed one.
#[derive(Debug)]
pub struct Waiting {
    place: Place,
    root: PathBuf,
}

fn label_below(folder: &Path) -> Option<PathBuf> {
    // macOS signs everything in an app, so the file is where an app has its resources.
    [LABEL.into(), Path::new("Contents/Resources").join(LABEL)]
        .into_iter()
        .map(|below: PathBuf| folder.join(below))
        .find(|label| label.is_file())
}

impl Place {
    /// The installation that `program` belongs to.
    pub fn of(program: &Path) -> Result<Self, UpdateError> {
        let program = program.canonicalize().map_err(at(program))?;
        // grandmath.exe, bin/grandmath or Contents/MacOS/grandmath
        for folder in program.ancestors().skip(1).take(3) {
            let Some(label) = label_below(folder) else {
                continue;
            };
            let package = fs::read_to_string(&label).map_err(at(&label))?;
            return Ok(Self {
                program: program
                    .strip_prefix(folder)
                    .map_err(|_| UpdateError::NotAPackage)?
                    .to_path_buf(),
                folder: folder.to_path_buf(),
                package: package.trim().to_owned(),
            });
        }
        Err(UpdateError::NotAPackage)
    }

    /// The name of the download for this installation.
    pub fn package(&self) -> &str {
        &self.package
    }

    pub fn program(&self) -> PathBuf {
        self.folder.join(&self.program)
    }

    /// Removes what the last update left. A program that runs cannot be removed on Windows, so
    /// the next start does it.
    pub fn tidy(&self) -> Result<(), UpdateError> {
        for rest in [BEFORE, NEXT] {
            let rest = self.folder.join(rest);
            if rest.exists() {
                fs::remove_dir_all(&rest).map_err(at(&rest))?;
            }
        }
        Ok(())
    }

    /// Unpacks a package and looks whether it is GrandMath. What is installed does not change.
    pub fn unpack(&self, packed: &[u8]) -> Result<Waiting, UpdateError> {
        self.tidy()?;
        let next = self.folder.join(NEXT);
        fs::create_dir(&next).map_err(at(&next))?;
        let root = self.unpack_into(&next, packed);
        if root.is_err() {
            let _ = self.tidy();
        }
        Ok(Waiting {
            place: self.clone(),
            root: root?,
        })
    }

    fn unpack_into(&self, next: &Path, packed: &[u8]) -> Result<PathBuf, UpdateError> {
        if self.package.ends_with(".zip") {
            zip::ZipArchive::new(Cursor::new(packed))
                .and_then(|mut archive| archive.extract(next))
                .map_err(|_| UpdateError::Contents)?;
        } else {
            tar::Archive::new(flate2::read::GzDecoder::new(packed))
                .unpack(next)
                .map_err(at(next))?;
        }
        // A package is one folder.
        let mut found = entries(next)?;
        let root = match (found.pop(), found.is_empty()) {
            (Some(root), true) => root,
            _ => return Err(UpdateError::Contents),
        };
        let named = label_below(&root).and_then(|label| fs::read_to_string(label).ok());
        let same = named.is_some_and(|named| named.trim() == self.package);
        if same && root.join(&self.program).is_file() {
            Ok(root)
        } else {
            Err(UpdateError::Contents)
        }
    }
}

impl Waiting {
    /// The program to start after `install`.
    pub fn program(&self) -> PathBuf {
        self.place.program()
    }

    /// Puts the new version in place of the old one. If that fails half-way, the old one comes
    /// back. Programs that this GrandMath starts later are of the new version, so do this last.
    pub fn install(self) -> Result<(), UpdateError> {
        swap(&self.place.folder, &entries(&self.root)?)?;
        // Fails on Windows while the old program runs. The next start tries again.
        let _ = self.place.tidy();
        Ok(())
    }
}

/// Moves what is in `folder` aside and the `new` files in.
fn swap(folder: &Path, new: &[PathBuf]) -> Result<(), UpdateError> {
    let mut old = entries(folder)?;
    old.retain(|entry| !entry.ends_with(NEXT));
    let before = folder.join(BEFORE);
    fs::create_dir(&before).map_err(at(&before))?;
    let mut moved = Vec::new();
    let result =
        move_all(&old, &before, &mut moved).and_then(|()| move_all(new, folder, &mut moved));
    if result.is_err() {
        for (from, to) in moved.into_iter().rev() {
            // Nothing better can be done if this fails too. The files are in the folder.
            let _ = fs::rename(to, from);
        }
        let _ = fs::remove_dir(&before);
    }
    result
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, UpdateError> {
    fs::read_dir(folder)
        .and_then(|list| list.map(|entry| entry.map(|entry| entry.path())).collect())
        .map_err(at(folder))
}

fn move_all(
    from: &[PathBuf],
    into: &Path,
    moved: &mut Vec<(PathBuf, PathBuf)>,
) -> Result<(), UpdateError> {
    for entry in from {
        let Some(name) = entry.file_name() else {
            continue;
        };
        let to = into.join(name);
        fs::rename(entry, &to).map_err(at(entry))?;
        moved.push((entry.clone(), to));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "GrandMath-test.tar.gz";

    fn packed(files: &[(&str, &str)]) -> Vec<u8> {
        let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (path, text) in files {
            let mut head = tar::Header::new_gnu();
            head.set_size(text.len() as u64);
            head.set_mode(0o755);
            tar.append_data(&mut head, path, text.as_bytes()).unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn installed() -> (tempfile::TempDir, Place) {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("grandmath");
        fs::create_dir_all(folder.join("bin")).unwrap();
        fs::write(folder.join("bin/grandmath"), "old").unwrap();
        fs::write(folder.join("gone-in-the-new-one"), "old").unwrap();
        fs::write(folder.join(LABEL), format!("{NAME}\n")).unwrap();
        let place = Place::of(&folder.join("bin/grandmath")).unwrap();
        (home, place)
    }

    #[test]
    fn a_new_version_takes_the_place_of_the_old_one() {
        let (home, place) = installed();
        assert_eq!(place.package(), NAME);
        let new = packed(&[
            ("GrandMath-2/bin/grandmath", "new"),
            ("GrandMath-2/grandmath-package", NAME),
        ]);
        place.unpack(&new).unwrap();
        assert_eq!(fs::read_to_string(place.program()).unwrap(), "old");
        let waiting = place.unpack(&new).unwrap();
        let program = waiting.program();
        waiting.install().unwrap();
        assert_eq!(fs::read_to_string(&program).unwrap(), "new");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(&program).unwrap().permissions().mode();
            assert_eq!(mode & 0o111, 0o111);
        }
        // Nothing of the old version and no folder for unpacking is left.
        let names = |folder: &Path| -> Vec<String> {
            let mut names: Vec<String> = entries(folder)
                .unwrap()
                .iter()
                .map(|entry| entry.file_name().unwrap().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        };
        assert_eq!(names(home.path()), ["grandmath"]);
        assert_eq!(names(&home.path().join("grandmath")), ["bin", LABEL]);
    }

    #[test]
    fn the_old_version_stays_when_the_new_one_is_wrong() {
        let (_home, place) = installed();
        for files in [
            vec![("GrandMath-2/bin/grandmath", "new")],
            vec![("GrandMath-2/grandmath-package", NAME)],
            vec![("a/bin/grandmath", "new"), ("b/grandmath-package", NAME)],
            vec![
                ("x/bin/grandmath", "new"),
                ("x/grandmath-package", "GrandMath-other.zip"),
            ],
        ] {
            let refused = place.unpack(&packed(&files));
            assert!(matches!(refused, Err(UpdateError::Contents)), "{files:?}");
        }
        assert!(place.unpack(b"not an archive").is_err());
        assert!(!place.folder.join(NEXT).exists());
        assert_eq!(fs::read_to_string(place.program()).unwrap(), "old");
    }

    #[test]
    fn a_failure_half_way_brings_the_old_version_back() {
        let (home, place) = installed();
        let new = home.path().join("new/bin");
        fs::create_dir_all(&new).unwrap();
        let kept = entries(&place.folder).unwrap();
        assert!(swap(&place.folder, &[new.clone(), home.path().join("missing")]).is_err());
        assert_eq!(entries(&place.folder).unwrap().len(), kept.len());
        assert!(new.is_dir());
        assert_eq!(fs::read_to_string(place.program()).unwrap(), "old");
    }

    #[test]
    fn a_copy_without_a_label_is_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        let program = folder.path().join("grandmath");
        fs::write(&program, "built by hand").unwrap();
        assert!(matches!(Place::of(&program), Err(UpdateError::NotAPackage)));
    }
}

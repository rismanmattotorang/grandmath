//! Scene files that the learner names. Everything is checked as a scene on the way in and
//! on the way out, so the page cannot read or write anything else (`GM-SEC-1`).

use std::fs;
use std::io::Read as _;
use std::path::Path;

use gm_scene::Scene;
use serde::{Serialize, Serializer};

/// The same limit as in the desktop app.
const LONGEST: u64 = 16 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum FileError {
    #[error("The file cannot be read: {0}")]
    Read(std::io::Error),
    #[error("The file cannot be written: {0}")]
    Write(std::io::Error),
    #[error("The file is too long for a scene.")]
    TooLong,
    #[error("This is not a scene: {0}")]
    NotAScene(String),
}

impl Serialize for FileError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

fn check(text: &str) -> Result<(), FileError> {
    Scene::from_json(text.as_bytes())
        .map(drop)
        .map_err(|error| FileError::NotAScene(error.to_string()))
}

pub fn read(path: &Path) -> Result<String, FileError> {
    let file = fs::File::open(path).map_err(FileError::Read)?;
    let mut text = String::new();
    file.take(LONGEST + 1)
        .read_to_string(&mut text)
        .map_err(FileError::Read)?;
    if text.len() as u64 > LONGEST {
        return Err(FileError::TooLong);
    }
    check(&text)?;
    Ok(text)
}

pub fn write(path: &Path, text: &str) -> Result<(), FileError> {
    check(text)?;
    fs::write(path, text).map_err(FileError::Write)
}

#[cfg(test)]
mod tests {
    use super::*;

    const EUCLID: &str = include_str!("../../../../spec/examples/euclid-gcd.scene.json");

    #[test]
    fn a_scene_is_written_and_read_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("euclid.scene.json");
        write(&file, EUCLID).unwrap();
        assert_eq!(read(&file).unwrap(), EUCLID);
    }

    #[test]
    fn nothing_but_a_scene_goes_in_or_out() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("keys.json");
        assert!(matches!(
            write(&file, "{\"key\": 1}"),
            Err(FileError::NotAScene(_))
        ));
        assert!(!file.exists());
        fs::write(&file, "secret").unwrap();
        let refused = read(&file).unwrap_err().to_string();
        assert!(!refused.contains("secret"), "{refused}");
        assert!(matches!(
            read(&folder.path().join("none")),
            Err(FileError::Read(_))
        ));
    }
}

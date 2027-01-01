//! The list of repositories, `repos.toml`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::address::identifier;
use crate::{Address, RepoError};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Registry {
    #[serde(default, rename = "repo")]
    pub repositories: Vec<Repository>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Repository {
    /// The name of its folder in the store.
    pub id: String,
    /// What the learner sees.
    pub title: String,
    pub url: String,
    /// The commit to use. Without one, the newest of the branch that is followed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rev: Option<String>,
    #[serde(default)]
    pub track: Track,
    /// The folder of the Lean library inside the repository.
    #[serde(default = "here")]
    pub lean_root: String,
    /// Ready-made maps of the library (`GM-IDX-3`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub index: Vec<String>,
    #[serde(default)]
    pub trust: Trust,
    /// A folder of the learner that is used instead of a copy. It is only read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
}

fn here() -> String {
    ".".into()
}

/// The branch that new commits are looked for on, or none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum Track {
    Branch(String),
    Pinned,
}

impl Default for Track {
    fn default() -> Self {
        // `HEAD` is the branch that the host shows first.
        Self::Branch("HEAD".into())
    }
}

impl From<String> for Track {
    fn from(text: String) -> Self {
        if text == "pinned" {
            Self::Pinned
        } else {
            Self::Branch(text)
        }
    }
}

impl From<Track> for String {
    fn from(track: Track) -> Self {
        match track {
            Track::Branch(name) => name,
            Track::Pinned => "pinned".into(),
        }
    }
}

/// Whether the repository's code may run, which a build does (`GM-EXT-5`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Trust {
    #[default]
    Ask,
    AllowBuild,
}

const FIRST: &str = include_str!("first.toml");

impl Registry {
    /// The repositories that GrandMath knows from the start.
    pub fn first() -> Result<Self, RepoError> {
        Self::read(FIRST, Path::new("first.toml"))
    }

    /// Reads the list, or the first one if there is none yet.
    pub fn open(file: &Path) -> Result<Self, RepoError> {
        match std::fs::read_to_string(file) {
            Ok(text) => Self::read(&text, file),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::first(),
            Err(source) => Err(RepoError::Read {
                path: file.to_path_buf(),
                source,
            }),
        }
    }

    fn read(text: &str, file: &Path) -> Result<Self, RepoError> {
        let refuse = |problem: String| RepoError::Registry {
            path: file.to_path_buf(),
            problem,
        };
        let registry: Self = toml::from_str(text).map_err(|error| refuse(error.to_string()))?;
        for (at, repository) in registry.repositories.iter().enumerate() {
            repository.problem().map_or(Ok(()), |problem| {
                Err(refuse(format!("{}: {problem}", repository.id)))
            })?;
            if registry.repositories[..at]
                .iter()
                .any(|other| other.id == repository.id)
            {
                return Err(refuse(format!("{} is there twice", repository.id)));
            }
        }
        Ok(registry)
    }

    pub fn save(&self, file: &Path) -> Result<(), RepoError> {
        let text = toml::to_string_pretty(self).map_err(|error| RepoError::Registry {
            path: file.to_path_buf(),
            problem: error.to_string(),
        })?;
        crate::store::replace(file, text.as_bytes())
    }

    pub fn get(&self, id: &str) -> Option<&Repository> {
        self.repositories
            .iter()
            .find(|repository| repository.id == id)
    }

    /// Adds a repository by its address alone (`GM-REPO-6`).
    pub fn add(&mut self, url: &str) -> Result<&Repository, RepoError> {
        let address = Address::parse(url)?;
        if let Some(known) = self
            .repositories
            .iter()
            .find(|known| known.url == address.as_str() && known.folder.is_none())
        {
            return Err(RepoError::Exists(known.id.clone()));
        }
        let repository = Repository {
            id: self.free(&address.name()),
            title: address
                .as_str()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .trim_end_matches(".git")
                .to_owned(),
            url: address.as_str().to_owned(),
            rev: None,
            track: Track::default(),
            lean_root: here(),
            index: Vec::new(),
            trust: Trust::Ask,
            folder: None,
        };
        Ok(self.push(repository))
    }

    /// Uses a folder of the learner. It is never written to (`GM-REPO-4`).
    pub fn attach(&mut self, folder: &Path) -> Result<&Repository, RepoError> {
        let folder = folder
            .canonicalize()
            .ok()
            .filter(|folder| folder.is_dir())
            .ok_or_else(|| RepoError::NoFolder(folder.to_path_buf()))?;
        let known = |known: &&Repository| known.folder.as_deref() == Some(&folder);
        if let Some(known) = self.repositories.iter().find(known) {
            return Err(RepoError::Exists(known.id.clone()));
        }
        let title = folder
            .file_name()
            .map_or_else(here, |name| name.to_string_lossy().into_owned());
        let repository = Repository {
            id: self.free(&identifier(&title)),
            title,
            url: String::new(),
            rev: None,
            track: Track::Pinned,
            lean_root: here(),
            index: Vec::new(),
            trust: Trust::Ask,
            folder: Some(folder),
        };
        Ok(self.push(repository))
    }

    fn push(&mut self, repository: Repository) -> &Repository {
        let at = self.repositories.len();
        self.repositories.push(repository);
        &self.repositories[at]
    }

    fn free(&self, wish: &str) -> String {
        let mut name = wish.to_owned();
        let mut number = 2;
        while self.get(&name).is_some() {
            name = format!("{wish}-{number}");
            number += 1;
        }
        name
    }
}

impl Repository {
    /// A list may have been edited by hand, and parts of it become paths and arguments.
    fn problem(&self) -> Option<String> {
        if self.id != identifier(&self.id) {
            return Some("an id has only small letters, digits and -".into());
        }
        if self.folder.is_none()
            && let Err(error) = Address::parse(&self.url)
        {
            return Some(error.to_string());
        }
        if let Some(rev) = &self.rev
            && !is_commit(rev)
        {
            return Some("rev must be a full commit".into());
        }
        if let Track::Branch(name) = &self.track
            && (name.starts_with('-') || name.contains(|c: char| c.is_whitespace() || c == ':'))
        {
            return Some("track must be a branch or \"pinned\"".into());
        }
        let root = Path::new(&self.lean_root);
        let inside = root.components().all(|part| {
            matches!(
                part,
                std::path::Component::Normal(_) | std::path::Component::CurDir
            )
        });
        (!inside).then(|| "lean_root must be a folder inside the repository".into())
    }
}

pub(crate) fn is_commit(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<Registry, RepoError> {
        Registry::read(text, Path::new("repos.toml"))
    }

    #[test]
    fn the_first_list_is_good_and_survives_a_round_trip() {
        let first = Registry::first().unwrap();
        assert!(first.get("riemann-hypothesis").is_some());
        let text = toml::to_string_pretty(&first).unwrap();
        assert_eq!(read(&text).unwrap(), first);
    }

    #[test]
    fn adding_finds_a_free_name_and_refuses_doubles() {
        let mut list = Registry::first().unwrap();
        assert_eq!(
            list.add("https://github.com/other/gln").unwrap().id,
            "gln-2"
        );
        assert!(matches!(
            list.add("https://github.com/other/gln/"),
            Err(RepoError::Exists(id)) if id == "gln-2"
        ));
    }

    #[test]
    fn a_list_edited_by_hand_cannot_leave_its_folder() {
        let entry = |field: &str| {
            format!("[[repo]]\nid = \"a\"\ntitle = \"a\"\nurl = \"https://host/a\"\n{field}\n")
        };
        assert!(read(&entry("")).is_ok());
        for bad in [
            "rev = \"main\"",
            "track = \"--upload-pack=x\"",
            "lean_root = \"../..\"",
            "lean_root = \"/etc\"",
            "colour = \"red\"",
        ] {
            assert!(read(&entry(bad)).is_err(), "{bad}");
        }
        assert!(read(&entry("").replace("\"a\"\ntitle", "\"../a\"\ntitle")).is_err());
        assert!(read(&entry("").repeat(2)).is_err());
    }
}

//! The copies on this computer. For each repository the store has a folder:
//!
//! ```text
//! <id>/history.git     what was fetched, without working files
//! <id>/<commit>/       the files of one revision
//! <id>/current         the commit in use; replaced in one step
//! <id>/checked         its time says when new commits were last looked for
//! ```

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime};

use crate::git::Git;
use crate::registry::is_commit;
use crate::{RepoError, Repository, Track};

pub struct Store {
    folder: PathBuf,
    protocols: Vec<&'static str>,
}

/// What lies on the learner's branch beyond the revision in use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Updates {
    pub rev: String,
    /// Lean files that differ. Known once the new commit's list of files was fetched.
    pub changed_lean_files: usize,
}

/// A Lean file in two revisions. One that was added or removed is empty in the other.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangedFile {
    pub before: String,
    pub after: String,
}

/// What a repository's files say about it (`GM-REPO-6`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The folder with the lakefile, from the top of the repository.
    pub lean_root: Option<String>,
    pub toolchain: Option<String>,
    /// Maps of the library that GrandMath can read.
    pub index: Vec<String>,
}

/// Only text that GrandMath reads. Proof repositories can hold gigabytes of other data.
const WANTED: [&str; 11] = [
    "*.lean",
    "lakefile.toml",
    "lake-manifest.json",
    "lean-toolchain",
    "*.md",
    "*.json",
    "*.yaml",
    "*.yml",
    "*.toml",
    "LICENSE*",
    "NOTICE*",
];
/// New commits are looked for at most this often, unless asked (`GM-REPO-2`).
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            protocols: vec!["https", "ssh"],
        }
    }

    fn of(&self, repository: &Repository) -> PathBuf {
        self.folder.join(&repository.id)
    }

    /// The commit in use, if there is a copy.
    pub fn current(&self, repository: &Repository) -> Option<String> {
        let rev = std::fs::read_to_string(self.of(repository).join("current")).ok()?;
        let rev = rev.trim();
        is_commit(rev).then(|| rev.to_owned())
    }

    /// The folder to read the repository from, if it is on this computer.
    pub fn files(&self, repository: &Repository) -> Option<PathBuf> {
        if let Some(folder) = &repository.folder {
            return folder.is_dir().then(|| folder.clone());
        }
        let files = self.of(repository).join(self.current(repository)?);
        files.is_dir().then_some(files)
    }

    /// The folder of the Lean library.
    pub fn library(&self, repository: &Repository) -> Option<PathBuf> {
        let files = self.files(repository)?;
        let library = match repository.lean_root.as_str() {
            "." => files,
            root => files.join(root),
        };
        library.is_dir().then_some(library)
    }

    /// Whether a day has passed since new commits were last looked for.
    pub fn is_due(&self, repository: &Repository) -> bool {
        let checked = self.of(repository).join("checked");
        let age = std::fs::metadata(checked)
            .and_then(|about| about.modified())
            .ok()
            .and_then(|time| SystemTime::now().duration_since(time).ok());
        age.is_none_or(|age| age >= DAY)
    }

    /// Asks the host for a newer commit. Nothing if the revision in use is the newest, if
    /// the repository is pinned, or if it is the learner's own folder.
    pub fn newer(
        &self,
        repository: &Repository,
        stop: &AtomicBool,
        progress: &(dyn Fn(&str) + Sync),
    ) -> Result<Option<Updates>, RepoError> {
        let (Track::Branch(branch), None) = (&repository.track, &repository.folder) else {
            return Ok(None);
        };
        let git_folder = self.prepare(repository, stop, progress)?;
        let git = self.git(&git_folder, stop, progress);
        let newest = newest(&git, repository, branch)?;
        replace(&self.of(repository).join("checked"), b"")?;
        let Some(current) = self.current(repository) else {
            return Ok(Some(Updates {
                rev: newest,
                changed_lean_files: 0,
            }));
        };
        if newest == current {
            return Ok(None);
        }
        fetch(&git, repository, &newest)?;
        // Needs only the lists of files, not their content.
        let changed = git.run(
            "compare the two revisions",
            &[
                "diff",
                "--name-only",
                "--no-renames",
                "-z",
                &current,
                &newest,
                "--",
                "*.lean",
            ],
        )?;
        Ok(Some(Updates {
            rev: newest,
            changed_lean_files: changed.split('\0').filter(|path| !path.is_empty()).count(),
        }))
    }

    /// The Lean files that differ between two revisions that were both in use here. Their
    /// text comes from the history, because the older working files are gone.
    pub fn changed_files(
        &self,
        repository: &Repository,
        (before, after): (&str, &str),
        stop: &AtomicBool,
        progress: &(dyn Fn(&str) + Sync),
    ) -> Result<Vec<ChangedFile>, RepoError> {
        let folder = self.prepare(repository, stop, progress)?;
        let shown = self.git(&folder, stop, progress).run(
            "compare the two revisions",
            &[
                "diff",
                // Nothing from the repository may choose how files are shown.
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--text",
                "--no-renames",
                // More lines than any file has, so each file is shown in full.
                "--unified=100000000",
                before,
                after,
                "--",
                "*.lean",
            ],
        )?;
        Ok(both_sides(&shown))
    }

    /// Gets a revision and puts it into use: fetch, verify, swap, prune (`GM-REPO-1`).
    /// Without a `rev`, the one of the registry or else the newest of the branch.
    pub fn update(
        &self,
        repository: &Repository,
        rev: Option<&str>,
        stop: &AtomicBool,
        progress: &(dyn Fn(&str) + Sync),
    ) -> Result<String, RepoError> {
        if repository.folder.is_some() {
            return Err(RepoError::Attached(repository.title.clone()));
        }
        let git_folder = self.prepare(repository, stop, progress)?;
        let git = self.git(&git_folder, stop, progress);
        let rev = match (rev.or(repository.rev.as_deref()), &repository.track) {
            (Some(rev), _) if is_commit(rev) => rev.to_owned(),
            (_, Track::Branch(branch)) => newest(&git, repository, branch)?,
            (_, Track::Pinned) => newest(&git, repository, "HEAD")?,
        };
        let home = self.of(repository);
        let files = home.join(&rev);
        if self.current(repository).as_deref() != Some(&rev) || !files.is_dir() {
            fetch(&git, repository, &rev)?;
            // A folder that no pointer names is left from an update that did not finish.
            remove_revision(&git, &files)?;
            let made = check_out(&git, &files, &rev).and_then(|()| verify(&files));
            if let Err(error) = made {
                remove_revision(&git, &files)?;
                return Err(error);
            }
            replace(&home.join("current"), rev.as_bytes())?;
        }
        // The update has succeeded. What cannot be removed now is removed next time.
        let _ = self.prune(repository, &git);
        Ok(rev)
    }

    /// Removes the revisions that are not in use.
    fn prune(&self, repository: &Repository, git: &Git) -> Result<(), RepoError> {
        let home = self.of(repository);
        let current = self.current(repository);
        let entries = std::fs::read_dir(&home).map_err(|source| RepoError::Read {
            path: home.clone(),
            source,
        })?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_commit(&name) && Some(&name) != current.as_ref() {
                remove_revision(git, &entry.path())?;
            }
        }
        Ok(())
    }

    /// Removes the copy of a repository. A folder of the learner is left alone.
    pub fn remove(&self, repository: &Repository) -> Result<(), RepoError> {
        let home = self.of(repository);
        if repository.folder.is_some() || !home.exists() {
            return Ok(());
        }
        std::fs::remove_dir_all(&home).map_err(|source| RepoError::Write { path: home, source })
    }

    fn git<'a>(
        &'a self,
        folder: &'a Path,
        stop: &'a AtomicBool,
        progress: &'a (dyn Fn(&str) + Sync),
    ) -> Git<'a> {
        Git {
            folder,
            protocols: &self.protocols,
            stop,
            progress,
        }
    }

    /// Makes the folder for the history, if there is none.
    fn prepare(
        &self,
        repository: &Repository,
        stop: &AtomicBool,
        progress: &(dyn Fn(&str) + Sync),
    ) -> Result<PathBuf, RepoError> {
        // `update` tells git where to work, whatever folder the program runs in.
        let home = std::path::absolute(self.of(repository)).map_err(|source| RepoError::Read {
            path: self.folder.clone(),
            source,
        })?;
        let folder = home.join("history.git");
        if !folder.join("HEAD").exists() {
            std::fs::create_dir_all(&folder).map_err(|source| RepoError::Write {
                path: folder.clone(),
                source,
            })?;
            let git = self.git(&folder, stop, progress);
            git.run(
                "make a folder for the history",
                &["init", "--quiet", "--bare"],
            )?;
        }
        let git = self.git(&folder, stop, progress);
        for (name, value) in [
            ("remote.origin.url", repository.url.as_str()),
            // Files that are needed later are fetched one by one from here.
            ("remote.origin.promisor", "true"),
            ("remote.origin.partialclonefilter", "blob:none"),
        ] {
            git.run("set up the history", &["config", "--local", name, value])?;
        }
        Ok(folder)
    }
}

/// Takes a comparison apart that shows every file in full.
fn both_sides(shown: &str) -> Vec<ChangedFile> {
    let mut files: Vec<ChangedFile> = Vec::new();
    // Before the first `@@` of a file come lines about it, which can look like content.
    let mut inside = false;
    for line in shown.split_inclusive('\n') {
        if line.starts_with("diff --git ") {
            files.push(ChangedFile::default());
            inside = false;
        } else if line.starts_with("@@ ") {
            inside = true;
        } else if inside && let Some(file) = files.last_mut() {
            let (sign, text) = line.split_at_checked(1).unwrap_or((line, ""));
            if matches!(sign, " " | "-") {
                file.before.push_str(text);
            }
            if matches!(sign, " " | "+") {
                file.after.push_str(text);
            }
        }
    }
    files
}

fn newest(git: &Git, repository: &Repository, branch: &str) -> Result<String, RepoError> {
    let wanted = if branch == "HEAD" {
        "HEAD".to_owned()
    } else {
        format!("refs/heads/{branch}")
    };
    let listed = git.run(
        "ask for the newest commit",
        &["ls-remote", "--quiet", "--", &repository.url, &wanted],
    )?;
    listed
        .split_whitespace()
        .next()
        .filter(|rev| is_commit(rev))
        .map(str::to_owned)
        .ok_or_else(|| RepoError::Git {
            step: "ask for the newest commit",
            message: format!("there is no branch {branch}"),
        })
}

/// Gets one commit and its lists of files, without the files (`GM-REPO-3`).
fn fetch(git: &Git, repository: &Repository, rev: &str) -> Result<(), RepoError> {
    git.run(
        "fetch the repository",
        &[
            "fetch",
            "--progress",
            "--no-tags",
            "--depth=1",
            "--filter=blob:none",
            "--",
            &repository.url,
            rev,
        ],
    )
    .map(drop)
}

fn check_out(git: &Git, files: &Path, rev: &str) -> Result<(), RepoError> {
    const STEP: &str = "write the files";
    let path = files.to_string_lossy();
    git.run(
        STEP,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            "--no-checkout",
            "--",
            &path,
            rev,
        ],
    )?;
    // The worktree has its own index and its own sparse patterns.
    let own = worktree_folder(files)?;
    let inner = Git {
        folder: &own,
        ..*git
    };
    let tree = format!("--work-tree={path}");
    let mut arguments = vec![tree.as_str(), "sparse-checkout", "set", "--no-cone", "--"];
    arguments.extend(WANTED);
    inner.run(STEP, &arguments)?;
    inner
        .run(
            STEP,
            &[
                &tree,
                "checkout",
                "--progress",
                "--quiet",
                "--force",
                "--detach",
                rev,
            ],
        )
        .map(drop)
}

/// A worktree has a file `.git` that names its part of the history folder.
fn worktree_folder(files: &Path) -> Result<PathBuf, RepoError> {
    let path = files.join(".git");
    let text = std::fs::read_to_string(&path).map_err(|source| RepoError::Read {
        path: path.clone(),
        source,
    })?;
    text.trim()
        .strip_prefix("gitdir: ")
        .map(PathBuf::from)
        .ok_or_else(|| RepoError::Verify("git made no working folder".into()))
}

/// Git has checked every object against its hash. What is left is whether this is a Lean
/// repository at all.
fn verify(files: &Path) -> Result<(), RepoError> {
    if inspect(files).lean_root.is_none() {
        return Err(RepoError::Verify(
            "it has no lakefile, so no Lean library".into(),
        ));
    }
    Ok(())
}

fn remove_revision(git: &Git, files: &Path) -> Result<(), RepoError> {
    if files.exists() {
        std::fs::remove_dir_all(files).map_err(|source| RepoError::Write {
            path: files.to_path_buf(),
            source,
        })?;
    }
    git.run("clean up", &["worktree", "prune", "--expire=now"])
        .map(drop)
}

/// Looks at a repository's files for its library, its version of Lean and its maps.
pub fn inspect(files: &Path) -> Found {
    let has_lakefile = |folder: &Path| {
        folder.join("lakefile.toml").exists() || folder.join("lakefile.lean").exists()
    };
    let mut folders = vec![PathBuf::new()];
    // The library is at the top or a level or two below.
    let mut next = 0;
    while let Some(folder) = folders.get(next).cloned() {
        next += 1;
        if folder.components().count() >= 2 {
            continue;
        }
        let mut below: Vec<PathBuf> = std::fs::read_dir(files.join(&folder))
            .into_iter()
            .flatten()
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .map(|entry| entry.file_name())
            .filter(|name| !name.to_string_lossy().starts_with('.'))
            .map(|name| folder.join(name))
            .collect();
        below.sort();
        folders.append(&mut below);
    }
    let Some(root) = folders
        .into_iter()
        .find(|folder| has_lakefile(&files.join(folder)))
    else {
        return Found::default();
    };
    let toolchain = [files.join(&root), files.to_path_buf()]
        .iter()
        .find_map(|folder| std::fs::read_to_string(folder.join("lean-toolchain")).ok())
        .map(|text| text.trim().to_owned());
    let name = |path: PathBuf| path.to_string_lossy().replace('\\', "/");
    let index = ["comparator.json", "formalization.yaml"]
        .iter()
        .map(|file| root.join(file))
        .filter(|file| files.join(file).is_file())
        .map(name)
        .collect();
    Found {
        lean_root: Some(if root.as_os_str().is_empty() {
            ".".into()
        } else {
            name(root)
        }),
        toolchain,
        index,
    }
}

/// Writes a file so that a reader sees the old content or the new, never a part.
pub(crate) fn replace(path: &Path, content: &[u8]) -> Result<(), RepoError> {
    let write = || -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let new = path.with_extension(format!("new-{}", std::process::id()));
        let mut file = std::fs::File::create(&new)?;
        file.write_all(content)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(&new, path)
    };
    write().map_err(|source| RepoError::Write {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Trust;
    use std::process::Command;
    use std::sync::atomic::Ordering;

    /// A folder with an origin and a store. Removed at the end.
    struct Place(PathBuf);

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Place {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("gm-repos-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            let place = Self(path);
            std::fs::create_dir_all(place.origin()).unwrap();
            place.origin_git(&["init", "--quiet", "--initial-branch=main"]);
            place.origin_git(&["config", "uploadpack.allowFilter", "true"]);
            place.origin_git(&["config", "uploadpack.allowAnySHA1InWant", "true"]);
            place
        }

        fn origin(&self) -> PathBuf {
            self.0.join("origin")
        }

        fn origin_git(&self, arguments: &[&str]) -> String {
            let output = Command::new("git")
                .arg("-C")
                .arg(self.origin())
                .args(["-c", "user.name=Test", "-c", "user.email=test@example.org"])
                .args(["-c", "commit.gpgsign=false"])
                .args(arguments)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        }

        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (path, text) in files {
                let path = self.origin().join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
            self.origin_git(&["add", "--all"]);
            self.origin_git(&["commit", "--quiet", "--message", "change"]);
            self.origin_git(&["rev-parse", "HEAD"])
        }

        fn store(&self) -> Store {
            Store {
                folder: self.0.join("store"),
                protocols: vec!["file"],
            }
        }

        fn repository(&self) -> Repository {
            Repository {
                id: "test".into(),
                title: "Test".into(),
                url: format!("file://{}", self.origin().display()),
                rev: None,
                track: Track::Branch("main".into()),
                lean_root: "lean".into(),
                index: Vec::new(),
                trust: Trust::Ask,
                folder: None,
            }
        }
    }

    const QUIET: &(dyn Fn(&str) + Sync) = &|_| {};
    static GO: AtomicBool = AtomicBool::new(false);

    fn first(place: &Place) -> String {
        place.commit(&[
            ("lean/lakefile.toml", "name = \"x\"\n"),
            ("lean/lean-toolchain", "leanprover/lean4:v4.34.1\n"),
            ("lean/A.lean", "theorem a : 1 = 1 := rfl\n-- kept\n"),
            ("lean/comparator.json", "{}"),
            ("data/big.bin", "large"),
        ])
    }

    #[test]
    fn gets_a_repository_and_updates_it() {
        let place = Place::new("updates");
        let (store, repository) = (place.store(), place.repository());
        let old = first(&place);
        assert!(store.is_due(&repository) && store.files(&repository).is_none());
        assert_eq!(store.update(&repository, None, &GO, QUIET).unwrap(), old);
        let library = store.library(&repository).unwrap();
        assert!(library.join("A.lean").is_file());
        assert!(!store.files(&repository).unwrap().join("data").exists());
        assert_eq!(
            inspect(&store.files(&repository).unwrap()),
            Found {
                lean_root: Some("lean".into()),
                toolchain: Some("leanprover/lean4:v4.34.1".into()),
                index: vec!["lean/comparator.json".into()],
            }
        );
        assert_eq!(store.newer(&repository, &GO, QUIET).unwrap(), None);
        assert!(!store.is_due(&repository));

        let new = place.commit(&[
            ("lean/A.lean", "@@ -- new\n-- kept\n"),
            ("lean/B.lean", ""),
            ("README.md", ""),
        ]);
        let updates = store.newer(&repository, &GO, QUIET).unwrap().unwrap();
        assert_eq!(
            (updates.rev.as_str(), updates.changed_lean_files),
            (new.as_str(), 2)
        );
        store.update(&repository, Some(&new), &GO, QUIET).unwrap();
        assert_eq!(store.current(&repository).as_ref(), Some(&new));
        assert!(!library.exists(), "the old revision is removed");
        let changed = store
            .changed_files(&repository, (&old, &new), &GO, QUIET)
            .unwrap();
        let sides = |file: &ChangedFile| (file.before.clone(), file.after.clone());
        let changed: Vec<_> = changed.iter().map(sides).collect();
        let one = "theorem a : 1 = 1 := rfl\n-- kept\n";
        assert_eq!(changed[0], (one.into(), "@@ -- new\n-- kept\n".into()));
        assert_eq!(changed.len(), 2, "an empty file is a file too");
        store.remove(&repository).unwrap();
        assert!(store.files(&repository).is_none());
    }

    #[test]
    fn a_bad_or_stopped_update_leaves_the_old_revision_in_use() {
        let place = Place::new("bad");
        let (store, repository) = (place.store(), place.repository());
        let old = first(&place);
        store.update(&repository, None, &GO, QUIET).unwrap();
        place.origin_git(&["rm", "--quiet", "-r", "lean"]);
        let bad = place.commit(&[("README.md", "no Lean any more")]);
        assert!(matches!(
            store.update(&repository, Some(&bad), &GO, QUIET),
            Err(RepoError::Verify(_))
        ));
        let missing = "0".repeat(40);
        assert!(matches!(
            store.update(&repository, Some(&missing), &GO, QUIET),
            Err(RepoError::Git { .. })
        ));
        let stop = AtomicBool::new(false);
        stop.store(true, Ordering::Relaxed);
        assert!(matches!(
            store.update(&repository, Some(&bad), &stop, QUIET),
            Err(RepoError::Stopped)
        ));
        assert_eq!(store.current(&repository), Some(old));
        assert!(store.library(&repository).unwrap().join("A.lean").is_file());
    }

    #[test]
    fn nothing_in_a_repository_runs() {
        let place = Place::new("safe");
        let marker = place.0.join("ran");
        first(&place);
        place.commit(&[
            (".gitattributes", "*.lean filter=bad\n"),
            (
                ".gitmodules",
                "[submodule \"x\"]\n\tpath = x\n\turl = ext::touch ran\n",
            ),
        ]);
        let (store, repository) = (place.store(), place.repository());
        store.update(&repository, None, &GO, QUIET).unwrap();
        // Hooks in the history folder would be the learner's own git's, and stay off too.
        let hooks = place.0.join("store/test/history.git/hooks");
        std::fs::create_dir_all(&hooks).unwrap();
        let hook = hooks.join("post-checkout");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let new = place.commit(&[("lean/C.lean", "")]);
        store.update(&repository, Some(&new), &GO, QUIET).unwrap();
        assert!(!marker.exists());
    }

    #[test]
    fn a_learners_own_folder_is_only_read() {
        let place = Place::new("own");
        first(&place);
        let mut registry = crate::Registry::first().unwrap();
        let repository = registry.attach(&place.origin()).unwrap().clone();
        let store = place.store();
        assert_eq!(store.files(&repository), place.origin().canonicalize().ok());
        assert!(matches!(
            store.update(&repository, None, &GO, QUIET),
            Err(RepoError::Attached(_))
        ));
        assert_eq!(store.newer(&repository, &GO, QUIET).unwrap(), None);
        store.remove(&repository).unwrap();
        assert!(place.origin().join("lean/A.lean").is_file());
    }
}

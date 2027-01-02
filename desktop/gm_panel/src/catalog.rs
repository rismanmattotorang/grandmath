//! What the learner has on this computer: the repositories, what is being done with them,
//! and their indexes. One for the whole app; panels and tabs watch it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use futures::StreamExt as _;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gm_author::Provenance;
use gm_index::{Declaration, Library};
use gm_layout::Clusters;
use gm_repos::{Registry, RepoError, Repository, Store, Updates, inspect};
use gpui::{App, AppContext as _, Context, Entity, Global, SharedString, Task};

use crate::changes::Changes;

/// A library that is open: its index and everything that panels ask about it.
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub library: Arc<Library>,
    /// The folders of its modules.
    pub clusters: Clusters,
    /// The theorems that the repository itself puts forward.
    pub goals: Vec<Declaration>,
    pub from: Provenance,
}

pub struct Catalog {
    store: Arc<Store>,
    folder: PathBuf,
    registry: Registry,
    entries: HashMap<String, Entry>,
    /// The list of repositories could not be read. Nothing is saved over it.
    problem: Option<SharedString>,
}

/// What the app knows about one repository beyond the list.
#[derive(Default)]
struct Entry {
    work: Option<Work>,
    problem: Option<SharedString>,
    updates: Option<Updates>,
    /// Whether it is known what the last update changed.
    compared: bool,
    /// Large, so it lives only as long as a panel or a tab uses it.
    shelf: Weak<Shelf>,
}

struct Work {
    says: SharedString,
    stop: Arc<AtomicBool>,
}

/// How a repository is shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Absent,
    Working(SharedString),
    Ready { newer: Option<Updates> },
}

struct TheCatalog(Entity<Catalog>);

impl Global for TheCatalog {}

type Opened = Result<Arc<Shelf>, SharedString>;

impl Catalog {
    pub fn global(cx: &mut App) -> Entity<Self> {
        if let Some(catalog) = cx.try_global::<TheCatalog>() {
            return catalog.0.clone();
        }
        let catalog = cx.new(|cx| {
            let catalog = Self::new(
                paths::data_dir().join("repositories"),
                &paths::config_dir().join("repos.toml"),
            );
            catalog.look_for_updates(cx);
            catalog
        });
        cx.set_global(TheCatalog(catalog.clone()));
        catalog
    }

    fn new(folder: PathBuf, list: &Path) -> Self {
        let (registry, problem) = match Registry::open(list) {
            Ok(registry) => (registry, None),
            Err(error) => (
                Registry {
                    repositories: Vec::new(),
                },
                Some(error.to_string().into()),
            ),
        };
        let mut catalog = Self {
            store: Arc::new(Store::new(folder.clone())),
            folder,
            registry,
            entries: HashMap::new(),
            problem,
        };
        for repository in &catalog.registry.repositories {
            let compared = catalog.changes_file(&repository.id).is_file();
            let entry = catalog.entries.entry(repository.id.clone()).or_default();
            entry.compared = compared;
        }
        catalog
    }

    pub fn repositories(&self) -> &[Repository] {
        &self.registry.repositories
    }

    pub fn problem(&self) -> Option<SharedString> {
        self.problem.clone()
    }

    pub fn problem_of(&self, id: &str) -> Option<SharedString> {
        self.entries.get(id)?.problem.clone()
    }

    pub fn state(&self, repository: &Repository) -> State {
        let entry = self.entries.get(&repository.id);
        if let Some(work) = entry.and_then(|entry| entry.work.as_ref()) {
            return State::Working(work.says.clone());
        }
        if self.store.files(repository).is_none() {
            return State::Absent;
        }
        State::Ready {
            newer: entry.and_then(|entry| entry.updates.clone()),
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        if let Err(error) = self.registry.save(&paths::config_dir().join("repos.toml")) {
            self.problem = Some(error.to_string().into());
        }
        cx.notify();
    }

    /// Adds a repository by its address and gets it.
    pub fn add(&mut self, url: &str, cx: &mut Context<Self>) -> Result<String, RepoError> {
        let id = self.registry.add(url)?.id.clone();
        self.save(cx);
        self.get(&id, None, cx);
        Ok(id)
    }

    /// Uses a folder of the learner, which is only read (`GM-REPO-4`).
    pub fn attach(&mut self, folder: &Path, cx: &mut Context<Self>) -> Result<String, RepoError> {
        let id = self.registry.attach(folder)?.id.clone();
        self.detect(&id);
        self.save(cx);
        Ok(id)
    }

    /// Takes a repository off the list, with its copy and its index.
    pub fn remove(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(repository) = self.registry.get(id).cloned() else {
            return;
        };
        self.stop(id);
        self.registry
            .repositories
            .retain(|repository| repository.id != id);
        self.entries.remove(id);
        self.save(cx);
        let store = self.store.clone();
        let made = [self.index_file(id), self.changes_file(id)];
        cx.background_spawn(async move {
            for file in made {
                // It may never have been made.
                std::fs::remove_file(file).ok();
            }
            if let Err(error) = store.remove(&repository) {
                log::error!("{error}");
            }
        })
        .detach();
    }

    pub fn stop(&self, id: &str) {
        if let Some(work) = self.entries.get(id).and_then(|entry| entry.work.as_ref()) {
            work.stop.store(true, Ordering::Relaxed);
        }
    }

    fn index_file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.index"))
    }

    fn changes_file(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.changes.json"))
    }

    /// The file that says what the last update of a repository changed (A13).
    pub fn changes(&self, id: &str) -> Option<PathBuf> {
        let compared = self.entries.get(id).is_some_and(|entry| entry.compared);
        compared.then(|| self.changes_file(id))
    }

    /// Root, toolchain and maps are found, and not asked for (`GM-REPO-6`).
    fn detect(&mut self, id: &str) {
        let Some(files) = self
            .registry
            .get(id)
            .and_then(|known| self.store.files(known))
        else {
            return;
        };
        let found = inspect(&files);
        let known = self.registry.repositories.iter_mut().find(|r| r.id == id);
        if let Some(repository) = known
            && repository.index.is_empty()
        {
            if let Some(root) = found.lean_root {
                repository.lean_root = root;
            }
            repository.index = found.index;
        }
    }

    /// Runs `work` in the background, and shows what it says on the way.
    fn start<T: Send + 'static>(
        &mut self,
        id: &str,
        says: &str,
        work: impl FnOnce(&AtomicBool, &(dyn Fn(&str) + Sync)) -> Result<T, String> + Send + 'static,
        then: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), SharedString>> {
        let entry = self.entries.entry(id.to_owned()).or_default();
        if entry.work.is_some() {
            return Task::ready(Err("This repository is busy. Try again in a moment.".into()));
        }
        let stop = Arc::new(AtomicBool::new(false));
        entry.problem = None;
        entry.work = Some(Work {
            says: says.to_owned().into(),
            stop: stop.clone(),
        });
        cx.notify();
        let (sender, mut heard) = unbounded::<String>();
        let working = cx.background_spawn(async move {
            let tell = |line: &str| {
                UnboundedSender::unbounded_send(&sender, line.trim().to_owned()).ok();
            };
            work(&stop, &tell)
        });
        let id = id.to_owned();
        cx.spawn(async move |this, cx| {
            while let Some(line) = heard.next().await {
                let told = this.update(cx, |this, cx| {
                    let entry = this.entries.get_mut(&id);
                    if let Some(work) = entry.and_then(|entry| entry.work.as_mut()) {
                        work.says = line.into();
                        cx.notify();
                    }
                });
                if told.is_err() {
                    break;
                }
            }
            let done = working.await;
            let ended = this.update(cx, |this, cx| {
                cx.notify();
                // It may have been removed in the meantime.
                let Some(entry) = this.entries.get_mut(&id) else {
                    return Err(SharedString::from("stopped"));
                };
                entry.work = None;
                match done {
                    Ok(made) => {
                        log::debug!("{id}: done");
                        then(this, made, cx);
                        Ok(())
                    }
                    Err(problem) => {
                        log::debug!("{id}: {problem}");
                        let problem = SharedString::from(problem);
                        entry.problem = Some(problem.clone());
                        Err(problem)
                    }
                }
            });
            ended.unwrap_or_else(|_| Err("stopped".into()))
        })
    }

    /// Gets a revision of a repository and makes its index. Without a `rev`, the one in the
    /// list (`GM-REPO-1`).
    pub fn get(&mut self, id: &str, rev: Option<String>, cx: &mut Context<Self>) {
        let Some(repository) = self.registry.get(id).cloned() else {
            return;
        };
        let store = self.store.clone();
        let name = id.to_owned();
        let changes = self.changes_file(id);
        self.start(
            id,
            "Asking for the files…",
            move |stop, tell| {
                let before = store.current(&repository);
                let rev = store
                    .update(&repository, rev.as_deref(), stop, tell)
                    .map_err(|error| error.to_string())?;
                let compared = match before {
                    Some(before) if before != rev => {
                        tell("Comparing the two versions…");
                        // The update is done. Without a comparison the library is still good.
                        Changes::keep(&store, &repository, (&before, &rev), &changes, stop)
                            .inspect_err(|error| log::error!("no comparison: {error}"))
                            .is_ok()
                    }
                    _ => changes.is_file(),
                };
                Ok((rev, compared))
            },
            move |this, (rev, compared), cx| {
                this.detect(&name);
                let known = this.registry.repositories.iter_mut().find(|r| r.id == name);
                if let Some(known) = known {
                    known.rev = Some(rev);
                }
                if let Some(entry) = this.entries.get_mut(&name) {
                    entry.updates = None;
                    entry.compared = compared;
                    entry.shelf = Weak::new();
                }
                this.save(cx);
                this.open(&name, cx).detach();
            },
            cx,
        )
        .detach();
    }

    /// Looks for a newer commit, because the learner asked.
    pub fn look_for_update(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(repository) = self.registry.get(id).cloned() else {
            return;
        };
        let store = self.store.clone();
        let name = id.to_owned();
        self.start(
            id,
            "Looking for a newer version…",
            move |stop, tell| {
                store
                    .newer(&repository, stop, tell)
                    .map_err(|error| error.to_string())
            },
            move |this, found, _| {
                if let Some(entry) = this.entries.get_mut(&name) {
                    entry.updates = found;
                }
            },
            cx,
        )
        .detach();
    }

    /// Once a day, for the copies that are here (`GM-REPO-2`). A learner without a network
    /// should not see an error for something they did not ask for, so it is only logged.
    fn look_for_updates(&self, cx: &mut Context<Self>) {
        let due: Vec<Repository> = self
            .repositories()
            .iter()
            .filter(|known| self.store.current(known).is_some() && self.store.is_due(known))
            .cloned()
            .collect();
        for repository in due {
            let store = self.store.clone();
            let id = repository.id.clone();
            let looking = cx.background_spawn(async move {
                store.newer(&repository, &AtomicBool::new(false), &|_| {})
            });
            cx.spawn(async move |this, cx| match looking.await {
                Ok(found) => {
                    this.update(cx, |this, cx| {
                        this.entries.entry(id).or_default().updates = found;
                        cx.notify();
                    })
                    .ok();
                }
                Err(error) => log::info!("no answer about {id}: {error}"),
            })
            .detach();
        }
    }

    /// The library of a repository, with its index made or brought up to date.
    pub fn open(&mut self, id: &str, cx: &mut Context<Self>) -> Task<Opened> {
        let entry = self.entries.get(id);
        if let Some(shelf) = entry.and_then(|entry| entry.shelf.upgrade()) {
            return Task::ready(Ok(shelf));
        }
        let Some(repository) = self.registry.get(id).cloned() else {
            return Task::ready(Err("This repository is not on the list.".into()));
        };
        let (Some(files), Some(folder)) = (
            self.store.files(&repository),
            self.store.library(&repository),
        ) else {
            return Task::ready(Err(format!(
                "{} is not on this computer yet.",
                repository.title
            )
            .into()));
        };
        let index = self.index_file(id);
        let rev = self.store.current(&repository);
        let (name, (sender, receiver)) = (id.to_owned(), futures::channel::oneshot::channel());
        let started = self.start(
            id,
            "Reading the library…",
            move |_, _| shelf(&repository, rev, &files, &folder, &index).map(Arc::new),
            move |this, shelf, _| {
                if let Some(entry) = this.entries.get_mut(&name) {
                    entry.shelf = Arc::downgrade(&shelf);
                }
                sender.send(shelf).ok();
            },
            cx,
        );
        cx.spawn(async move |_, _| {
            started.await?;
            receiver.await.map_err(|_| "stopped".into())
        })
    }

    /// The repository that a file belongs to, and its path in the library.
    pub fn owner(&self, file: &Path) -> Option<(String, String)> {
        self.repositories().iter().find_map(|repository| {
            let library = self.store.library(repository)?;
            let path = file.strip_prefix(&library).ok()?;
            let path = path.to_str()?.replace(std::path::MAIN_SEPARATOR, "/");
            Some((repository.id.clone(), path))
        })
    }

    /// The folder of the copy that a scene came from, by what it names as its source.
    pub fn files_of(&self, source: &str) -> Option<PathBuf> {
        self.repositories()
            .iter()
            .filter(|known| source_name(known) == source || known.id == source)
            .find_map(|known| self.store.files(known))
    }
}

/// What a scene calls the repository.
fn source_name(repository: &Repository) -> &str {
    if repository.url.is_empty() {
        &repository.title
    } else {
        &repository.url
    }
}

/// Opens the index, reads what changed since, and looks up what panels need.
fn shelf(
    repository: &Repository,
    rev: Option<String>,
    files: &Path,
    folder: &Path,
    index: &Path,
) -> Result<Shelf, String> {
    // A damaged index, or one of an older version, is made again.
    let known = Library::open(index).ok();
    let library = match known {
        // The files of a fetched revision never change.
        Some(known) if rev.is_some() && known.folder() == folder => known,
        known => {
            let library = known
                .unwrap_or_default()
                .update(folder)
                .map_err(|error| error.to_string())?;
            library.save(index).map_err(|error| error.to_string())?;
            library
        }
    };
    let found = inspect(files);
    let maps: Vec<String> = repository
        .index
        .iter()
        .filter(|map| map.ends_with(".json"))
        .cloned()
        .collect();
    Ok(Shelf {
        id: repository.id.clone(),
        title: repository.title.clone(),
        clusters: gm_author::clusters(&library),
        goals: library.claims(files, &maps),
        from: Provenance {
            repo: Some(source_name(repository).to_owned()),
            rev,
            toolchain: found.toolchain,
            folder: match repository.lean_root.as_str() {
                "." => String::new(),
                root => root.to_owned(),
            },
        },
        library: Arc::new(library),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    async fn a_folder_of_the_learner_opens_and_follows_its_changes(cx: &mut gpui::TestAppContext) {
        cx.executor().allow_parking();
        let home = std::env::temp_dir().join(format!("gm-catalog-{}", std::process::id()));
        let own = home.join("own");
        std::fs::create_dir_all(own.join("lean")).unwrap();
        std::fs::write(own.join("lean/lakefile.toml"), "name = \"own\"\n").unwrap();
        std::fs::write(own.join("lean/A.lean"), "theorem a : 1 = 1 := rfl\n").unwrap();
        let catalog = cx.new(|_| Catalog::new(home.join("store"), &home.join("repos.toml")));
        let id = catalog.update(cx, |catalog, _| {
            let id = catalog.registry.attach(&own).unwrap().id.clone();
            catalog.detect(&id);
            id
        });
        let opening = catalog.update(cx, |catalog, cx| catalog.open(&id, cx));
        let first = opening.await.unwrap();
        assert_eq!(first.library.declarations_named("a").len(), 1);
        assert_eq!(first.from.folder, "lean");
        let same = catalog.update(cx, |catalog, cx| catalog.open(&id, cx));
        assert!(Arc::ptr_eq(&first, &same.await.unwrap()));
        catalog.read_with(cx, |catalog, _| {
            let own = own.canonicalize().unwrap();
            let owner = catalog.owner(&own.join("lean/A.lean"));
            assert_eq!(owner, Some((id.clone(), "A.lean".into())));
            assert_eq!(catalog.files_of("own"), Some(own));
        });

        // Nobody uses it any more, so the next one reads the file that came since.
        drop(first);
        std::fs::write(own.join("lean/B.lean"), "theorem b : 1 = 1 := rfl\n").unwrap();
        let again = catalog.update(cx, |catalog, cx| catalog.open(&id, cx));
        assert_eq!(again.await.unwrap().library.modules().len(), 2);
        std::fs::remove_dir_all(&home).unwrap();
    }
}

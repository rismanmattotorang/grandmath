//! The folder with the models of this computer, and their download.

use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

use crate::{Model, Size};

const HOST: &str = "https://huggingface.co";
/// Room that stays free on the disk.
const SPARE: u64 = 2_000_000_000;
const TRIES: u32 = 5;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("stopped. What has arrived is kept, and the download can go on later")]
    Stopped,
    #[error("the disk has room for {free}, and this model needs {needs}", free = Size(*free), needs = Size(*needs))]
    DiskFull { needs: u64, free: u64 },
    #[error("Hugging Face could not be reached: {0}. What has arrived is kept")]
    Network(String),
    #[error("Hugging Face answered {0}")]
    Refused(u16),
    #[error("the file is not the one GrandMath expects, so it was removed")]
    WrongFile,
}

/// How far a download is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub arrived: u64,
    pub total: u64,
    /// The last step: the whole file is compared with its hash.
    pub checking: bool,
}

#[derive(Clone, Debug)]
pub struct Store {
    folder: PathBuf,
    host: String,
}

impl Store {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        Self {
            folder: folder.into(),
            host: HOST.into(),
        }
    }

    /// The folder that the app and the command line share. `GRANDMATH_MODELS` names another
    /// one, for a second disk.
    pub fn home() -> Option<Self> {
        let variable = |name| {
            std::env::var_os(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let folder = variable("GRANDMATH_MODELS").or_else(|| {
            if cfg!(target_os = "windows") {
                Some(variable("LOCALAPPDATA")?.join("GrandMath").join("models"))
            } else if cfg!(target_os = "macos") {
                Some(variable("HOME")?.join("Library/Application Support/GrandMath/models"))
            } else {
                variable("XDG_DATA_HOME")
                    .or_else(|| Some(variable("HOME")?.join(".local/share")))
                    .map(|folder| folder.join("grandmath/models"))
            }
        })?;
        Some(Self::new(folder))
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Where a model is or will be. The first digits of the hash keep versions apart.
    pub fn path(&self, model: &Model) -> PathBuf {
        let version = model.sha256.get(..8).unwrap_or_default();
        self.folder.join(format!("{}-{version}.gguf", model.id))
    }

    fn part(&self, model: &Model) -> PathBuf {
        self.path(model).with_extension("part")
    }

    /// A file gets its name only after its hash was right, so the length is enough here.
    pub fn has(&self, model: &Model) -> bool {
        std::fs::metadata(self.path(model)).is_ok_and(|file| file.len() == model.bytes)
    }

    /// Bytes of a download that was stopped.
    pub fn arrived(&self, model: &Model) -> u64 {
        std::fs::metadata(self.part(model)).map_or(0, |file| file.len())
    }

    /// Removes a model, or what has arrived of it.
    pub fn remove(&self, model: &Model) -> io::Result<()> {
        for path in [self.path(model), self.part(model)] {
            match std::fs::remove_file(path) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }

    /// Fetches a model. A download that was broken off goes on where it ended.
    pub async fn download(
        &self,
        model: &Model,
        stop: &CancellationToken,
        mut tell: impl FnMut(Progress),
    ) -> Result<PathBuf, StoreError> {
        if self.has(model) {
            return Ok(self.path(model));
        }
        std::fs::create_dir_all(&self.folder)?;
        let needs = model.bytes.saturating_sub(self.arrived(model)) + SPARE;
        if let Some(free) = free_space(&self.folder)
            && free < needs
        {
            return Err(StoreError::DiskFull { needs, free });
        }
        let client = reqwest::Client::builder()
            .https_only(self.host.starts_with("https"))
            .user_agent("grandmath")
            .connect_timeout(std::time::Duration::from_secs(20))
            .read_timeout(std::time::Duration::from_secs(60))
            .build()
            .map_err(|error| StoreError::Network(error.to_string()))?;
        let mut tries = 0;
        loop {
            let before = self.arrived(model);
            if before == model.bytes {
                break;
            }
            let result = tokio::select! {
                biased;
                () = stop.cancelled() => return Err(StoreError::Stopped),
                result = self.fetch(&client, model, &mut tell) => result,
            };
            match result {
                Ok(()) => break,
                Err(StoreError::Network(why)) => {
                    // As long as something arrives it is worth going on.
                    tries = if self.arrived(model) > before {
                        1
                    } else {
                        tries + 1
                    };
                    if tries >= TRIES {
                        return Err(StoreError::Network(why));
                    }
                    let wait = std::time::Duration::from_secs(1 << tries);
                    tokio::select! {
                        () = stop.cancelled() => return Err(StoreError::Stopped),
                        () = tokio::time::sleep(wait) => {}
                    }
                }
                Err(error) => return Err(error),
            }
        }
        tell(Progress {
            arrived: model.bytes,
            total: model.bytes,
            checking: true,
        });
        let part = self.part(model);
        let found = {
            let part = part.clone();
            let hashing = tokio::task::spawn_blocking(move || hash(&part));
            hashing.await.map_err(io::Error::other)??
        };
        if found != model.sha256 {
            std::fs::remove_file(&part)?;
            return Err(StoreError::WrongFile);
        }
        std::fs::rename(&part, self.path(model))?;
        Ok(self.path(model))
    }

    async fn fetch(
        &self,
        client: &reqwest::Client,
        model: &Model,
        tell: &mut impl FnMut(Progress),
    ) -> Result<(), StoreError> {
        let network = |error: reqwest::Error| StoreError::Network(error.without_url().to_string());
        let mut arrived = self.arrived(model);
        if arrived > model.bytes {
            std::fs::remove_file(self.part(model))?;
            arrived = 0;
        }
        let url = format!(
            "{}/{}/resolve/{}/{}",
            self.host, model.repository, model.revision, model.file
        );
        let mut request = client.get(url);
        if arrived > 0 {
            request = request.header("range", format!("bytes={arrived}-"));
        }
        let mut reply = request.send().await.map_err(network)?;
        match reply.status().as_u16() {
            // The whole file, although only the rest was asked for.
            200 => arrived = 0,
            206 => {}
            status @ (408 | 429 | 500..=599) => {
                return Err(StoreError::Network(format!("it answered {status}")));
            }
            status => return Err(StoreError::Refused(status)),
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(false)
            .open(self.part(model))
            .await?;
        file.set_len(arrived).await?;
        file.seek(io::SeekFrom::End(0)).await?;
        let mut shown = 0;
        loop {
            let chunk = reply.chunk().await;
            let Some(chunk) = chunk.map_err(network).transpose() else {
                break;
            };
            let chunk = match chunk {
                Ok(chunk) => chunk,
                Err(error) => {
                    file.flush().await?;
                    return Err(error);
                }
            };
            arrived += chunk.len() as u64;
            if arrived > model.bytes {
                drop(file);
                std::fs::remove_file(self.part(model))?;
                return Err(StoreError::WrongFile);
            }
            file.write_all(&chunk).await?;
            if arrived - shown > 4_000_000 || arrived == model.bytes {
                shown = arrived;
                tell(Progress {
                    arrived,
                    total: model.bytes,
                    checking: false,
                });
            }
        }
        file.flush().await?;
        file.sync_all().await?;
        if arrived < model.bytes {
            return Err(StoreError::Network("the connection ended early".into()));
        }
        Ok(())
    }
}

fn hash(path: &Path) -> io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    file.rewind()?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

/// Free bytes where a folder is, if the system says.
fn free_space(folder: &Path) -> Option<u64> {
    let folder = folder.canonicalize().ok()?;
    let disks = sysinfo::Disks::new_with_refreshed_list();
    disks
        .iter()
        .filter(|disk| folder.starts_with(disk.mount_point()))
        .max_by_key(|disk| disk.mount_point().as_os_str().len())
        .map(sysinfo::Disk::available_space)
}

#[cfg(test)]
mod tests;

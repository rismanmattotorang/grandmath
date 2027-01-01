//! The newest release, and its package for this computer.

use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::{Client, StatusCode, Url};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use crate::{UpdateError, at};

/// A release that is newer than this GrandMath.
#[derive(Clone, Debug)]
pub struct Release {
    pub version: Version,
    /// The page with what is new.
    pub page: String,
    pub package: Package,
}

/// A file of a release.
#[derive(Clone, Debug)]
pub struct Package {
    address: String,
    pub bytes: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct Answer {
    tag_name: String,
    html_url: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

/// Looks up the newest release at `address`. Nothing if `current` is as new. `package` is the
/// file that this installation came from.
pub fn newest(address: &str, current: &str, package: &str) -> Result<Option<Release>, UpdateError> {
    let answer = wait(async {
        let reply = client(address)?
            .get(address)
            .header("accept", "application/vnd.github+json")
            .send()
            .await?;
        // A repository without a release answers like this.
        if reply.status() == StatusCode::NOT_FOUND {
            return Err(UpdateError::NoRelease);
        }
        Ok(reply.error_for_status()?.bytes().await?)
    })?;
    read(&answer, current, package)
}

fn read(answer: &[u8], current: &str, package: &str) -> Result<Option<Release>, UpdateError> {
    let answer: Answer = serde_json::from_slice(answer).map_err(|_| UpdateError::Answer)?;
    let version = answer.tag_name.trim_start_matches('v');
    let version = Version::parse(version).map_err(|_| UpdateError::Answer)?;
    let current = Version::parse(current).map_err(|_| UpdateError::Answer)?;
    if version <= current {
        return Ok(None);
    }
    let asset = answer.assets.into_iter().find(|one| one.name == package);
    let asset = asset.ok_or(UpdateError::NoDownload)?;
    let sha256 = asset
        .digest
        .as_deref()
        .and_then(|digest| digest.strip_prefix("sha256:"))
        .ok_or(UpdateError::NoDownload)?
        .to_ascii_lowercase();
    Ok(Some(Release {
        version,
        page: answer.html_url,
        package: Package {
            address: asset.browser_download_url,
            bytes: asset.size,
            sha256,
        },
    }))
}

impl Package {
    /// Downloads the package and compares it with its checksum. `listen` hears the share that
    /// is there, in per cent.
    pub fn download(
        &self,
        stop: &AtomicBool,
        listen: &mut dyn FnMut(u64),
    ) -> Result<Vec<u8>, UpdateError> {
        wait(async {
            let request = client(&self.address)?.get(&self.address);
            let mut reply = request.send().await?.error_for_status()?;
            let (mut packed, mut told) = (Vec::new(), 0);
            while let Some(part) = reply.chunk().await? {
                if stop.load(Ordering::Relaxed) {
                    return Err(UpdateError::Stopped);
                }
                packed.extend_from_slice(&part);
                let here = packed.len() as u64;
                if here > self.bytes {
                    return Err(UpdateError::Checksum);
                }
                let share = (here * 100).checked_div(self.bytes).unwrap_or(0);
                if share >= told + 5 {
                    told = share;
                    listen(share);
                }
            }
            let found = Sha256::digest(&packed);
            let found: String = found.iter().map(|byte| format!("{byte:02x}")).collect();
            if found == self.sha256 {
                Ok(packed)
            } else {
                Err(UpdateError::Checksum)
            }
        })
    }
}

fn wait<T>(work: impl Future<Output = Result<T, UpdateError>>) -> Result<T, UpdateError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(at("the network"))?
        .block_on(work)
}

/// Only an encrypted connection, except to this computer itself, which the tests use.
fn client(address: &str) -> Result<Client, UpdateError> {
    let local = Url::parse(address).is_ok_and(|url| url.host_str() == Some("127.0.0.1"));
    Ok(Client::builder()
        .user_agent("grandmath")
        .https_only(!local)
        .build()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};
    use std::net::TcpListener;

    fn answer(tag: &str, digest: &str) -> Vec<u8> {
        format!(
            r#"{{"tag_name":"{tag}","html_url":"https://example.org/notes","assets":[
                {{"name":"other.zip","browser_download_url":"https://example.org/o","size":1,"digest":null}},
                {{"name":"mine.zip","browser_download_url":"https://example.org/m","size":5,"digest":{digest}}}]}}"#
        )
        .into_bytes()
    }

    #[test]
    fn only_a_newer_version_with_a_checksum_is_offered() {
        let good = r#""sha256:AB""#;
        let found = read(&answer("v0.10.0", good), "0.9.1", "mine.zip");
        let found = found.unwrap().unwrap();
        assert_eq!(found.version, Version::new(0, 10, 0));
        assert_eq!(
            (found.package.sha256.as_str(), found.package.bytes),
            ("ab", 5)
        );
        for old in ["v0.9.1", "0.9.0", "v0.9.1-beta.1"] {
            assert!(
                read(&answer(old, good), "0.9.1", "mine.zip")
                    .unwrap()
                    .is_none()
            );
        }
        for (digest, name) in [
            ("null", "mine.zip"),
            (r#""md5:1""#, "mine.zip"),
            (good, "no.zip"),
        ] {
            let refused = read(&answer("v1.0.0", digest), "0.9.1", name);
            assert!(matches!(refused, Err(UpdateError::NoDownload)), "{digest}");
        }
        assert!(matches!(
            read(b"<html>", "0.9.1", "mine.zip"),
            Err(UpdateError::Answer)
        ));
    }

    /// Answers each request with the same bytes.
    fn serve(status: &'static str, body: &'static [u8]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = [0; 2048];
                let _ = stream.read(&mut request);
                let head = format!("HTTP/1.1 {status}\r\ncontent-length: {}\r\n", body.len());
                let _ = stream.write_all(format!("{head}connection: close\r\n\r\n").as_bytes());
                let _ = stream.write_all(body);
            }
        });
        address
    }

    #[test]
    fn a_damaged_download_is_refused() {
        let package = |sha256: &str, bytes| Package {
            address: serve("200 OK", b"hello"),
            bytes,
            sha256: sha256.into(),
        };
        let good = "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824";
        let go = AtomicBool::new(false);
        let mut heard = Vec::new();
        let packed = package(good, 5).download(&go, &mut |share| heard.push(share));
        assert_eq!((packed.unwrap(), heard), (b"hello".to_vec(), vec![100]));
        for broken in [package(&good.replace('2', "3"), 5), package(good, 4)] {
            let refused = broken.download(&go, &mut |_| {});
            assert!(matches!(refused, Err(UpdateError::Checksum)));
        }
        let stopped = package(good, 5).download(&AtomicBool::new(true), &mut |_| {});
        assert!(matches!(stopped, Err(UpdateError::Stopped)));
    }

    #[test]
    fn a_repository_without_a_release_is_not_a_failure_of_the_network() {
        let address = serve("404 Not Found", b"{}");
        assert!(matches!(
            newest(&address, "0.1.0", "mine.zip"),
            Err(UpdateError::NoRelease)
        ));
        let plain = newest("http://example.org/", "0.1.0", "mine.zip");
        assert!(matches!(plain, Err(UpdateError::Network(_))));
    }
}

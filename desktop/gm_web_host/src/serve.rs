//! Serves the pages to a browser on this computer (`GM-WEB-2`). The address holds a secret,
//! because every program and every web page on the computer can reach a local port.

use std::io::{self, BufRead as _, BufReader, Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use gm_scene::Scene;

use crate::{CONTENT_SECURITY_POLICY, HostError, has_pages, page};

/// More bytes of a request are not read.
const LONGEST: u64 = 16 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);

/// Runs until the app ends.
pub struct Served {
    address: SocketAddr,
    secret: String,
    scene: Arc<Mutex<Vec<u8>>>,
}

pub fn serve() -> Result<Served, HostError> {
    if !has_pages() {
        return Err(HostError::NoPages);
    }
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let served = Served {
        address: listener.local_addr()?,
        secret: uuid::Uuid::new_v4().simple().to_string(),
        scene: Arc::default(),
    };
    let (host, secret, scene) = (
        served.address.to_string(),
        served.secret.clone(),
        served.scene.clone(),
    );
    thread::Builder::new()
        .name("studio".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                let (host, secret, scene) = (host.clone(), secret.clone(), scene.clone());
                let answering = thread::Builder::new().name("studio page".into());
                // A page that is not answered can be loaded again.
                let _ = answering.spawn(move || answer(&stream, &host, &secret, &scene));
            }
        })?;
    Ok(served)
}

impl Served {
    /// The address of a topic, which has sliders and an exercise.
    pub fn topic(&self, id: &str) -> String {
        format!("http://{}/{}/index.html#{id}", self.address, self.secret)
    }

    /// The address of any other scene. Studio shows the last one.
    pub fn scene(&self, scene: &Scene) -> serde_json::Result<String> {
        let text = serde_json::to_vec(scene)?;
        *self.scene.lock().unwrap_or_else(PoisonError::into_inner) = text;
        // The id makes the browser notice that the address is a new one.
        Ok(format!(
            "http://{}/{}/index.html?{}#scene",
            self.address,
            self.secret,
            uuid::Uuid::new_v4().simple()
        ))
    }
}

/// The path of a request, if it is meant for this server and knows the secret.
fn wanted<'a>(lines: &'a [String], host: &str, secret: &str) -> Option<&'a str> {
    let mut first = lines.first()?.split(' ');
    let (method, target) = (first.next()?, first.next()?);
    // A name that an attacker points at this computer arrives with another host.
    let same_host = lines.iter().skip(1).any(|line| {
        line.split_once(':')
            .is_some_and(|(name, value)| name.eq_ignore_ascii_case("host") && value.trim() == host)
    });
    let path = target.split(['?', '#']).next()?;
    let rest = path.strip_prefix('/')?.strip_prefix(secret)?;
    (method == "GET" && same_host && rest.starts_with('/')).then_some(rest)
}

fn answer(stream: &TcpStream, host: &str, secret: &str, scene: &Mutex<Vec<u8>>) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut lines = Vec::new();
    for line in BufReader::new(stream.take(LONGEST)).lines() {
        let line = line?;
        if line.is_empty() {
            break;
        }
        lines.push(line);
    }
    let path = wanted(&lines, host, secret);
    let opened;
    let found = match path {
        Some("/scene.json") => {
            opened = scene.lock().unwrap_or_else(PoisonError::into_inner).clone();
            (!opened.is_empty()).then_some(("application/json", opened.as_slice()))
        }
        Some(path) => page(path).map(|page| (page.media_type, page.body)),
        None => None,
    };
    let (status, media_type, body) = match found {
        Some((media_type, body)) => ("200 OK", media_type, body),
        None => ("404 Not Found", "text/plain", &b"not here"[..]),
    };
    let mut stream = stream;
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {media_type}\r\nContent-Length: {}\r\n\
         Content-Security-Policy: {CONTENT_SECURITY_POLICY}\r\nX-Content-Type-Options: nosniff\r\n\
         Referrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_owned).collect()
    }

    /// GM-WEB-1
    #[test]
    fn a_request_needs_the_secret_and_the_right_host() {
        let path = |text: &str| wanted(&lines(text), "127.0.0.1:80", "abc").map(str::to_owned);
        let good = "GET /abc/stage.html?x#y HTTP/1.1\nHost: 127.0.0.1:80";
        assert_eq!(path(good).as_deref(), Some("/stage.html"));
        for bad in [
            "GET /stage.html HTTP/1.1\nHost: 127.0.0.1:80",
            "GET /abcd/stage.html HTTP/1.1\nHost: 127.0.0.1:80",
            "GET /abc/stage.html HTTP/1.1\nHost: evil.example",
            "GET /abc/stage.html HTTP/1.1",
            "POST /abc/stage.html HTTP/1.1\nHost: 127.0.0.1:80",
            "",
        ] {
            assert_eq!(path(bad), None, "{bad}");
        }
    }
}

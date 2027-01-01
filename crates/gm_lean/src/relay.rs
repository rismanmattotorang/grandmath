//! Stands between an editor and Lean's language server, because two things cannot be said
//! in the editor's settings:
//!
//! - Opening a file must not start a build (`GM-LEAN-3`). Lean's server builds what a file
//!   imports unless each `didOpen` says otherwise, so the relay adds that. The editor asks
//!   for a build with the notification [`BUILD`] after the learner has agreed.
//! - The server must run in the folder of the file's own Lean project (`GM-LEAN-2`), which
//!   can be below the folder that is open.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::tools::{Readiness, has_lakefile, project, readiness};

/// From the editor: `{uri, languageId, version, text}` of a file whose imports to build.
pub const BUILD: &str = "$/grandmath/build";
const LARGEST: usize = 64 * 1024 * 1024;

/// Runs until the editor or the server ends the connection. `lake` is the one that a shell
/// would find.
pub fn relay(
    editor: impl Read,
    mut answer: impl Write + Send,
    lake: Option<&Path>,
    home: &Path,
) -> io::Result<()> {
    let mut editor = BufReader::new(editor);
    // The first message is `initialize`, and it names the folders.
    let Some(first) = read(&mut editor)? else {
        return Ok(());
    };
    let folder = folder(&first).map_or_else(std::env::current_dir, Ok)?;
    let lake = match readiness(&folder, lake, home) {
        Readiness::Ready(lake) => lake,
        missing => {
            let advice = missing.advice().unwrap_or_default();
            let id = first.get("id").cloned().unwrap_or_default();
            let error = json!({"code": -32001, "message": advice});
            return write(
                &mut answer,
                &json!({"jsonrpc": "2.0", "id": id, "error": error}),
            );
        }
    };
    let mut server = Command::new(lake)
        // Without a lakefile this falls back to a plain server.
        .arg("serve")
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let (Some(mut input), Some(mut output)) = (server.stdin.take(), server.stdout.take()) else {
        return Err(io::Error::other("Lean's server has no pipes"));
    };
    let result = std::thread::scope(|scope| {
        let back = scope.spawn(move || copy(&mut output, &mut answer));
        write(&mut input, &first)?;
        while let Some(message) = read(&mut editor)? {
            for message in forwarded(message) {
                write(&mut input, &message)?;
            }
        }
        // The server ends when its input does.
        drop(input);
        back.join()
            .unwrap_or_else(|_| Err(io::Error::other("the relay stopped")))
    });
    // After a broken connection the server could go on alone.
    if result.is_err() {
        server.kill().ok();
    }
    server.wait()?;
    result
}

/// What the server gets for a message of the editor.
fn forwarded(mut message: Value) -> Vec<Value> {
    let Some(method) = message.get("method").and_then(Value::as_str) else {
        return vec![message];
    };
    match method {
        "textDocument/didOpen" => {
            message["params"]["dependencyBuildMode"] = "never".into();
            vec![message]
        }
        BUILD => {
            let document = message["params"].take();
            let uri = document["uri"].clone();
            let note = |method: &str, params: Value| json!({"jsonrpc": "2.0", "method": method, "params": params});
            vec![
                note(
                    "textDocument/didClose",
                    json!({"textDocument": {"uri": uri}}),
                ),
                note(
                    "textDocument/didOpen",
                    json!({"textDocument": document, "dependencyBuildMode": "once"}),
                ),
            ]
        }
        _ => vec![message],
    }
}

/// The Lean project for the folder that the editor has open.
fn folder(initialize: &Value) -> Option<PathBuf> {
    let params = initialize.get("params")?;
    let uri = params["workspaceFolders"][0]["uri"]
        .as_str()
        .or_else(|| params["rootUri"].as_str())?;
    let mut open = path(uri)?;
    if open.is_file() {
        open.pop();
    }
    if let Some(project) = project(&open) {
        return Some(project.to_path_buf());
    }
    // Some repositories keep their library one level down.
    let mut below: Vec<PathBuf> = std::fs::read_dir(&open)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|folder| has_lakefile(folder))
        .collect();
    below.sort();
    Some(below.into_iter().next().unwrap_or(open))
}

/// The path of a `file://` address.
fn path(uri: &str) -> Option<PathBuf> {
    let text = uri.strip_prefix("file://")?;
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((first, after)) = rest.split_first() {
        let code = (*first == b'%').then(|| after.get(..2)).flatten();
        let code = code
            .and_then(|code| std::str::from_utf8(code).ok())
            .and_then(|code| u8::from_str_radix(code, 16).ok());
        match code {
            Some(byte) => {
                bytes.push(byte);
                rest = &after[2..];
            }
            None => {
                bytes.push(*first);
                rest = after;
            }
        }
    }
    let text = String::from_utf8(bytes).ok()?;
    // `/C:/folder` on Windows.
    let text = if cfg!(windows) {
        text.trim_start_matches('/')
    } else {
        &text
    };
    Some(PathBuf::from(text))
}

/// Reads one message with its header. Nothing at the end of the stream.
fn read(stream: &mut impl BufRead) -> io::Result<Option<Value>> {
    let mut length = None;
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse::<usize>().ok();
        }
    }
    let length = length
        .filter(|length| *length <= LARGEST)
        .ok_or_else(|| io::Error::other("a message has no usable length"))?;
    let mut body = vec![0; length];
    stream.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(io::Error::other)
}

fn write(stream: &mut impl Write, message: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(message)?;
    write!(stream, "Content-Length: {}\r\n\r\n", body.len())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut buffer = vec![0; 64 * 1024];
    loop {
        let count = from.read(&mut buffer)?;
        if count == 0 {
            return Ok(());
        }
        to.write_all(&buffer[..count])?;
        to.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_a_file_never_builds_and_asking_does() {
        let open = json!({"method": "textDocument/didOpen", "params": {"textDocument": {"uri": "file:///a"}}});
        let sent = forwarded(open);
        assert_eq!(sent[0]["params"]["dependencyBuildMode"], "never");
        assert_eq!(sent[0]["params"]["textDocument"]["uri"], "file:///a");

        let build =
            json!({"method": BUILD, "params": {"uri": "file:///a", "version": 3, "text": "x"}});
        let sent = forwarded(build);
        assert_eq!(sent[0]["method"], "textDocument/didClose");
        assert_eq!(sent[1]["params"]["dependencyBuildMode"], "once");
        assert_eq!(sent[1]["params"]["textDocument"]["version"], 3);

        let other = json!({"id": 1, "result": null});
        assert_eq!(forwarded(other.clone()), [other]);
    }

    #[test]
    fn messages_survive_the_way_through() {
        let message = json!({"id": 1, "text": "α → β"});
        let mut stream = Vec::new();
        write(&mut stream, &message).unwrap();
        write(&mut stream, &message).unwrap();
        let mut stream = &stream[..];
        assert_eq!(read(&mut stream).unwrap(), Some(message.clone()));
        assert_eq!(read(&mut stream).unwrap(), Some(message));
        assert_eq!(read(&mut stream).unwrap(), None);
        assert!(read(&mut &b"Content-Length: 99999999999\r\n\r\n"[..]).is_err());
    }

    #[test]
    fn without_lean_the_editor_is_told_what_to_do() {
        let mut asked = Vec::new();
        let folder = std::env::temp_dir();
        let uri = format!("file://{}", folder.display());
        let first = json!({"id": 7, "method": "initialize", "params": {"rootUri": uri}});
        write(&mut asked, &first).unwrap();
        let mut answer = Vec::new();
        relay(&asked[..], &mut answer, None, Path::new("/nowhere")).unwrap();
        let answer = read(&mut &answer[..]).unwrap().unwrap();
        assert_eq!(answer["id"], 7);
        assert!(
            answer["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Install")
        );
    }

    #[test]
    #[cfg(unix)]
    fn addresses_become_paths() {
        assert_eq!(path("file:///a%20b/%CE%B1"), Some("/a b/α".into()));
        assert_eq!(path("file:///100%"), Some("/100%".into()));
        assert_eq!(path("https://host/a"), None);
    }
}

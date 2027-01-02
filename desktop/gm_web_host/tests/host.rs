//! The pages, the messages and the server.

#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

use std::io::{Read as _, Write as _};
use std::net::TcpStream;

use gm_scene::Scene;
use gm_web_host::{FromStage, ToStage, has_pages, read, serve};

fn euclid() -> Scene {
    let text = include_bytes!("../../../spec/examples/euclid-gcd.scene.json");
    Scene::from_json(text).unwrap()
}

/// The names are those of `packages/stage/src/messages.ts`.
#[test]
fn messages_have_the_names_that_the_stage_knows() {
    let settings = gm_explore::find("clock-arithmetic")
        .and_then(|lesson| lesson.settings(&Default::default()))
        .unwrap();
    let scene = euclid();
    let load = ToStage::Load {
        scene: &scene,
        parameters: &settings,
        keep: true,
    };
    let load = serde_json::to_value(load).unwrap();
    assert_eq!(load["type"], "load");
    assert_eq!(load["scene"]["id"], scene.id);
    assert_eq!(load["keep"], true);
    assert!(load["parameters"][0]["text"].is_string());
    let script = ToStage::Theme { dark: true }.script().unwrap();
    assert_eq!(
        script,
        r#"window.grandmath?.receive({"type":"theme","dark":true})"#
    );
}

/// Rule 6: what a page says is untrusted.
#[test]
fn only_known_messages_are_heard() {
    assert_eq!(
        read(r#"{"type":"ready","profile":"extended"}"#),
        Some(FromStage::Ready)
    );
    assert_eq!(
        read(r#"{"type":"set","parameter":"n","value":7}"#),
        Some(FromStage::Set {
            parameter: "n".into(),
            value: 7
        })
    );
    let anchor = read(r#"{"type":"openAnchor","path":"A/B.lean","line":3}"#);
    assert!(matches!(anchor, Some(FromStage::OpenAnchor { anchor }) if anchor.line == Some(3)));
    for strange in [
        r#"{"type":"run","command":"ls"}"#,
        r#"{"type":"set","parameter":"n","value":1e99}"#,
        "not json",
        &format!(r#"{{"type":"error","message":"{}"}}"#, "x".repeat(20_000)),
    ] {
        assert_eq!(read(strange), None);
    }
}

fn get(address: &str) -> String {
    let rest = address.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(host).unwrap();
    write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\n\r\n").unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    String::from_utf8_lossy(&answer).into_owned()
}

/// GM-WEB-2
#[test]
fn studio_is_served_to_this_computer_with_the_scene() {
    if !has_pages() {
        assert!(serve().is_err());
        return;
    }
    let served = serve().unwrap();
    let address = served.scene(&euclid()).unwrap();
    let page = get(&address);
    assert!(page.starts_with("HTTP/1.1 200"), "{page}");
    assert!(page.contains("Content-Security-Policy: default-src 'none'"));
    let folder = address.split("index.html").next().unwrap();
    assert!(get(&format!("{folder}scene.json")).contains("euclid-gcd"));
    assert!(get(&format!("{folder}../Cargo.toml")).starts_with("HTTP/1.1 404"));
    let host = address.split('/').nth(2).unwrap();
    assert!(get(&format!("http://{host}/index.html")).starts_with("HTTP/1.1 404"));
}

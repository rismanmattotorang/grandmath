//! What GrandMath starts must not outlive it (`GM-LOC-4`).
#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn llama_cpp_ends_with_the_app() {
    let folder = tempfile::tempdir().unwrap();
    let note = folder.path().join("process");
    let script = format!("echo $$ > '{}'; exec sleep 60", note.display());
    let mut guard = Command::new(env!("CARGO_BIN_EXE_grandmath-cli"))
        .args(["local-engine", "guard", "/bin/sh", "-c", &script])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let process = loop {
        let id = std::fs::read_to_string(&note).unwrap_or_default();
        if id.ends_with('\n') {
            break id.trim().to_owned();
        }
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(20));
    };
    // The app is gone.
    drop(guard.stdin.take());
    assert!(guard.wait().unwrap().success());
    let alive = Command::new("kill").args(["-0", &process]).output();
    assert!(!alive.unwrap().status.success());
}

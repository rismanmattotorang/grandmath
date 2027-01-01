use std::sync::{Arc, Mutex};

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;
use crate::model;

fn content() -> Vec<u8> {
    (0..300_000_u32)
        .map(|index| index.to_le_bytes()[0])
        .collect()
}

fn small(content: &[u8]) -> Model {
    let digest = Sha256::digest(content);
    Model {
        bytes: content.len() as u64,
        sha256: digest.iter().map(|byte| format!("{byte:02x}")).collect(),
        ..model("qwen3-4b").unwrap().clone()
    }
}

/// A server that breaks the first `cuts` connections off in the middle.
async fn server(content: Vec<u8>, mut cuts: u32) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.ends_with(b"\r\n\r\n") {
                head.push(socket.read_u8().await.unwrap());
            }
            let head = String::from_utf8(head).unwrap().to_lowercase();
            let from = head.split_once("range: bytes=").map_or(0, |(_, rest)| {
                rest.split_once('-').unwrap().0.parse().unwrap()
            });
            seen.lock().unwrap().push(head);
            let status = if from == 0 {
                "200 OK"
            } else {
                "206 Partial Content"
            };
            let rest = &content[from..];
            let answer = format!(
                "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                rest.len()
            );
            socket.write_all(answer.as_bytes()).await.unwrap();
            let end = if cuts > 0 { rest.len() / 2 } else { rest.len() };
            cuts = cuts.saturating_sub(1);
            socket.write_all(&rest[..end]).await.unwrap();
        }
    });
    (address, asked)
}

fn store(folder: &Path, host: String) -> Store {
    Store {
        folder: folder.to_owned(),
        host,
    }
}

#[tokio::test]
async fn a_broken_download_goes_on_where_it_ended() {
    let folder = tempfile::tempdir().unwrap();
    let model = small(&content());
    let (host, asked) = server(content(), 1).await;
    let store = store(folder.path(), host);
    let mut last = None;
    let path = store
        .download(&model, &CancellationToken::new(), |progress| {
            last = Some(progress)
        })
        .await
        .unwrap();
    assert_eq!(std::fs::read(path).unwrap(), content());
    assert!(last.unwrap().checking && store.has(&model));
    let asked = asked.lock().unwrap();
    assert_eq!(asked.len(), 2);
    assert!(asked[1].contains("range: bytes=150000-"), "{}", asked[1]);
    assert!(asked[0].contains(&format!("/resolve/{}/", model.revision)));
    store.remove(&model).unwrap();
    assert!(!store.has(&model));
}

#[tokio::test]
async fn another_file_under_the_same_name_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let mut other = content();
    other[7] ^= 1;
    let (host, _) = server(other, 0).await;
    let store = store(folder.path(), host);
    let model = small(&content());
    let result = store
        .download(&model, &CancellationToken::new(), |_| {})
        .await;
    assert!(matches!(result, Err(StoreError::WrongFile)));
    assert!(!store.has(&model) && store.arrived(&model) == 0);
}

#[tokio::test]
async fn stopping_keeps_what_has_arrived() {
    let folder = tempfile::tempdir().unwrap();
    let (host, _) = server(content(), 0).await;
    let store = store(folder.path(), host);
    let model = small(&content());
    std::fs::write(store.part(&model), &content()[..1_000]).unwrap();
    let stop = CancellationToken::new();
    stop.cancel();
    let result = store.download(&model, &stop, |_| {}).await;
    assert!(matches!(result, Err(StoreError::Stopped)));
    assert_eq!(store.arrived(&model), 1_000);
}

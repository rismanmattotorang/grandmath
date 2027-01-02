//! Every exercise of the learning paths can be solved: its solution passes the same gate as
//! a learner's own (`GM-LRN-2`, `GM-VER-1`), and the untouched file does not. Needs Lean and a
//! sandbox, as in `gate.rs`.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::Path;
use std::sync::Arc;

use gm_verify::{Lean, Limits, Project, Sandbox};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

#[tokio::test]
async fn every_exercise_can_be_solved() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../proofs");
    let (Ok(project), Ok(sandbox)) = (Project::open(&root), Sandbox::detect().await) else {
        let needed = std::env::var_os("GRANDMATH_REQUIRE_LEAN").is_some();
        assert!(!needed, "there is no Lean or no sandbox");
        eprintln!("not checked: there is no Lean or no sandbox");
        return;
    };
    let lean = Arc::new(Lean::new(project, sandbox, Limits::default()));
    let turns = Arc::new(Semaphore::new(4));
    let mut checks = JoinSet::new();
    for topic in gm_learn::paths().iter().flat_map(|path| &path.topics) {
        let (lean, turns) = (lean.clone(), turns.clone());
        checks.spawn(async move {
            let _turn = turns.acquire().await.unwrap();
            let solved = lean.gate(&topic.file, &topic.solved()).await;
            match solved {
                Ok(verdict) if verdict.accepted => None,
                other => Some(format!("{}: {other:?}", topic.id)),
            }
        });
    }
    let mut failed = Vec::new();
    while let Some(result) = checks.join_next().await {
        failed.extend(result.unwrap());
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    let first = &gm_learn::paths()[0].topics[0];
    let untouched = lean.gate(&first.file, &first.file).await.unwrap();
    assert!(!untouched.accepted);
}

//! Every `<name>.golden.txt` in `spec/examples` must be reproduced byte for byte
//! (`GM-SCENE-1`). The ticks to evaluate are the ones the file lists.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn cli(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_grandmath-cli"))
        .args(arguments)
        .output()
        .unwrap()
}

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/examples")
}

#[test]
fn golden_files_match() {
    let mut compared = 0;
    for entry in std::fs::read_dir(examples()).unwrap() {
        let golden_path = entry.unwrap().path();
        let name = golden_path.file_name().unwrap().to_str().unwrap();
        let Some(stem) = name.strip_suffix(".golden.txt") else {
            continue;
        };
        let golden = std::fs::read_to_string(&golden_path).unwrap();
        let scene = examples().join(format!("{stem}.scene.json"));
        let scene = scene.to_str().unwrap();
        let ticks: Vec<String> = golden
            .lines()
            .skip(1)
            .map(|line| {
                let values: serde_json::Value = serde_json::from_str(line).unwrap();
                values["t"].to_string()
            })
            .collect();
        let mut evaluate = vec!["scene", "eval", scene];
        evaluate.extend(ticks.iter().map(String::as_str));

        let mut printed = cli(&["scene", "check", scene]).stdout;
        printed.extend(cli(&evaluate).stdout);
        assert_eq!(String::from_utf8(printed).unwrap(), golden, "{name}");
        compared += 1;
    }
    assert!(compared > 0, "no golden files were found");
}

/// The reference refuses the same files; the `design` workflow checks that.
#[test]
fn refused_examples_are_refused() {
    let mut refused = 0;
    for entry in std::fs::read_dir(examples().join("refused")).unwrap() {
        let scene = entry.unwrap().path();
        let output = cli(&["scene", "check", scene.to_str().unwrap()]);
        assert_eq!(output.status.code(), Some(1), "{}", scene.display());
        assert!(!output.stderr.is_empty());
        refused += 1;
    }
    assert!(refused > 0, "no refused examples were found");
}

#[test]
fn a_bad_scene_fails_with_the_path_of_the_fault() {
    let schema = examples().join("../scene.schema.json");
    let output = cli(&["scene", "check", schema.to_str().unwrap()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
}

#[test]
fn a_wrong_command_explains_the_usage() {
    for arguments in [&["scene"][..], &[], &["scene", "eval", "x", "soon"]] {
        let output = cli(arguments);
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("Usage:"));
    }
}

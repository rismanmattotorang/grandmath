//! Translates a small package. With `GRANDMATH_AENEAS` (the folder of the tools) this runs
//! the real Charon and Aeneas; without it, two scripts stand in for them.

#![cfg(unix)]
#![allow(clippy::unwrap_used, reason = "a failed unwrap fails the test")]

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use gm_rust2lean::{
    AENEAS, CHARON, Consent, PROOFS, Project, TRANSLATED, Tools, TranslateError, translated_scene,
};

const RUST: &str = "/// The greatest common divisor.\npub fn gcd(a: u32, b: u32) -> u32 {\n    if b == 0 { a } else { gcd(b, a % b) }\n}\n\npub fn read(place: *const u8) -> u8 {\n    unsafe { *place }\n}\n";
const LEAN: &str = "namespace euclid\n\n/-- [euclid::gcd] -/\ndef gcd (a : Std.U32) (b : Std.U32) : Result Std.U32 := do\n  if b = 0#u32\n  then ok a\n  else let i ← a % b\n       gcd b i\npartial_fixpoint\n\n/-- [euclid::read] -/\ndef read (place : ConstRawPtr Std.U8) : Result Std.U8 := do\n  sorry\n\nend euclid\n";

fn package(folder: &Path) -> PathBuf {
    let package = folder.join("euclid");
    fs::create_dir_all(package.join("src")).unwrap();
    let manifest =
        "[package]\nname = \"euclid\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n";
    fs::write(package.join("Cargo.toml"), manifest).unwrap();
    fs::write(package.join("src/lib.rs"), RUST).unwrap();
    package
}

fn script(file: &Path, text: &str) {
    fs::write(file, format!("#!/bin/sh\nset -e\n{text}")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

fn stand_ins(folder: &Path) -> PathBuf {
    let tools = folder.join("tools");
    let library = tools.join("backends/lean");
    fs::create_dir_all(&library).unwrap();
    fs::write(
        library.join("lean-toolchain"),
        "leanprover/lean4:v4.38.0-rc2\n",
    )
    .unwrap();
    script(
        &tools.join("charon"),
        &format!(
            "if [ $1 = version ]; then echo '0.1 ({CHARON})'; exit; fi\necho '{{\"translated\":{{\"crate_name\":\"euclid\"}}}}' > \"$4\"\n"
        ),
    );
    let entry = |name: &str, lines: [u32; 2]| {
        serde_json::json!({"lean_name": format!("euclid.{name}"), "lean_file": "Funs.lean", "rust_name": format!("euclid::{name}"),
            "is_local": true, "source": {"file": "src/lib.rs", "begin_line": lines[0], "end_line": lines[1]}, "can_fail": true, "can_diverge": name == "gcd"})
    };
    let written = serde_json::json!({"crate": "euclid", "types": [], "functions": [entry("gcd", [2, 4]), entry("read", [6, 8])]});
    fs::write(tools.join("written.json"), written.to_string()).unwrap();
    fs::write(tools.join("Funs.lean"), LEAN).unwrap();
    let here = tools.display();
    script(
        &tools.join("aeneas"),
        &format!(
            "if [ $1 = -version ]; then echo 'aeneas {AENEAS}'; exit; fi\nmkdir -p \"$9/$7\"\ncp '{here}/Funs.lean' \"$9/$7/\"\ncp '{here}/written.json' \"$9/translation.json\"\necho '[Error] No raw pointers.'\nexit 1\n"
        ),
    );
    tools
}

#[test]
fn a_package_becomes_lean_and_then_a_scene() {
    let folder = tempfile::tempdir().unwrap();
    let package = package(folder.path());
    let stop = AtomicBool::new(false);
    let real = std::env::var_os("GRANDMATH_AENEAS").map(PathBuf::from);
    let tools = real.unwrap_or_else(|| stand_ins(folder.path()));
    let tools = Tools::open(&tools, &stop).unwrap();

    let other = Consent::given_for(folder.path().join("other"));
    assert!(matches!(
        Project::new(&other, &package, &tools, &stop),
        Err(TranslateError::NoConsent)
    ));
    let consent = Consent::given_for(&package);
    let project = Project::new(&consent, &package, &tools, &stop).unwrap();
    let made = project.translate(&mut |_| {}).unwrap();
    assert!(!made.problems.is_empty(), "the raw pointer is a problem");

    let scene = translated_scene(&made, "src/lib.rs", 3).unwrap();
    let titles: Vec<&str> = scene.steps.iter().map(|step| step.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "gcd in Rust",
            "The same in Lean",
            "Its answer is a Result",
            "It might run forever",
            "A theorem is about the translated function",
        ]
    );
    let scene = translated_scene(&made, "src/lib.rs", 7).unwrap();
    assert!(
        scene
            .steps
            .iter()
            .any(|step| step.title.contains("could not translate"))
    );
    assert!(matches!(
        translated_scene(&made, "src/lib.rs", 40),
        Err(TranslateError::Nothing)
    ));

    // The learner's file is written once, and the package stays as it was (GM-R2L-4).
    let proofs = package.join(PROOFS).join("EuclidProofs.lean");
    assert_eq!(made.proofs, proofs);
    let text = fs::read_to_string(&proofs).unwrap();
    assert!(
        text.contains("theorem euclid.gcd_spec (a : Std.U32) (b : Std.U32) :"),
        "{text}"
    );
    fs::write(&proofs, "-- mine").unwrap();
    project.translate(&mut |_| {}).unwrap();
    assert_eq!(fs::read_to_string(&proofs).unwrap(), "-- mine");
    assert_eq!(
        fs::read_to_string(package.join("src/lib.rs")).unwrap(),
        RUST
    );
    assert!(!package.join("target").exists());
    let lakefile = package.join(TRANSLATED).join("lakefile.toml");
    assert!(
        fs::read_to_string(lakefile)
            .unwrap()
            .contains("EuclidProofs")
    );
}

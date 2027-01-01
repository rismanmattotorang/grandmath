//! Asks a real Lean. Skipped with a message where none is installed, and never skipped in
//! continuous integration, which sets `GRANDMATH_NEEDS_LEAN`.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

use gm_extract::{Consent, ExtractError, Lean};

static STOP: AtomicBool = AtomicBool::new(false);

fn with_lean(test: impl FnOnce(Lean)) {
    let folder = std::env::temp_dir().join(format!("gm-extract-{:?}", std::thread::current().id()));
    std::fs::create_dir_all(&folder).unwrap();
    let scratch: PathBuf = folder.join("scratch");
    let lean = Lean::new(&Consent::given_for(&folder), &folder, &scratch, &STOP).unwrap();
    let missing = matches!(
        lean.trace("Init", "Nat.add", &["1", "0"]),
        Err(ExtractError::NoLean)
    );
    if missing && std::env::var_os("GRANDMATH_NEEDS_LEAN").is_none() {
        eprintln!("skipped: Lean is not installed");
    } else {
        test(lean);
    }
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn traces_the_calls_of_a_recursion() {
    with_lean(|lean| {
        let trace = lean.trace("Init", "Nat.gcd", &["48", "18"]).unwrap();
        let calls: Vec<String> = trace
            .calls
            .iter()
            .map(|call| call.arguments.join(" "))
            .collect();
        assert_eq!(calls, ["48 18", "18 48", "12 18", "6 12", "0 6"]);
        assert!(trace.calls.iter().all(|call| call.value == "6"));
        let wrong = lean.trace("Init", "Nat.gcd", &["48"]);
        assert!(matches!(wrong, Err(ExtractError::Lean(_))), "{wrong:?}");
    });
}

#[test]
fn reads_types_uses_and_axioms() {
    with_lean(|lean| {
        let found = lean.declarations("Init.Data.Nat.Gcd").unwrap();
        let place = |name: &str| found.iter().position(|found| found.name == name).unwrap();
        let commutes = &found[place("Nat.gcd_comm")];
        assert_eq!(commutes.statement, "∀ (m n : Nat), m.gcd n = n.gcd m");
        assert!(commutes.line.is_some());
        assert!(place("Nat.gcd_comm") > place("Nat.dvd_gcd"));
        let axioms = lean.axioms("Init", &["Nat.gcd_comm"]).unwrap();
        assert_eq!(axioms[0].name, "Nat.gcd_comm");
        assert!(
            axioms[0]
                .axioms
                .iter()
                .all(|axiom| axiom == "propext" || axiom == "Quot.sound")
        );
    });
}

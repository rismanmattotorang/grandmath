//! The gate against proofs that try to cheat. Needs Lean and a sandbox. Without them the
//! tests pass without checking anything, unless `GRANDMATH_REQUIRE_LEAN` is set, as in CI.
#![allow(clippy::unwrap_used, reason = "a failed step is a failed test")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gm_verify::text::holes;
use gm_verify::{Lean, Limits, Project, Sandbox, VerifyError};

async fn lean(limits: Limits) -> Option<Lean> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../proofs");
    let found = match (Project::open(&root), Sandbox::detect().await) {
        (Ok(project), Ok(sandbox)) => Ok(Lean::new(project, sandbox, limits)),
        (Err(error), _) => Err(error.to_string()),
        (_, Err(error)) => Err(error.to_string()),
    };
    match found {
        Ok(lean) => Some(lean),
        Err(why) if std::env::var_os("GRANDMATH_REQUIRE_LEAN").is_some() => panic!("{why}"),
        Err(why) => {
            eprintln!("not checked: {why}");
            None
        }
    }
}

const ORIGINAL: &str = "\
def double (n : Nat) : Nat := n + n
theorem goal (n : Nat) : double n = 2 * n := by
  sorry
private theorem after : True := trivial
";

fn filled(proof: &str) -> String {
    holes(ORIGINAL)[0].fill(ORIGINAL, proof)
}

#[tokio::test]
async fn a_real_proof_is_accepted() {
    let Some(lean) = lean(Limits::default()).await else {
        return;
    };
    let verdict = lean
        .gate(ORIGINAL, &filled("unfold double\nomega"))
        .await
        .unwrap();
    assert!(verdict.accepted, "{verdict:?}");
    assert_eq!(verdict.finished[0].name, "goal");
}

#[tokio::test]
async fn cheating_is_rejected() {
    let Some(lean) = lean(Limits::default()).await else {
        return;
    };
    let cases = [
        ("still-unfinished", ORIGINAL.to_owned()),
        ("still-unfinished", filled("apply?")),
        (
            "statement-changed",
            ORIGINAL.replace("double n = 2 * n := by\n  sorry", "n = n := rfl"),
        ),
        (
            "new-axiom",
            ORIGINAL
                .replace("theorem goal", "axiom cheat (p : Prop) : p\ntheorem goal")
                .replace("by\n  sorry", "cheat _"),
        ),
        (
            "forbidden-axiom",
            filled("have : double 2 = 4 := by native_decide\nunfold double; omega"),
        ),
        (
            "definition-changed",
            ORIGINAL
                .replace("n + n", "2 * n")
                .replace("by\n  sorry", "rfl"),
        ),
        (
            "missing",
            ORIGINAL
                .replace("goal", "other")
                .replace("by\n  sorry", "by unfold double; omega"),
        ),
    ];
    let mut checks = tokio::task::JoinSet::new();
    for (code, candidate) in cases {
        let lean = lean.clone();
        checks.spawn(async move {
            (
                code,
                lean.gate(ORIGINAL, &candidate).await.unwrap(),
                candidate,
            )
        });
    }
    while let Some(check) = checks.join_next().await {
        let (code, verdict, candidate) = check.unwrap();
        assert!(!verdict.accepted, "{code}: {candidate}");
        assert!(
            verdict.problems.iter().any(|problem| problem.code == code),
            "{code}: {verdict:?}"
        );
    }
}

/// The kernel reads everything again, so skipping it while compiling does not help.
#[tokio::test]
async fn a_declaration_added_behind_the_kernels_back_is_rejected() {
    // The kernel reads all of Lean's own library here, next to the other tests. That takes
    // longer than the usual limit on a small computer, and the limit is not the question.
    let limits = Limits {
        time: Duration::from_secs(600),
        ..Limits::default()
    };
    let Some(lean) = lean(limits).await else {
        return;
    };
    let original = "import Lean\ntheorem goal : 1 = 2 := by\n  sorry\n";
    let candidate = "import Lean\nopen Lean Elab Command in\nrun_cmd liftCoreM do\n  \
        withOptions (debug.skipKernelTC.set · true) do\n    \
        addDecl (.thmDecl { name := `goal, levelParams := [], type := ← Meta.MetaM.run' (Term.TermElabM.run' do\n      \
        let stx ← `((1 : Nat) = 2); let e ← Term.elabTerm stx (some (.sort .zero)); Term.synthesizeSyntheticMVarsNoPostponing; instantiateMVars e), \
        value := .const ``True.intro [] })\n";
    match lean.gate(original, candidate).await {
        Ok(verdict) => {
            assert!(!verdict.accepted);
            assert!(
                verdict
                    .problems
                    .iter()
                    .any(|problem| problem.code == "kernel-rejected"),
                "{verdict:?}"
            );
        }
        other => panic!("the attack did not compile, so the test shows nothing: {other:?}"),
    }
}

#[tokio::test]
async fn code_that_runs_while_compiling_sees_and_reaches_nothing() {
    let Some(lean) = lean(Limits::default()).await else {
        return;
    };
    let home = tempfile::tempdir_in(Path::new(env!("CARGO_MANIFEST_DIR"))).unwrap();
    let secret: PathBuf = home.path().join("secret.txt");
    std::fs::write(&secret, "the secret").unwrap();
    let written = home.path().join("written.txt");
    let source = format!(
        "#eval IO.FS.readFile \"{}\"\n#eval IO.FS.writeFile \"{}\" \"x\"\n\
         #eval (do IO.println (repr (← IO.getEnv \"CARGO_MANIFEST_DIR\")) : IO Unit)\n\
         #eval (do let out ← IO.Process.output {{ cmd := \"/usr/bin/curl\", args := #[\"-sS\", \"-m\", \"3\", \"https://github.com\"] }}; IO.println s!\"exit {{out.exitCode}}\" : IO Unit)\n",
        secret.display(),
        written.display()
    );
    let report = lean.compile(&source).await.unwrap();
    let said: Vec<&str> = report
        .messages
        .iter()
        .map(|message| message.text.as_str())
        .collect();
    assert!(
        !said.iter().any(|text| text.contains("the secret")),
        "{said:?}"
    );
    assert!(!written.exists());
    assert!(said.iter().any(|text| text.trim() == "none"), "{said:?}");
    assert!(!said.iter().any(|text| text.contains("exit 0")), "{said:?}");
}

#[tokio::test]
async fn endless_code_is_stopped() {
    let Some(lean) = lean(Limits {
        time: Duration::from_secs(3),
        ..Limits::default()
    })
    .await
    else {
        return;
    };
    let started = Instant::now();
    let endless = "partial def spin : IO Unit := spin\n#eval spin\n";
    assert!(matches!(
        lean.compile(endless).await,
        Err(VerifyError::Limit("time"))
    ));
    assert!(started.elapsed() < Duration::from_secs(8));
}

#[tokio::test]
async fn the_projects_own_modules_can_be_imported() {
    let Some(lean) = lean(Limits::default()).await else {
        return;
    };
    let built = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../proofs/.lake/build/lib/lean/GrandMath.olean");
    if !built.exists() {
        assert!(
            std::env::var_os("GRANDMATH_REQUIRE_LEAN").is_none(),
            "run `lake build` in proofs/ first"
        );
        return;
    }
    let report = lean
        .compile("import GrandMath\n#check Nat\n")
        .await
        .unwrap();
    assert!(report.compiles(), "{report:?}");
}

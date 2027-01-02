#!/usr/bin/env python3
"""Turns a Rust function into Lean and into a scene, in a real window. Linux only.

usage: check_rust.py <grandmath> [--pictures <folder>]
Uses the Charon and Aeneas in GRANDMATH_AENEAS. Without it, two scripts stand in for them.
Needs what check_lessons.py needs.
"""
import argparse, json, os, pathlib, re, sys, tempfile, time

from check_lessons import App

RUST = """//! Numbers.

/// The greatest common divisor, by Euclid's algorithm.
pub fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Reads what is at an address.
pub fn read(place: *const u8) -> u8 {
    unsafe { *place }
}
"""
LEAN = """namespace euclid

/-- [euclid::gcd] -/
def gcd (a : Std.U32) (b : Std.U32) : Result Std.U32 := do
  if b = 0#u32
  then ok a
  else let i ← a % b
       gcd b i
partial_fixpoint

end euclid
"""
SOURCE = pathlib.Path(__file__).resolve().parents[1] / "crates/gm_rust2lean/src/tools.rs"

def stand_ins(folder):
    commits = dict(re.findall(r'pub const (AENEAS|CHARON): &str = "(\w+)"', SOURCE.read_text()))
    library = folder / "backends/lean"; library.mkdir(parents=True)
    (library / "lean-toolchain").write_text("leanprover/lean4:v4.38.0-rc2\n"); (folder / "Funs.lean").write_text(LEAN)
    gcd = {"lean_name": "euclid.gcd", "lean_file": "Funs.lean", "rust_name": "euclid::gcd", "is_local": True, "source": {"file": "src/lib.rs", "begin_line": 4, "end_line": 6}, "can_fail": True, "can_diverge": True}
    (folder / "translation.json").write_text(json.dumps({"crate": "euclid", "types": [], "functions": [gcd]}))
    for name, body in {
        "charon": f"""if [ $1 = version ]; then echo '0.1 ({commits["CHARON"]})'; exit; fi
echo 'Compiling euclid' >&2; sleep 1; echo '{{"translated":{{"crate_name":"euclid"}}}}' > "$4" """,
        "aeneas": f"""if [ $1 = -version ]; then echo 'aeneas {commits["AENEAS"]}'; exit; fi
mkdir -p "$9/$7"; cp '{folder}/Funs.lean' "$9/$7/"; cp '{folder}/translation.json' "$9/"; echo '[Error] No raw pointers.'; exit 1""",
    }.items():
        file = folder / name; file.write_text(f"#!/bin/sh\nset -e\n{body}\n"); file.chmod(0o755)
    return folder

def check(app, package):
    app.opened("the window opens with a Rust package")
    app.do("key", "Return"); time.sleep(1)  # the learner trusts the folder
    app.do("mousemove", 700, 400, "click", 1); app.do("key", "ctrl+Home", "Down", "Down", "Down", "Down"); time.sleep(0.5)
    app.picture("rust-file")
    app.do("key", "ctrl+alt+a"); app.expect("asks before it translates, with [12] concerns", "a question comes first, and names the unsafe code")
    time.sleep(0.7); app.picture("rust-question")
    if (package / ".grandmath").exists(): sys.exit("something ran before the learner agreed")
    app.do("key", "Return")
    app.expect(r"euclid..gcd is a scene with 5 steps", "the function becomes Lean and a scene", 60)
    time.sleep(1.5); app.picture("rust-scene")
    proofs = package / ".grandmath/proofs/EuclidProofs.lean"
    if "theorem euclid.gcd_spec" not in proofs.read_text(): sys.exit("there is no theorem to fill in")
    print("ok: the learner's file has a theorem to fill in")
    if (package / "src/lib.rs").read_text() != RUST: sys.exit("the package was changed")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as folder:
        folder = pathlib.Path(folder); home = folder / "home"; home.mkdir()
        package = home / "euclid"; (package / "src").mkdir(parents=True)
        (package / "Cargo.toml").write_text('[package]\nname = "euclid"\nversion = "0.1.0"\nedition = "2024"\n\n[workspace]\n')
        (package / "src/lib.rs").write_text(RUST)
        if "GRANDMATH_AENEAS" not in os.environ: os.environ["GRANDMATH_AENEAS"] = str(stand_ins(folder / "tools"))
        # The real Charon finds its compiler through rustup, which lives in the real home folder.
        for name, place in (("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")): os.environ.setdefault(name, str(pathlib.Path.home() / place))
        app = App(str(pathlib.Path(options.binary).resolve()), home, options.pictures, [str(package), str(package / "src/lib.rs")])
        try: check(app, package)
        finally: app.close()
    print("ok: every Rust check passed")

if __name__ == "__main__": main()

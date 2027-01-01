#!/usr/bin/env python3
"""Rust to Lean with the real Charon and Aeneas, and then Lean's own check of the result.

usage: rust_to_lean.py <grandmath-cli> <folder for the tools> [--lean]
Downloads the tools if the folder is not there. With --lean, `lake` gets Mathlib and builds
the translation and the file with the theorems to fill in (GM-R2L-1 to 4).
"""
import json, pathlib, subprocess, sys, tempfile

RUST = """/// The greatest common divisor.
pub fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// The sum of the numbers from 1 to `n`.
pub fn sum_to(n: u32) -> u32 {
    let mut total = 0;
    let mut i = 0;
    while i < n {
        i += 1;
        total += i;
    }
    total
}

/// A point of the plane.
pub struct Point { pub x: i64, pub y: i64 }

/// The point on the other side of the diagonal.
pub fn mirrored(point: Point) -> Point { Point { x: point.y, y: point.x } }

/// The first of two things.
pub fn first<T>(one: T, _other: T) -> T { one }
"""

def main():
    cli, tools = str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(sys.argv[2]).resolve()
    if not tools.exists(): subprocess.run([cli, "rust", "tools", str(tools)], check=True)
    with tempfile.TemporaryDirectory() as folder:
        package = pathlib.Path(folder) / "euclid"; (package / "src").mkdir(parents=True)
        (package / "Cargo.toml").write_text('[package]\nname = "euclid"\nversion = "0.1.0"\nedition = "2024"\n\n[workspace]\n')
        (package / "src/lib.rs").write_text(RUST)
        subprocess.run([cli, "rust", "check", str(package)], check=True)
        for line, name in ((3, "gcd"), (10, "sum_to"), (18, "Point"), (21, "mirrored"), (24, "first")):
            made = subprocess.run([cli, "rust", "scene", str(package), "src/lib.rs", str(line), "--tools", str(tools), "--allow-build"], check=True, capture_output=True, text=True)
            scene = json.loads(made.stdout)
            if scene["title"] != f"euclid::{name}" or scene["source"]["origin"] != "rust": sys.exit(f"a wrong scene for line {line}: {scene['title']}")
            file = package / "scene.json"; file.write_text(made.stdout)
            subprocess.run([cli, "author", "look", str(file)], check=True, stdout=subprocess.DEVNULL)
            print(f"ok: {scene['title']} has {len(scene['steps'])} steps")
        if "--lean" in sys.argv:
            project = package / ".grandmath/rust2lean"
            for command in (["lake", "update"], ["lake", "exe", "cache", "get"], ["lake", "build", "Euclid", "EuclidProofs"]):
                print("$", *command, flush=True); subprocess.run(command, cwd=project, check=True)
            print("ok: Lean accepts the translation and the theorems to fill in")

if __name__ == "__main__": main()

#!/usr/bin/env python3
"""Moves GrandMath to another version of Zed (GM-SHELL-6). Never run by itself, and never follows `main`.

usage: zed_bump.py <a release such as v1.37.0, or a full commit> [--write]
Without --write it only says what would change. It rewrites the commits of Zed and GPUI, Zed's patch
table, the Rust version and our changed copies of Zed's crates, whose changes it merges. It does not
touch code that no longer compiles. Run the checks of CLAUDE.md afterwards and open a pull request.
"""
import argparse, pathlib, re, subprocess, sys, tempfile, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
ZED, GPUI = "https://github.com/zed-industries/zed", "https://github.com/zed-industries/gpui"
MANIFEST, TOOLCHAIN, SPECS = ROOT / "desktop/Cargo.toml", ROOT / "rust-toolchain.toml", ROOT / "SPECS.md"
COPIES = ROOT / "desktop/patches/zed"

def commit_of(wanted):
    if re.fullmatch("[0-9a-f]{40}", wanted): return wanted
    if not re.fullmatch(r"v[0-9.]+", wanted): sys.exit("name a release such as v1.37.0, or a full commit")
    listed = subprocess.run(["git", "ls-remote", "--", ZED, f"refs/tags/{wanted}", f"refs/tags/{wanted}^{{}}"], capture_output=True, text=True, check=True).stdout.split("\n")
    found = [line.split()[0] for line in listed if line]
    # An annotated tag has a commit of its own, and the last line names the one it points to.
    return found[-1] if found else sys.exit(f"Zed has no release {wanted}")

def zed(commit, path):
    address = f"https://raw.githubusercontent.com/zed-industries/zed/{commit}/{path}"
    with urllib.request.urlopen(address, timeout=60) as answer: return answer.read().decode()

def first(pattern, text, what):
    found = re.search(pattern, text, re.M)
    return found.group(1) if found else sys.exit(f"{what} was not found")

def table(text):
    """The entries of `[patch.crates-io]`, one line each."""
    inside = text.split("[patch.crates-io]", 1)[1].split("\n[", 1)[0]
    return {line.split("=", 1)[0].strip(): line.strip() for line in inside.split("\n") if "=" in line and not line.startswith("#")}

def merged(ours, old, new):
    """Our copy with Zed's changes, and whether both changed the same lines."""
    with tempfile.TemporaryDirectory() as folder:
        names = [pathlib.Path(folder) / name for name in ("ours", "old", "new")]
        for name, text in zip(names, (ours, old, new)): name.write_text(text)
        done = subprocess.run(["git", "merge-file", "-p", *map(str, names)], capture_output=True, text=True)
    return done.stdout, done.returncode != 0

def main():
    parser = argparse.ArgumentParser(); parser.add_argument("version"); parser.add_argument("--write", action="store_true")
    options = parser.parse_args(); new = commit_of(options.version)
    manifest = MANIFEST.read_text(); old = first(rf'"{ZED}", rev = "([0-9a-f]{{40}})"', manifest, "the commit of Zed")
    if new == old: return print("GrandMath is at this commit already")
    theirs = zed(new, "Cargo.toml"); old_gpui = first(rf'"{GPUI}", rev = "([0-9a-f]{{40}})"', manifest, "our commit of GPUI")
    new_gpui = first(rf'^gpui = .*"{GPUI}".*rev = "([0-9a-f]{{40}})"', theirs, "Zed's commit of GPUI")
    print(f"Zed   {old} to {new}\nGPUI  {old_gpui} to {new_gpui}")
    changed, by_hand = {}, []

    def moved(text): return text.replace(old, new).replace(old_gpui, new_gpui)
    manifest = moved(manifest); ours, upstream = table(manifest), table(theirs)
    for name, line in ours.items():
        if name not in upstream: by_hand.append(f"Zed no longer patches {name}; remove it from desktop/Cargo.toml")
        elif upstream[name] != line: print(f"patch {upstream[name]}"); manifest = manifest.replace(line, upstream[name])
    changed[MANIFEST] = manifest

    numbers = [first(r'^version = "([^"]+)"', zed(commit, "crates/zed/Cargo.toml"), "the version of Zed") for commit in (old, new)]
    rust = [first(r'^channel = "([^"]+)"', text, "the Rust version") for text in (TOOLCHAIN.read_text(), zed(new, "rust-toolchain.toml"))]
    if rust[0] != rust[1]: print(f"Rust  {rust[0]} to {rust[1]}"); by_hand.append(f"name Rust {rust[1]} in CLAUDE.md")
    changed[TOOLCHAIN] = TOOLCHAIN.read_text().replace(rust[0], rust[1])
    specs = moved(SPECS.read_text()).replace(f"| Zed | {numbers[0]}, commit", f"| Zed | {numbers[1]}, commit")
    changed[SPECS] = specs.replace(f"| Rust | {rust[0]}, as in Zed's", f"| Rust | {rust[1]}, as in Zed's")

    for copy in sorted(path for path in COPIES.rglob("*") if path.is_file() and path.parent != COPIES):
        name = copy.relative_to(COPIES)
        if copy.name == "Cargo.toml":
            # Ours names versions, Zed's inherits them from a workspace that we do not have.
            changed[copy] = moved(copy.read_text())
            if zed(old, f"crates/{name}") != zed(new, f"crates/{name}"): by_hand.append(f"Zed changed crates/{name}; compare it with our copy")
            continue
        if copy.suffix != ".rs": continue
        text, conflict = merged(copy.read_text(), zed(old, f"crates/{name}"), zed(new, f"crates/{name}"))
        changed[copy] = moved(text)
        if conflict: by_hand.append(f"solve the conflict in desktop/patches/zed/{name}")

    for path, text in changed.items():
        if path.read_text() != text:
            print("changes" if options.write else "would change", path.relative_to(ROOT))
            if options.write: path.write_text(text)
    for thing in by_hand: print("by hand:", thing)
    print("Next: cd desktop && cargo build, then the checks in CLAUDE.md, then a pull request.")

if __name__ == "__main__": main()

#!/usr/bin/env python3
"""Measure how often upstream Zed touches the files an in-tree fork would edit.

usage: python3 -I zed_churn.py <zed-checkout-with-history>
Compares two strategies: in-tree edits (rebrand + trim inside crates/zed etc.)
versus an overlay that owns its own binary crate and edits nothing upstream.
"""
import subprocess, sys, collections
repo = sys.argv[1]
out = subprocess.run(["git","-C",repo,"log","--no-merges","--format=@%H %cs","--name-only"],capture_output=True,text=True,check=True).stdout
commits = []
for l in out.splitlines():
    if l.startswith("@"): commits.append((l.split()[1], set()))
    elif l: commits[-1][1].add(l)
commits = commits[:-1]  # oldest commit of a shallow clone lists the whole tree
N = len(commits)
INTREE = ["crates/zed/src/main.rs","crates/zed/src/zed.rs","crates/zed/Cargo.toml","Cargo.toml","Cargo.lock",
  "crates/release_channel/src/lib.rs","crates/zed/src/zed/app_menus.rs","crates/title_bar/src/title_bar.rs","crates/paths/src/paths.rs"]
print(f"commits={N} from {commits[-1][1] and commits[-1][0][:8]} dates {out.split(chr(10),1)[0].split()[1]}")
c = collections.Counter(f for _, fs in commits for f in fs)
for f in INTREE: print(f"{c[f]:5d} {f}")
src = [f for f in INTREE if f != "Cargo.lock"]
hit = sum(1 for _, fs in commits if fs & set(src))
print(f"commits touching any in-tree edit site (lockfile excluded): {hit} = {hit/N:.3%}")

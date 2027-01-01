#!/usr/bin/env python3
"""Compute dependency closures over a Zed checkout (workspace crates only).

usage: python3 -I zed_closure.py <zed-checkout>
Edges are normal + build dependencies (dev-dependencies excluded); optional
dependencies are included, so the closure is an upper bound.
"""
import sys, tomllib, pathlib
root = pathlib.Path(sys.argv[1])
ROOTS = ("workspace editor project lsp language languages language_extension extension_host theme_settings "
  "settings_ui project_panel terminal_view file_finder command_palette search diagnostics "
  "git_ui markdown_preview agent_ui language_models vim").split()
dirs = {}
for m in root.glob("crates/*/Cargo.toml"):
    d = tomllib.loads(m.read_text()); dirs[d["package"]["name"]] = (m.parent, d)
G = {}
for n, (p, d) in dirs.items():
    e = set()
    tabs = [d] + list(d.get("target", {}).values())
    for t in tabs:
        for k in ("dependencies", "build-dependencies"):
            e |= {(v.get("package", x) if isinstance(v, dict) else x) for x, v in t.get(k, {}).items()}
    G[n] = {x for x in e if x in dirs}
def loc(n): return sum(sum(1 for _ in f.open(errors="ignore")) for f in dirs[n][0].rglob("*.rs"))
L = {n: loc(n) for n in G}
def closure(rs):
    seen, st = set(), list(rs)
    while st:
        n = st.pop()
        if n not in seen: seen.add(n); st += G[n]
    return seen
def show(label, c): print(f"{label:34s} crates={len(c):4d} loc={sum(L[x] for x in c):9d}")
if __name__ == "__main__":
    print(f"V={len(G)} E={sum(map(len, G.values()))}")
    show("all workspace", set(G)); show("closure(zed)", closure(["zed"]))
    K = closure(ROOTS); show("closure(GrandMath roots)", K)
    show("closure without agent/git/vim", closure([r for r in ROOTS if r not in ("agent_ui","git_ui","vim","language_models")]))
    print("dropped from zed closure:", " ".join(sorted(closure(["zed"]) - K)))
    for r in ROOTS:
        print(f"  root {r:20s} |closure|={len(closure([r])):4d} marginal={len(K - closure([x for x in ROOTS if x != r])):3d}")

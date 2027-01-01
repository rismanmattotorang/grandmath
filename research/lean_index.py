#!/usr/bin/env python3
"""Tier-S index: stream a repository tarball and measure its Lean import graph.

usage: curl -sSL <codeload tar.gz> | python3 -I lean_index.py <out.json> [subdir]
Nothing is written to disk except the summary. Comments are not stripped, so
declaration counts are lexical estimates; imports are exact because Lean only
allows them in the header.
"""
import sys, tarfile, re, json, collections
out, sub = sys.argv[1], (sys.argv[2] + "/" if len(sys.argv) > 2 else "")
TOK = re.compile(rb"\s+|--[^\n]*|(?:public\s+|private\s+)?(?:meta\s+)?import\s+(?:all\s+)?(\S+)|(?:module|prelude)\b")
NEST = re.compile(rb"/-|-/")
def imports(b):
    """Parse the module header: nested comments, line comments, then imports only."""
    i, r = 3 if b.startswith(b"\xef\xbb\xbf") else 0, []
    while i < len(b):
        if b.startswith(b"/-", i):
            d = 0
            while True:
                m = NEST.search(b, i)
                if not m: return r
                d += 1 if m.group() == b"/-" else -1; i = m.end()
                if d == 0: break
            continue
        m = TOK.match(b, i)
        if not m or m.end() == i: return r
        if m.group(1): r.append(m.group(1))
        i = m.end()
    return r
DECL = re.compile(rb"^(?:@\[[^\]]*\]\s*)?(?:(?:private|protected|public|noncomputable|unsafe|partial)\s+)*(theorem|lemma|def|abbrev|structure|class|inductive|instance|axiom)\b", re.M)
imp, kinds, size, lines = {}, collections.Counter(), 0, 0
with tarfile.open(fileobj=sys.stdin.buffer, mode="r|gz") as t:
    for m in t:
        p = m.name.split("/", 1)[-1]
        if not (m.isfile() and p.endswith(".lean") and p.startswith(sub)): continue
        b = t.extractfile(m).read(); size += len(b); lines += b.count(b"\n")
        imp[p[len(sub):-5].replace("/", ".")] = imports(b)
        kinds.update(k.decode() for k in DECL.findall(b))
G = {k: [x for x in {y.decode(errors="replace").replace("«","").replace("»","") for y in v} if x in imp] for k, v in imp.items()}
rev = collections.defaultdict(list); indeg = {k: len(v) for k, v in G.items()}
for k, v in G.items():
    for x in v: rev[x].append(k)
layer, q = {k: 0 for k in G if not indeg[k]}, [k for k in G if not indeg[k]]
for k in q:
    for r in rev[k]:
        indeg[r] -= 1; layer[r] = max(layer.get(r, 0), layer[k] + 1)
        if not indeg[r]: q.append(r)
w = collections.Counter(layer[k] for k in q)
s = dict(modules=len(G), edges=sum(map(len, G.values())), bytes=size, lines=lines, decls=dict(kinds), acyclic=len(q) == len(G),
  depth=max(layer.values()) + 1, max_layer_width=max(w.values()), max_fan_in=max((len(v) for v in rev.values()), default=0), max_fan_out=max(map(len, G.values())))
json.dump(s, open(out, "w"), indent=1); print(json.dumps(s))

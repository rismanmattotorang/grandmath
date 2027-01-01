#!/usr/bin/env python3
"""Reference checker and evaluator for GrandMath scenes, standard library only.

usage: check_scene.py <scene.json> [tick ...]
Checks the rules a JSON Schema cannot express, then prints the evaluated properties at
each tick. Both renderers must reproduce these values exactly.
"""
import json, sys

def ease(kind, p):
    """Map progress p in 0..1000 to eased progress in 0..1000, integers only."""
    if kind == "hold": return 0
    if kind == "linear": return p
    return p * p * (3000 - 2 * p) // 1_000_000

def value(keys, t):
    if t <= keys[0]["t"]: return keys[0]["v"]
    for a, b in zip(keys, keys[1:]):
        if t < b["t"]:
            e = ease(a.get("ease", "smooth"), (t - a["t"]) * 1000 // (b["t"] - a["t"]))
            return (a["v"] * (1000 - e) + b["v"] * e) // 1000
    return keys[-1]["v"]

# Tweened values stay between their keys (theorem lerp_bounds), so checking the keys is enough.
RANGES = dict.fromkeys(("opacity", "draw"), (0, 1000)) | dict.fromkeys(("w", "h", "r", "strokeWidth"), (0, 2**31 - 1))

def outside(prop, v):
    low, high = RANGES.get(prop, (v, v))
    return not low <= v <= high

def check(s):
    err, ids = [], [n["id"] for n in s["nodes"]]
    if s["format"] != "grandmath.scene" or s["version"] != 1: err.append("unknown format or version")
    if len(ids) != len(set(ids)): err.append("duplicate node id")
    parent = {n["id"]: n.get("parent") for n in s["nodes"]}
    for n in s["nodes"]:
        for k in ("parent", "from", "to"):
            if n.get(k) is not None and n[k] not in parent: err.append(f"{n['id']}.{k}: no node {n[k]}")
        seen, p = set(), n["id"]
        while p in parent and p not in seen: seen.add(p); p = parent[p]
        if p in seen: err.append(f"{n['id']}: parent cycle")
        err += [f"{n['id']}.{k}: {n[k]} is out of range" for k in RANGES if k in n and outside(k, n[k])]
    pairs = [(k["node"], k["prop"]) for k in s["tracks"]]
    if len(pairs) != len(set(pairs)): err.append("two tracks animate the same property")
    for k in s["tracks"]:
        ts = [x["t"] for x in k["keys"]]
        if k["node"] not in parent: err.append(f"track: no node {k['node']}")
        if any(a >= b for a, b in zip(ts, ts[1:])): err.append(f"track {k['node']}.{k['prop']}: keys not increasing")
        err += [f"track {k['node']}.{k['prop']}: {x['v']} is out of range" for x in k["keys"] if outside(k["prop"], x["v"])]
        if ts[-1] > s["duration"]: err.append(f"track {k['node']}.{k['prop']}: key after the end")
    st = [x["t"] for x in s["steps"]]
    if st[0] != 0 or any(a >= b for a, b in zip(st, st[1:])) or st[-1] > s["duration"]: err.append("steps must start at 0 and increase")
    if s["source"]["status"] != "illustration" and "declaration" not in s["source"]: err.append("a checked or claimed status needs a declaration")
    return err

def main():
    s = json.load(open(sys.argv[1])); err = check(s)
    for e in err: print("error:", e)
    if err: sys.exit(1)
    print(f"ok: {s['id']} nodes={len(s['nodes'])} tracks={len(s['tracks'])} steps={len(s['steps'])}")
    for t in map(int, sys.argv[2:]):
        print(json.dumps({"t": t, "values": {f"{k['node']}.{k['prop']}": value(k["keys"], t) for k in s["tracks"]}}, separators=(",", ":")))

if __name__ == "__main__": main()

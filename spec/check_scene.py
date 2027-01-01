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

def check_data(n):
    """What a schema cannot say about `data`."""
    kind, d, err = n["kind"], n.get("data"), []
    if kind == "code":
        err += [f"data.highlight[{i}]" for i, (a, b) in enumerate((d or {}).get("highlight", [])) if a > b]
    elif kind == "graph":
        ids = [v["id"] for v in d["vertices"]]
        err += [f"data.vertices[{i}].id" for i, v in enumerate(ids) if v in ids[:i]]
        err += [f"data.edges[{i}].{k}" for i, e in enumerate(d["edges"]) for k in ("from", "to") if e[k] not in ids]
    elif kind == "matrix":
        err += [f"data.rows[{i}]" for i, row in enumerate(d["rows"]) if len(row) != len(d["rows"][0])]
    elif kind == "chart":
        for k in ("x", "y"):
            low, high = d[k]["min"], d[k]["max"]
            if low >= high: err.append(f"data.{k}.max")
            err += [f"data.{k}.ticks[{i}].at" for i, t in enumerate(d[k].get("ticks", [])) if not low <= t["at"] <= high]
        for i, series in enumerate(d["series"]):
            before = None
            for j, p in enumerate(series["points"]):
                inside = len(p) == (3 if d["type"] == "heatmap" else 2) and all(d[k]["min"] <= v <= d[k]["max"] for k, v in zip("xy", p))
                if not inside or (d["type"] in ("line", "bar") and before is not None and before >= p[0]): err.append(f"data.series[{i}].points[{j}]")
                if inside: before = p[0]
    elif kind == "surface3d":
        if len(d) != 1: err.append("data")
        elif "grid" in d: err += [f"data.grid[{i}]" for i, row in enumerate(d["grid"]) if len(row) != len(d["grid"][0])]
        else: err += [f"data.mesh.triangles[{i}]" for i, t in enumerate(d["mesh"]["triangles"]) if max(t) >= len(d["mesh"]["vertices"])]
    return err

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
        err += [f"{n['id']}.{path}: not allowed here" for path in check_data(n)]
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

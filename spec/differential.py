#!/usr/bin/env python3
"""Compare the Rust evaluator with the reference on random scenes (GM-SCENE-1).

usage: differential.py <grandmath-cli> [scenes] [seed]
Writes random valid scenes, including values at the limits of the format, and fails on the
first scene where the two evaluators print different bytes.
"""
import json, pathlib, random, subprocess, sys, tempfile

from check_scene import RANGES

PROPS = ["x", "y", "w", "h", "r", "rotate", "scale", "opacity", "draw", "strokeWidth"]
LOW, HIGH = -2**31, 2**31 - 1

def scene(rng, number):
    duration = rng.choice([1, 7, 1000, 60_000, HIGH])
    def value(prop):
        low, high = RANGES.get(prop, (LOW, HIGH))
        return rng.choice([low, high, max(low, -1), 0, 1, rng.randint(low, high), rng.randint(max(low, -1000), 1000)])
    def key(prop, t):
        k = {"t": t, "v": value(prop)}
        ease = rng.choice([None, "hold", "linear", "smooth"])
        return k | ({"ease": ease} if ease else {})
    nodes = [{"id": f"n{i}", "kind": "rect"} for i in range(6)]
    tracks = [{"node": n["id"], "prop": p, "keys": [key(p, t) for t in sorted({rng.randint(0, duration) for _ in range(rng.randint(1, 6))})]}
              for n in nodes for p in PROPS]
    times = sorted({k["t"] for track in tracks for k in track["keys"]})
    near = [t + d for t in rng.sample(times, min(12, len(times))) for d in (-1, 0, 1) if 0 <= t + d <= duration]
    ticks = near + [0, duration] + [rng.randint(0, duration) for _ in range(20)]
    return {"format": "grandmath.scene", "version": 1, "id": f"random-{number}", "title": "Random", "canvas": {"w": 1, "h": 1},
            "duration": duration, "source": {"origin": "hand", "status": "illustration"}, "nodes": nodes, "tracks": tracks,
            "steps": [{"t": 0, "title": "Start"}]}, [str(t) for t in ticks]

def output(*command):
    return subprocess.run(command, check=True, capture_output=True).stdout

def main():
    cli = str(pathlib.Path(sys.argv[1]).resolve())
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 100
    seed = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    reference = str(pathlib.Path(__file__).with_name("check_scene.py"))
    rng, compared = random.Random(seed), 0
    with tempfile.TemporaryDirectory() as folder:
        file = pathlib.Path(folder, "random.scene.json")
        for number in range(count):
            document, ticks = scene(rng, number)
            file.write_text(json.dumps(document))
            expected = output(sys.executable, reference, str(file), *ticks)
            found = output(cli, "scene", "check", str(file)) + output(cli, "scene", "eval", str(file), *ticks)
            if expected != found:
                kept = pathlib.Path("differential-failure.scene.json"); kept.write_text(file.read_text())
                sys.exit(f"scene {number} of seed {seed} differs; kept in {kept}")
            compared += len(document["tracks"]) * len(ticks)
    print(f"ok: {count} scenes, {compared} values equal, seed {seed}")

if __name__ == "__main__": main()

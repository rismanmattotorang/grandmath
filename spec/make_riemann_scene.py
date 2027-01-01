#!/usr/bin/env python3
"""Writes spec/examples/riemann-squeeze.scene.json. Needs mpmath.

usage: make_riemann_scene.py <out.json>
The zeros and the prime curve are computed here. The zero off the line is made up, and the
rust wave is the term that the explicit formula gives to such a zero. The two bounds in
the second half are a picture of `star_inequality`, without a scale.
"""
import json, math, sys
import mpmath

REPO = "https://github.com/leanprover-community/riemann-hypothesis"
REV = "cd181234705059a5719c24808d66945e79a23cab"
LEFT, RIGHT, TOP, BOTTOM = 60_000, 340_000, 50_000, 490_000     # the critical strip
HEIGHT = 50                                                     # imaginary part at the top
BETA, GAMMA = 0.8, 28.0                                         # the supposed zero
P_LEFT, P_RIGHT, P_MIDDLE, P_UNIT = 450_000, 960_000, 250_000, 36_000   # the prime panel
LOW, HIGH, POINTS = 10, 1_000_000, 400

nodes, tracks = [], []

def node(id, kind, show=None, hide=None, **fields):
    """Adds a node that fades in at `show` and out at `hide`."""
    nodes.append({"id": id, "kind": kind, **fields} | ({"opacity": 0} if show is not None else {}))
    if show is None: return
    keys = [{"t": show, "v": 0}, {"t": show + 500, "v": 1000, "ease": "smooth"}]
    if hide is not None: keys += [{"t": hide, "v": 1000, "ease": "hold"}, {"t": hide + 500, "v": 0, "ease": "smooth"}]
    tracks.append({"node": id, "prop": "opacity", "keys": keys})

def grow(id, prop, *keys):
    tracks.append({"node": id, "prop": prop, "keys": [{"t": t, "v": v, "ease": "smooth"} for t, v in keys]})

def strip(re, im): return {"x": round(LEFT + (RIGHT - LEFT) * re), "y": round(BOTTOM - (BOTTOM - TOP) * im / HEIGHT)}

def prime_curve():
    """(psi(x) - x) / sqrt(x) at points evenly spaced in log x, by a sieve."""
    jump = [0.0] * (HIGH + 1); composite = bytearray(HIGH + 1)
    for p in range(2, HIGH + 1):
        if composite[p]: continue
        composite[p * p::p] = b"\1" * len(range(p * p, HIGH + 1, p))
        power = p
        while power <= HIGH: jump[power] = math.log(p); power *= p
    psi, total = [0.0] * (HIGH + 1), 0.0
    for n in range(1, HIGH + 1): total += jump[n]; psi[n] = total
    return lambda x: (psi[int(x)] - x) / math.sqrt(x)

def false_wave(x):
    """-2 Re(x^rho / rho) / sqrt(x), the share of rho and its conjugate."""
    return (-2 * complex(x) ** complex(BETA, GAMMA) / complex(BETA, GAMMA)).real / math.sqrt(x)

def curve(value):
    points = []
    for i in range(POINTS + 1):
        x = min(HIGH, LOW * (HIGH / LOW) ** (i / POINTS))
        points.append([round((P_RIGHT - P_LEFT) * i / POINTS), round(-P_UNIT * value(x))])
    return points

def main():
    line = (LEFT + RIGHT) // 2
    # The strip stays on the left for the whole scene.
    node("strip", "rect", x=LEFT, y=TOP, w=RIGHT - LEFT, h=BOTTOM - TOP, fill="none", stroke="muted", strokeWidth=2000, alt="The critical strip, real part from 0 to 1")
    node("line", "path", x=line, y=BOTTOM, points=[[0, 0], [0, TOP - BOTTOM]], stroke="teal", strokeWidth=3000, draw=0, alt="The critical line, real part one half")
    grow("line", "draw", (300, 0), (1200, 1000))
    for name, x, tex in (("zero", LEFT, "0"), ("half", line, r"\frac{1}{2}"), ("one", RIGHT, "1")):
        node(f"mark-{name}", "math", x=x - 6_000, y=BOTTOM + 12_000, text=tex, size=20_000, fill="muted")
    for n in range(1, 11):
        zero = mpmath.zetazero(n)
        node(f"zero{n}", "circle", 1200 + 200 * n, **strip(0.5, float(zero.imag)), r=5_000, fill="accent", stroke="ink", strokeWidth=1500, alt=f"Zero {n}, height {float(zero.imag):.2f}")

    # Suppose one is off the line. The functional equation mirrors it.
    for id, re in (("false", BETA), ("mirror", 1 - BETA)):
        node(id, "circle", 5_000, 27_000, **strip(re, GAMMA), r=7_000, fill="rust", stroke="ink", strokeWidth=1500, alt="A supposed zero off the line")

    # What it would do to the primes.
    node("axis", "path", 9_000, 15_500, x=P_LEFT, y=P_MIDDLE, points=[[0, 0], [P_RIGHT - P_LEFT, 0]], stroke="muted", strokeWidth=1500)
    node("primes", "path", 9_000, 15_500, x=P_LEFT, y=P_MIDDLE, points=curve(prime_curve()), stroke="teal", strokeWidth=2000, draw=0, alt="The error in counting primes, from 10 to a million, divided by the square root")
    grow("primes", "draw", (9_200, 0), (11_500, 1000))
    node("wave", "path", 11_500, 15_500, x=P_LEFT, y=P_MIDDLE, points=curve(false_wave), stroke="rust", strokeWidth=2500, draw=0, alt="The wave that the supposed zero would add")
    grow("wave", "draw", (11_800, 0), (14_500, 1000))
    node("primes-label", "text", 9_000, 15_500, x=P_LEFT, y=440_000, text="Teal: the real error, up to a million", size=19_000, fill="ink")
    node("wave-label", "text", 11_500, 15_500, x=P_LEFT, y=468_000, text="Rust: what the supposed zero would add", size=19_000, fill="ink")

    # One volume, bounded twice. The bars are heights above the same floor.
    floor, main_height, error, drop = 430_000, 220_000, 30_000, 120_000
    node("lower", "rect", 16_000, 27_000, x=490_000, y=floor - main_height, w=150_000, h=main_height, fill="teal", stroke="ink", strokeWidth=2000, alt="The least the volume can be")
    node("upper", "rect", 18_000, 27_000, x=700_000, y=floor - main_height - error, w=150_000, h=main_height + error, fill="accent", stroke="ink", strokeWidth=2000, alt="The most the volume can be")
    grow("upper", "y", (20_500, floor - main_height - error), (22_500, floor - main_height - error + drop), (23_500, floor - main_height - error + drop), (25_500, floor - main_height))
    grow("upper", "h", (20_500, main_height + error), (22_500, main_height + error - drop), (23_500, main_height + error - drop), (25_500, main_height))
    node("level", "path", 16_500, 27_000, x=470_000, y=floor - main_height, points=[[0, 0], [400_000, 0]], stroke="ink", strokeWidth=2000)
    node("lower-label", "text", 16_000, 27_000, x=490_000, y=floor + 10_000, text="At least this", size=19_000, fill="ink")
    node("upper-label", "text", 18_000, 27_000, x=700_000, y=floor + 10_000, text="At most this", size=19_000, fill="ink")
    node("squeeze", "math", 18_500, 27_000, x=455_000, y=60_000, text=r"H-e\;\le\;\mathrm{volume}\;\le\;H-m\,R+e", size=27_000, fill="ink")

    # The end.
    node("bound", "math", 27_500, x=455_000, y=130_000, text=r"R(x)\;\le\;C\,x^{-1/2+\varepsilon}", size=32_000, fill="ink")
    node("statement", "math", 33_000, x=455_000, y=240_000, text=r"\zeta(s)=0,\ 0<\mathrm{Re}\,s<1\;\Rightarrow\;\mathrm{Re}\,s=\tfrac{1}{2}", size=27_000, fill="ink")

    def step(t, title, say, ask=None, path=None, declaration=None):
        out = {"t": t, "title": title, "say": say}
        if ask: out["ask"] = ask
        if path: out["anchor"] = {"path": path, "declaration": declaration}
        return out
    steps = [
        step(0, "Zeros on a line", "These are the first ten zeros of the zeta function with real part between 0 and 1. All ten have real part one half.", ask="Could there be one somewhere else?"),
        step(5_000, "Suppose one is off the line", "We invent a zero with real part 0.8. The functional equation gives it a mirror image at 0.2.", ask="What would it do to the primes?"),
        step(9_000, "It would shake the primes", "Each zero adds a wave to the count of primes. A zero off the line adds a wave that outgrows all the others. The proof follows this idea with a weighted sum over some of the primes.", path="src/New/Reduction/Zeros/Criterion.lean", declaration="New.LFunction_ne_zero_of_primeRemainder_le"),
        step(16_000, "Measure one volume twice", "The proof builds a lattice and bounds its volume from below and from above. The bars show logarithms, without a scale. The same large amount H is in both bounds. Primes enter the upper bound, because they divide the values of certain forms.", path="src/New/Reduction/ShortAndEnough.lean", declaration="span_short_integralRamified_eq_top"),
        step(20_500, "A large error cannot fit", "A large prime error R would push the upper bound below the lower one. That is impossible, so m times R is at most the small loss e.", path="src/New/Reduction/MainInequality.lean", declaration="star_inequality"),
        step(27_000, "Divide by m", "The number m is about the square root of x. Dividing by it leaves an error of about one over the square root of x, and that is where one half comes from. The supposed zero is gone.", path="src/New/Reduction/OneSidedBound.lean", declaration="eventually_primeRemainder_le_mul_rpow"),
        step(33_000, "What the code states", "The last theorem has Mathlib's own statement, RiemannHypothesis, which comes to this. These pictures show the idea of the proof. They do not prove it.", path="src/Main.lean", declaration="riemannHypothesis"),
    ]
    scene = {
        "format": "grandmath.scene", "version": 1, "id": "riemann-squeeze",
        "title": "The Riemann hypothesis, by squeezing a volume",
        "summary": "The idea of the 2026 proof by Levent Alpöge with Claude: a zero off the line would disturb the primes more than a lattice volume allows.",
        "profile": "core", "canvas": {"w": 1_000_000, "h": 560_000}, "duration": 36_000,
        "source": {"origin": "hand", "status": "claimed", "repo": REPO, "rev": REV, "module": "Main",
                   "declaration": "riemannHypothesis", "toolchain": "leanprover/lean4:v4.38.0-rc2"},
        "nodes": nodes, "tracks": tracks, "steps": steps,
    }
    with open(sys.argv[1], "w") as file: json.dump(scene, file, indent=1, ensure_ascii=False); file.write("\n")

main()

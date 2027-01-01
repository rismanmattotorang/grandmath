#!/usr/bin/env python3
"""Gate G2, the part with a window: a small library from the Atlas to a picture, and Lean's goals. Linux only.

usage: check_atlas.py <grandmath> [--pictures <folder>]
The Lean part runs when `lake` is on the search path, and must run when GRANDMATH_NEEDS_LEAN is set.
The rest of the gate, on the three real repositories, is in research/index_pilots.py.
"""
import argparse, json, os, pathlib, shutil, sys, tempfile, time
from check_lessons import App, open_topic

DOUBLE = """namespace Shelf

/-- Twice a number. -/
def double (n : Nat) : Nat := n + n

/-- Doubling is the same as multiplying by two. -/
theorem double_eq (n : Nat) : double n = 2 * n := by
  unfold double
  omega

end Shelf
"""
AREA = """import Shelf.Numbers.Double

namespace Shelf

/-- The border of a square. -/
def border (side : Nat) : Nat := double (double side)

theorem border_eq (side : Nat) : border side = 4 * side := by
  unfold border
  rw [double_eq, double_eq]
  omega

/-- Fibonacci's rabbits. -/
def rabbits : Nat → Nat
  | 0 => 0
  | 1 => 1
  | n + 2 => rabbits n + rabbits (n + 1)

end Shelf
"""

def shelf(folder):
    files = {"lean-toolchain": "leanprover/lean4:v4.34.1\n", "Shelf.lean": "import Shelf.Shapes.Area\n",
        "lakefile.toml": 'name = "shelf"\ndefaultTargets = ["Shelf"]\n[[lean_lib]]\nname = "Shelf"\n',
        "Shelf/Numbers/Double.lean": DOUBLE, "Shelf/Shapes/Area.lean": AREA}
    for name, text in files.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True); (folder / name).write_text(text)
    return files

def home_with(folder, home):
    home.mkdir(); settings = home / ".config/grandmath"; settings.mkdir(parents=True)
    (settings / "repos.toml").write_text(f'[[repo]]\nid = "shelf"\ntitle = "Small shelf"\nurl = ""\ntrack = "pinned"\nindex = []\nfolder = "{folder}"\n')
    return home

OLD, NEW = "1" * 40, "2" * 40
def updated_home(root):
    """A home with a library that was just updated, as the app leaves it after the download."""
    home = root / "updated"; home.mkdir(); settings = home / ".config/grandmath"; settings.mkdir(parents=True)
    (settings / "repos.toml").write_text(f'[[repo]]\nid = "shelf"\ntitle = "Small shelf"\nurl = "https://example.org/shelf.git"\nrev = "{NEW}"\ntrack = "main"\nlean_root = "."\nindex = []\n')
    store = home / ".local/share/grandmath/repositories"; copy = store / "shelf" / NEW; copy.mkdir(parents=True)
    (copy / "lakefile.toml").write_text('name = "shelf"\n'); (copy / "Shelf.lean").write_text("theorem area (n : Nat) : n ≤ n * n + 1 := by omega\n")
    (store / "shelf/current").write_text(NEW); (store / "shelf/checked").write_text("")
    changes = [{"name": "area", "kind": "changed", "before": "area (n : Nat) : n ≤ n * n", "after": "area (n : Nat) : n ≤ n * n + 1"},
        {"name": "border", "kind": "removed", "before": "border : 1 = 1", "after": None}, {"name": "corner", "kind": "added", "before": None, "after": "corner : 2 = 2"}]
    (store / "shelf.changes.json").write_text(json.dumps({"from": OLD, "to": NEW, "changes": changes}))
    return home

def check_changes(app):
    app.opened("the window opens with an updated library")
    app.do("mousemove", 150, 500); app.do("click", "--repeat", 30, 5); time.sleep(0.5); app.picture("updated")
    app.do("mousemove", 70, 655, "click", 1); app.expect("the assistant answered with", "what an update changed is shown without a key (A13)"); time.sleep(0.5); app.picture("changes")

def check_library(app):
    app.opened("the window opens")
    app.do("mousemove", 150, 500); app.do("click", "--repeat", 30, 5); time.sleep(0.5); app.picture("libraries")
    app.do("mousemove", 254, 632, "click", 1)
    app.expect("the library shelf is open", "the Atlas opens a library"); time.sleep(0.5)
    app.do("type", "border"); app.expect("the search found 2 names", "the search finds names"); app.picture("search")
    app.do("key", "Return"); app.expect("shelf.border is a scene with 3 steps", "enter animates the first name")
    app.expect("shelf.border stopped at", "it plays to the end"); app.picture("animate")
    app.do("mousemove", 264, 30, "click", 1); shown = app.expect(r"shows (\d+) boxes", "the map opens")
    if shown.group(1) == "0": sys.exit("the map is empty")
    time.sleep(0.5); app.picture("map")

def check_lean(app, folder):
    app.opened("the window opens with a Lean file")
    app.do("key", "Return")  # the learner trusts the folder
    app.expect("the lens shows 0 goals, answered: true", "Lean runs, and waits for the imports"); time.sleep(1); app.picture("ask")
    if (folder / ".lake/build").exists(): sys.exit("something was built before the learner agreed (GM-LEAN-3)")
    print("ok: nothing is built before the learner agrees")
    app.do("mousemove", 900, 500, "mousemove", 640, 198, "click", 1); app.do("key", "ctrl+Home"); app.do("key", *["Down"] * 8, "End")
    time.sleep(0.5)
    app.do("mousemove", 1016, 145, "click", 1); time.sleep(0.7); app.picture("build")
    app.do("key", "Return"); app.expect("the lens shows 1 goals, answered: true", "after the build the goal stands beside the proof", 60); time.sleep(0.5)
    app.picture("goal")
    app.do("mousemove", 640, 198, "click", 1); app.do("key", "ctrl+End"); app.do("key", *["Up"] * 4); time.sleep(1); app.picture("sample")
    app.do("mousemove", 1060, 123, "click", 1); app.do("type", "3"); app.do("key", "Return")
    app.expect("asks before it runs Shelf.rabbits", "it asks before it runs code"); time.sleep(0.4)
    app.do("key", "Return"); app.expect("shelf.rabbits called itself: 7 steps", "a recursion is run with the learner's own number", 30)
    app.expect("shelf.rabbits stopped at", "and its calls play", 40); app.picture("calls")
    app.do("mousemove", 500, 198, "click", 1); app.do("key", "ctrl+End"); app.do("type", "--", "-- \\alpha \\to "); app.do("key", "ctrl+s"); time.sleep(1); app.picture("symbols")
    started = time.monotonic()
    while not (written := (folder / "Shelf/Shapes/Area.lean").read_text()).rstrip().endswith("-- α →"):
        if time.monotonic() > started + 8: app.picture("symbols"); sys.exit(f"symbols were not written: {written[-40:]!r}\n{app.log()[-6000:]}")
        time.sleep(0.2)
    print(f"saved after {time.monotonic() - started:.1f} s")
    print("ok: \\alpha and \\to become symbols")

def check_exercise(app):
    app.opened("the window opens for an exercise"); open_topic(app)
    app.do("mousemove", 1120, 600); app.do("click", "--repeat", 30, 5); time.sleep(0.5)
    app.do("mousemove", 999, 713, "click", 1); app.expect("the exercise clock opens", "an exercise opens next to its lesson"); time.sleep(2)
    app.do("mousemove", 392, 541, "click", 1); app.expect("the exercise clock: NotYet", "sorry is not a proof", 30); time.sleep(0.5); app.picture("not-yet")
    app.do("mousemove", 780, 300, "click", 1); app.do("key", "ctrl+End", "Up", "End", "ctrl+shift+Left"); app.do("type", "omega"); time.sleep(0.5)
    app.do("mousemove", 392, 541, "click", 1); app.expect("the exercise clock: Solved", "Lean accepts the learner's own proof", 30); time.sleep(0.5); app.picture("solved")
    record = next(app.home.rglob("learning.json"), None)
    if not record or "clock" not in json.dumps(json.loads(record.read_text())): sys.exit("the answer was not kept (GM-LRN-3)")
    print("ok: the answer is kept")

def run(part, binary, home, pictures, *arguments):
    app = App(binary, home, pictures, arguments)
    try: part(app)
    finally: app.close()

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args(); binary = str(pathlib.Path(options.binary).resolve())
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as root:
        root = pathlib.Path(root); folder = root / "shelf"; files = shelf(folder)
        run(check_changes, binary, updated_home(root), options.pictures)
        run(check_library, binary, home_with(folder, root / "first"), options.pictures)
        found = {str(p.relative_to(folder)) for p in folder.rglob("*") if p.is_file()}
        if found != set(files): sys.exit(f"the learner's own folder was changed: {found ^ set(files)} (GM-REPO-4)")
        print("ok: the learner's own folder is as it was")
        if shutil.which("lake"):
            area = folder / "Shelf/Shapes/Area.lean"
            run(lambda app: check_lean(app, folder), binary, home_with(folder, root / "second"), options.pictures, str(folder), str(area))
            home = root / "third"; home.mkdir(); chains = home / ".elan/toolchains"; chains.mkdir(parents=True)
            (chains / "leanprover--lean4---v4.34.1").symlink_to(pathlib.Path(shutil.which("lake")).resolve().parent.parent)
            run(check_exercise, binary, home, options.pictures)
        elif "GRANDMATH_NEEDS_LEAN" in os.environ: sys.exit("lake is not on the search path")
        else: print("left out: Lean is not installed here")
    print("ok: every check of the Atlas and the Lens passed")

if __name__ == "__main__": main()

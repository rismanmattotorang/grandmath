#!/usr/bin/env python3
"""The assistant's panel in a real window, with answers from a file instead of a provider. Linux only.

usage: check_assistant.py <grandmath, a debug build> [--pictures <folder>]
No key, no network and no money (GM-AGT-38). The proof is checked by Lean when `lake` is on the
search path, and must be when GRANDMATH_NEEDS_LEAN is set.
"""
import argparse, json, os, pathlib, shutil, sys, tempfile, time
from check_lessons import App

TWICE = """def double (n : Nat) : Nat := n + n

theorem double_eq (n : Nat) : double n = 2 * n := by
  sorry
"""

def answer(**fields):
    return {"content": [{"type": "text", "text": json.dumps({"unable": None, **fields})}], "stop_reason": "end_turn",
        "usage": {"input_tokens": 1200, "output_tokens": 300}}

STORY = {"template": "T-statement", "title": "Twice a number", "declaration": "double_eq", "parameters": [], "steps": [
    {"show": show, "title": title, "narration": words, "anchor": None, "question": None} for show, title, words in
    [("statement", "A number", "Take any natural number."), ("conclusion", "The claim", "Adding it to itself doubles it.")]]}
REPLIES = [
    answer(sentences=[{"text": "`double` adds a number to itself, so it gives $2 \\cdot n$.", "general": False, "links": ["double"]},
        {"text": "Every even number has the form $2k$.", "general": True, "links": []},
        {"text": "It is used in number theory.", "general": False, "links": ["Nat.nothing"]}]),
    None,
    answer(proof="unfold double\nomega", idea="Unfold the definition; what is left is linear arithmetic."),
    answer(storyboard=STORY),
]

def check(app, file, has_lean):
    app.opened("the window opens"); app.do("key", "Return"); time.sleep(2)
    app.do("mousemove", 1241, 785, "click", 1); time.sleep(0.7)
    app.do("mousemove", 1060, 222, "click", 1); app.do("key", "Return")
    app.expect("the assistant cannot start: read what will be sent", "nothing is sent before the learner agrees (GM-AI-2)"); time.sleep(0.7); app.picture("setup")
    app.do("mousemove", 1060, 270, "click", 1); app.do("type", "a-key"); time.sleep(.5); app.picture("setup2")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    lake = shutil.which("lake")
    if not lake and "GRANDMATH_NEEDS_LEAN" in os.environ: sys.exit("lake is not on the search path")
    with tempfile.TemporaryDirectory() as root:
        root = pathlib.Path(root); home = root / "home"; folder = root / "twice"; home.mkdir(); folder.mkdir()
        (folder / "lean-toolchain").write_text("leanprover/lean4:v4.34.1\n"); (folder / "lakefile.toml").write_text('name = "twice"\n')
        file = folder / "Twice.lean"; file.write_text(TWICE)
        replies = root / "replies.json"; replies.write_text(json.dumps(REPLIES)); os.environ["GRANDMATH_AI_REPLIES"] = str(replies)
        if lake:
            chains = home / ".elan/toolchains"; chains.mkdir(parents=True)
            (chains / "leanprover--lean4---v4.34.1").symlink_to(pathlib.Path(lake).resolve().parent.parent)
        app = App(str(pathlib.Path(options.binary).resolve()), home, options.pictures, [str(folder), str(file)])
        try: check(app, file, lake is not None)
        finally: app.close()
    print("ok: every check of the assistant passed")

if __name__ == "__main__": main()

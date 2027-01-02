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
    answer(example="example : 2 + 2 = 4 := rfl", sentences=[{"text": "It adds a number to itself, so $2$ becomes $4$.", "general": False, "links": ["double"]}]),
    answer(example=None, sentences=[{"text": "Because `double` is defined as `n + n`, and $n + n = 2n$.", "general": False, "links": ["double_eq"]}]),
    answer(sentences=[{"text": "`double` adds a number to itself, so it gives $2 \\cdot n$.", "general": False, "links": ["double"]},
        {"text": "Every even number has the form $2k$.", "general": True, "links": []},
        {"text": "It is used in number theory.", "general": False, "links": ["Nat.nothing"]}]),
    None,
    answer(proof="unfold double\nomega", idea="Unfold the definition; what is left is linear arithmetic."),
    answer(storyboard=STORY),
    answer(storyboard={**STORY, "title": "Twice a number, slowly"}),
    answer(hint="What is $5 \\cdot 3$ on this clock?"),
    answer(has=[1], gap=None, question=None, says="You say why remainders may be taken first."),
]

def check(app, file, has_lean):
    app.opened("the window opens"); app.do("key", "Return"); time.sleep(2)
    app.do("mousemove", 1241, 785, "click", 1); time.sleep(0.7)
    app.do("mousemove", 1060, 222, "click", 1); app.do("type", "What does double do to 2?"); app.do("key", "Return")
    app.expect("the assistant cannot start: download a model", "Local AI is the default and asks for a model first (GM-LOC-1)"); time.sleep(3); app.picture("local")
    app.do("mousemove", 1060, 120, "click", 1); time.sleep(0.7); app.picture("setup")
    app.do("mousemove", 1060, 222, "click", 1); app.do("type", "a-key"); app.do("click", "--repeat", 30, 5); time.sleep(0.5); app.picture("accept")
    app.do("mousemove", 1110, 711, "click", 1); time.sleep(0.3)  # the replies below are those of a model
    app.do("mousemove", 995, 740, "click", 1)
    app.expect("the assistant is set up for claude", "the notice is accepted and the key kept (GM-AI-1)"); time.sleep(0.5); app.picture("form")
    app.do("mousemove", 1060, 222, "click", 1); app.do("key", "Return")  # the question is still there
    app.expect("the conversation has 1 questions", "an open question is answered (GM-AGT-41)", 40); time.sleep(0.7); app.picture("asked")
    app.do("type", "And why?"); app.do("key", "Return")
    app.expect("the conversation has 2 questions", "the next question goes on from it", 40); time.sleep(0.7); app.picture("talk")
    app.do("mousemove", 992, 427, "click", 1); app.expect("a new conversation", "the learner begins a new conversation"); time.sleep(0.3)
    app.do("mousemove", 1027, 62, "click", 1); time.sleep(0.3); app.do("key", "Return")
    app.expect("the assistant answered with", "a declaration is explained"); time.sleep(0.5); app.picture("explained")
    app.do("mousemove", 1060, 222, "click", 1); app.do("key", "Return"); time.sleep(1); app.picture("working")
    app.do("mousemove", 1251, 274, "click", 1); app.expect("the assistant ended", "a task can be stopped (GM-AGT-3)"); time.sleep(0.5); app.picture("stopped")
    if has_lean:
        app.do("mousemove", 450, 118, "click", 1); time.sleep(0.8); app.do("mousemove", 1207, 62, "click", 1); time.sleep(0.3); app.picture("finish")
        app.do("key", "Return"); app.expect("the assistant answered with", "Lean accepts a proof", 40); time.sleep(0.5); app.picture("proof")
        app.do("mousemove", 990, 481, "click", 1); app.expect("the learner took offer 0", "the learner puts the proof into the file (GM-AGT-8)"); time.sleep(0.3); app.picture("taken")
        app.do("mousemove", 600, 300, "click", 1, "key", "ctrl+s"); saved(file, "omega" , "the file has the proof")
        time.sleep(0.7); app.do("key", "ctrl+z"); time.sleep(0.3); app.do("key", "ctrl+s"); saved(file, "sorry", "one undo takes it back (GM-AGT-26)")
        app.do("mousemove", 450, 118, "click", 1); time.sleep(0.8)
        app.do("mousemove", 1127, 62, "click", 1, "type", "what it says"); app.do("key", "Return")
        app.expect("the assistant answered with", "a wish becomes an animation", 40); time.sleep(0.5); app.picture("story")
        app.do("mousemove", 1032, 352, "click", 1); time.sleep(0.3); app.do("type", "slower"); app.do("key", "Return")
        app.expect("the assistant answered with", "the learner asks for a change (GM-AGT-21)", 40); time.sleep(0.5); app.picture("changed")
        app.do("mousemove", 952, 352, "click", 1); app.expect("the learner took offer 0", "the animation plays beside the file"); time.sleep(1.5); app.picture("played")
        app.do("mousemove", 150, 560, "click", 1); app.expect("the path reciprocity is open", "the Atlas opens a path"); time.sleep(0.5)
        app.do("mousemove", 150, 186, "click", 1); app.expect("the lesson clock-arithmetic opens", "the path opens a topic"); time.sleep(1); app.picture("lesson")
        app.do("mousemove", 780, 700); app.do("click", "--repeat", 30, 5); time.sleep(0.5); app.picture("lesson-end")
        app.do("mousemove", 839, 713, "click", 1); app.expect("the tutor gives hint 1", "the tutor reads the attempt and gives a hint (GM-AGT-32)", 30); time.sleep(0.5); app.picture("hint")
        app.do("mousemove", 780, 700); app.do("click", "--repeat", 4, 4); time.sleep(0.5); app.picture("words")
        app.do("mousemove", 650, 658, "click", 1); time.sleep(0.3); app.do("type", "The remainder forgets full rounds"); time.sleep(0.4); app.picture("typed")
        app.do("mousemove", 685, 695, "click", 1); app.expect("the assistant has read the explanation", "an idea is explained back", 30); time.sleep(0.5); app.picture("feedback")

def saved(file, word, what):
    for _ in range(50):
        if word in file.read_text(): return print(f"ok: {what}")
        time.sleep(0.1)
    sys.exit(f"failed: {what}\n{file.read_text()}")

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

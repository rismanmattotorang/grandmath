#!/usr/bin/env python3
"""A real model of this computer answers in the window. Linux only, and not in CI, because it
needs a downloaded model and patience.

usage: GRANDMATH_MODELS=<folder with models> check_local.py <grandmath> [--pictures <folder>]
Get one with `grandmath-cli local get`. Without network access the result is the same (GM-LOC-2).
"""
import argparse, os, pathlib, sys, tempfile, time
from check_assistant import TWICE
from check_lessons import App

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if "GRANDMATH_MODELS" not in os.environ: sys.exit("name the folder of the models in GRANDMATH_MODELS")
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as root:
        root = pathlib.Path(root); home = root / "home"; folder = root / "twice"; home.mkdir(); folder.mkdir()
        file = folder / "Twice.lean"; file.write_text(TWICE)
        app = App(str(pathlib.Path(options.binary).resolve()), home, options.pictures, [str(folder), str(file)])
        try:
            app.opened("the window opens"); app.do("key", "Return"); time.sleep(2)
            app.do("mousemove", 1241, 785, "click", 1); time.sleep(0.7)
            app.do("mousemove", 1262, 26, "click", 1); time.sleep(4); app.picture("local-models")
            app.do("mousemove", 1060, 400); app.do("click", "--repeat", 30, 5); time.sleep(0.5); app.picture("local-models-end")
            app.do("click", "--repeat", 30, 4); time.sleep(0.3); app.do("mousemove", 1262, 26)
            app.do("mousemove", 1060, 400); app.do("click", "--repeat", 30, 5); time.sleep(0.3)
            app.do("mousemove", 985, 740, "click", 1); app.expect("the assistant is set up for local", "Local AI needs no key and no notice (GM-LOC-1)")
            time.sleep(1); app.do("mousemove", 1060, 222, "click", 1); app.do("key", "Return"); time.sleep(3); app.picture("local-working")
            app.expect("the assistant answered with", "a model of this computer explains a declaration", 400); time.sleep(0.5); app.picture("local-answer")
        finally: app.close()
    print("ok: every check of Local AI passed")

if __name__ == "__main__": main()

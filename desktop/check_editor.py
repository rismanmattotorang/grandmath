#!/usr/bin/env python3
"""Use the editor's parts around code in a real window: files, find, palette, terminal. Linux only.

usage: check_editor.py <grandmath> [--pictures <folder>]
Works by keyboard in a small folder and looks at what was written there, so a key that
does nothing fails the check (SPECS.md, 4.1). Needs Xvfb and xdotool.
"""
import argparse, pathlib, sys, tempfile, time
from check_lessons import App

LINES = ["one", "two", "three", "needle here", "five"]

def until(app, what, happened, seconds=15):
    end = time.monotonic() + seconds
    while not happened():
        if app.process.poll() is not None: sys.exit(f"{what}: GrandMath stopped")
        if time.monotonic() > end: app.picture("failed"); sys.exit(f"failed: {what}\n{app.log()[-2500:]}")
        time.sleep(0.1)
    print(f"ok: {what}")

def check(app, folder):
    second = folder / "notes/second.txt"
    def lines(): return second.read_text().splitlines()
    def press(*keys, wait=0.7): app.do("key", *keys); time.sleep(wait)
    def write(text, wait=0.7): app.do("type", text); time.sleep(wait)
    app.opened("the window opens with a folder"); press("Return")  # the learner trusts the folder
    press("ctrl+p"); write("second"); app.picture("go-to-file"); press("Return", wait=1)
    write("A"); press("ctrl+s"); until(app, "go to file opens a file by its name", lambda: lines()[0] == "Aone")
    press("ctrl+g"); write("3"); app.picture("go-to-line"); press("Return")
    write("B"); press("ctrl+s"); until(app, "go to line goes there", lambda: lines()[2] == "Bthree")
    press("ctrl+f"); write("needle"); app.picture("find"); press("Return"); press("Escape")
    write("C"); press("ctrl+s"); until(app, "find selects what it found", lambda: lines()[3] == "C here")
    press("ctrl+shift+f", wait=1); write("elsewhere"); press("Return", wait=1.5); app.picture("find-in-files")
    press("ctrl+shift+m", wait=1); app.picture("problems")
    press("ctrl+shift+e", wait=1); app.picture("files")
    press("ctrl+grave", wait=2); write("echo $((6*7)) > answer"); press("Return")
    until(app, "the terminal runs a command in the folder", lambda: (folder / "answer").exists() and (folder / "answer").read_text() == "42\n"); app.picture("terminal")
    press("ctrl+shift+p"); write("grandmath: toggle assistant"); app.picture("palette"); press("Escape")
    press("ctrl+shift+p"); write("open settings file"); press("Return", wait=1)
    until(app, "the palette runs a command, and the settings are a file", lambda: next(app.home.rglob("settings.json"), None)); app.picture("settings")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    # Zed fetches Prettier when a JSON file opens, and that may still be writing at the end.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as root:
        root = pathlib.Path(root); home, folder = root / "home", root / "work"; home.mkdir(); (folder / "notes").mkdir(parents=True)
        (folder / "first.txt").write_text("it is elsewhere\n"); (folder / "notes/second.txt").write_text("\n".join(LINES) + "\n")
        app = App(str(pathlib.Path(options.binary).resolve()), home, options.pictures, [str(folder)])
        try: check(app, folder)
        finally: app.close()
    print("ok: every check of the editor passed")

if __name__ == "__main__": main()

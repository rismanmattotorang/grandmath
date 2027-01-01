#!/usr/bin/env python3
"""Gate G1: play the lessons in a real window, with keys and the mouse. Linux only.

usage: check_lessons.py <grandmath> [--pictures <folder>]
Starts the app on its own display with an empty home folder and a stand-in for Lean's
source files. Reads what happened from the app's log. Needs Xvfb and xdotool.
"""
import argparse, os, pathlib, re, subprocess, sys, tempfile, time, urllib.request

GCD = ".elan/toolchains/leanprover--lean4---v4.34.1/src/lean/Init/Data/Nat/Gcd.lean"

# 2 gives sharp pictures for the documentation. Places stay those of a window of 1280 by 800.
SCALE = int(os.environ.get("GM_SCALE", "1"))

class App:
    def __init__(self, binary, home, pictures, arguments=()):
        self.home, self.pictures, self.seen, self.browse = home, pictures, 0, None
        reader, writer = os.pipe()
        self.display = subprocess.Popen(["Xvfb", "-displayfd", str(writer), "-screen", "0", f"{1280 * SCALE}x{800 * SCALE}x24"], pass_fds=[writer], stderr=subprocess.DEVNULL)
        os.close(writer)
        runtime = home / "runtime"; runtime.mkdir(mode=0o700)
        # Stands in for the browser and keeps the addresses that it should open.
        programs = home / "programs"; programs.mkdir()
        browser = programs / "xdg-open"; browser.write_text(f'#!/bin/sh\nprintf "%s\\n" "$1" >> "{home}/addresses"\n'); browser.chmod(0o755)
        self.environment = {k: v for k, v in os.environ.items() if not k.startswith("XDG_") and k != "WAYLAND_DISPLAY"} | {
            "HOME": str(home), "PATH": f"{programs}:{os.environ['PATH']}", "DISPLAY": ":" + os.read(reader, 16).decode().strip(),
            "XDG_RUNTIME_DIR": str(runtime), "ZED_LOG": os.environ.get("GM_LOG", "info,gm_panel=debug"), "GPUI_X11_SCALE_FACTOR": str(SCALE)}
        self.process = subprocess.Popen([binary, *arguments], env=self.environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def log(self):
        file = next(self.home.rglob("GrandMath.log"), None)
        return file.read_text(errors="replace") if file else ""

    def expect(self, pattern, what, seconds=20):
        """Waits for a new log line that matches, and returns the match."""
        end = time.monotonic() + seconds
        while time.monotonic() < end:
            if self.process.poll() is not None: sys.exit(f"{what}: GrandMath stopped with code {self.process.returncode}")
            if match := re.compile(pattern).search(self.log(), self.seen):
                self.seen = match.end(); print(f"ok: {what}"); return match
            time.sleep(0.05)
        sys.exit(f"failed: {what}\n{self.log()[-3000:]}")

    def opened(self, what):
        """Waits for the window and gives it the keyboard, which a window manager would do.
        Without that GPUI counts the window as inactive, and no pane learns that it is used."""
        self.expect("the first window is open", what); time.sleep(1)
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "."], env=self.environment, capture_output=True, text=True).stdout.split()
        self.do("windowfocus", "--sync", found[-1]); time.sleep(0.5)

    def do(self, *arguments):
        arguments = list(arguments)
        for at, word in enumerate(arguments):
            if word == "mousemove": arguments[at + 1:at + 3] = [int(place) * SCALE for place in arguments[at + 1:at + 3]]
        subprocess.run(["xdotool", *map(str, arguments)], env=self.environment, check=True)

    def picture(self, name):
        if self.pictures: subprocess.run(["import", "-window", "root", str(self.pictures / f"{name}.png")], env=self.environment, check=True)

    def close(self):
        self.process.terminate(); self.process.wait(10); self.display.terminate()

def check(app):
    app.opened("the window opens"); app.picture("start")
    app.do("mousemove", 790, 200, "click", 1)
    app.expect(r"euclid-gcd-48-18 stopped at 1999", "a click starts the lesson, and it waits at the question")
    app.picture("question")
    app.do("key", "space")
    app.expect(r"euclid-gcd-48-18 stopped at 11000", "space goes on, and it plays to the end")
    app.do("key", "Left"); app.expect(r"euclid-gcd-48-18 is at 9500", "the left arrow goes back to the start of the step")
    app.picture("end")
    # The timeline runs across the bottom of the picture; drag it from left to right.
    ticks = []
    app.do("mousemove", 500, timeline(app), "mousedown", 1)
    ticks.append(int(app.expect(r"euclid-gcd-48-18 is at (\d+)", "pressing on the timeline goes there").group(1)))
    for x in (600, 800, 1000):
        app.do("mousemove", x, timeline(app))
        ticks.append(int(app.expect(r"euclid-gcd-48-18 is at (\d+)", f"dragging the timeline to {x}").group(1)))
    app.do("mouseup", 1)
    if ticks != sorted(set(ticks)): sys.exit(f"the timeline did not follow the mouse: {ticks}")
    app.do("key", "Right"); app.do("key", "Right"); app.do("key", "Right")
    app.expect(r"euclid-gcd-48-18 is at 9500", "the right arrow goes to the last step")
    app.do("key", "Return"); app.expect(r"Gcd\.lean opened at line 5", "enter opens the Lean source at the definition")
    time.sleep(0.5); app.picture("source")
    app.do("mousemove", 150, 260, "click", 1)
    app.expect(r"riemann-squeeze stopped at 4999", "the Atlas plays the second lesson up to its question")
    for wait in (8999, 36000):
        app.do("key", "space"); app.expect(rf"riemann-squeeze stopped at {wait}", f"it plays on to {wait}", 40)
    app.picture("riemann")

def open_topic(app):
    """From a fresh start to the second topic of the first path, with its slider moved."""
    app.do("mousemove", 150, 560, "click", 1); app.expect("the path reciprocity is open", "the Atlas opens a path"); time.sleep(0.5); app.picture("path")
    app.do("mousemove", 150, 186, "click", 1); app.expect("the lesson clock-arithmetic opens", "the path opens a topic"); time.sleep(1); app.picture("topic")
    app.do("mousemove", 1046, 329, "mousedown", 1, "mousemove", 1150, 329)
    app.expect("clock-arithmetic follows its numbers", "the picture follows the slider"); app.do("mouseup", 1); app.picture("slider")

def check_path(app):
    app.opened("the window opens again")
    app.do("mousemove", 150, 18, "click", 1); app.do("key", "Tab"); time.sleep(0.3); app.picture("keyboard"); app.do("key", "Return")
    app.expect(r"euclid-gcd-48-18 stopped at 1999", "Tab reaches the first lesson in the Atlas, and Enter plays it")
    open_topic(app)
    app.do("mousemove", 937, 588, "click", 1); app.expect("the React stage shows clock-arithmetic", "a button opens the topic in the browser")
    addresses = app.home / "addresses"
    for _ in range(100):
        if addresses.exists(): break
        time.sleep(0.1)
    address = addresses.read_text().split()[0]
    if not re.fullmatch(r"http://127\.0\.0\.1:\d+/[0-9a-f]{32}/index\.html#clock", address): sys.exit(f"a wrong address opened: {address}")
    with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(address, timeout=10) as page:
        if "default-src 'none'" not in page.headers["Content-Security-Policy"] or b"<script" not in page.read(): sys.exit("Studio did not arrive")
    print("ok: Studio comes from the app, on this computer only")
    if app.browse: app.browse(address)

def timeline(app):
    """The timeline's height, found by its handle, the only round marigold mark below the picture."""
    if not hasattr(app, "height"):
        text = subprocess.run(["import", "-window", "root", "-crop", f"{870 * SCALE}x{240 * SCALE}+{390 * SCALE}+{500 * SCALE}", "-depth", "8", "txt:-"], env=app.environment, check=True, capture_output=True, text=True).stdout
        rows = [int(m.group(1)) for m in re.finditer(r"^\d+,(\d+): .*#FFB627", text, re.M)]
        if not rows: sys.exit("the timeline's handle is not on the screen")
        app.height = 500 + sorted(rows)[len(rows) // 2] // SCALE
    return app.height

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    for part in (check, check_path):
        with tempfile.TemporaryDirectory() as folder:
            home = pathlib.Path(folder)
            source = home / GCD; source.parent.mkdir(parents=True)
            source.write_text("prelude\n\n\n/-- The greatest common divisor. -/\ndef gcd (m n : Nat) : Nat :=\n  m\n")
            app = App(str(pathlib.Path(options.binary).resolve()), home, options.pictures)
            try: part(app)
            finally: app.close()
    print("ok: every lesson check passed")

if __name__ == "__main__": main()

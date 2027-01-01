#!/usr/bin/env python3
"""Opens GrandMath Studio on its own display, and looks at what it shows. Linux only.

usage: check_app.py <grandmath-studio> [--pictures <folder>]
Needs Xvfb and ImageMagick.
"""
import argparse, os, pathlib, re, subprocess, sys, tempfile, time

SCENE = pathlib.Path(__file__).resolve().parents[2] / "spec/examples/euclid-gcd.scene.json"
PLAY = "FFB627"  # Only the button and the handle of a stage are marigold.

def marigold(environment):
    text = subprocess.run(["import", "-window", "root", "-crop", "1200x800+0+0", "-depth", "8", "-format", "%c", "histogram:info:-"], env=environment, check=True, capture_output=True, text=True).stdout
    found = re.search(rf"(\d+):.*#{PLAY}", text)
    return int(found.group(1)) if found else 0, len(text.splitlines())

def look(binary, arguments, picture):
    reader, writer = os.pipe()
    display = subprocess.Popen(["Xvfb", "-displayfd", str(writer), "-screen", "0", "1280x800x24"], pass_fds=[writer], stderr=subprocess.DEVNULL)
    os.close(writer)
    with tempfile.TemporaryDirectory() as home:
        environment = {k: v for k, v in os.environ.items() if not k.startswith("XDG_") and k != "WAYLAND_DISPLAY"} | {"HOME": home, "DISPLAY": ":" + os.read(reader, 16).decode().strip()}
        app = subprocess.Popen([binary, *arguments], env=environment, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            end, last = time.monotonic() + 30, None
            while time.monotonic() < end:
                time.sleep(1)
                if app.poll() is not None: sys.exit(f"Studio stopped with code {app.returncode}")
                seen = marigold(environment)
                # Lessons have many colours from smooth letters; an empty window has a few.
                if seen == last and seen[1] > 40: break
                last = seen
            else: sys.exit("nothing was shown within 30 seconds")
            if picture: subprocess.run(["import", "-window", "root", str(picture)], env=environment, check=True)
            return seen[0]
        finally: app.terminate(); app.wait(10); display.terminate()

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    binary = str(pathlib.Path(options.binary).resolve())
    at = lambda name: options.pictures / name if options.pictures else None
    if look(binary, [], at("lessons.png")) > 1000: sys.exit("a stage is open, but nothing was asked for")
    print("ok: Studio shows the lessons")
    if look(binary, [str(SCENE)], at("scene.png")) < 1000: sys.exit("the scene of the command line is not open")
    print("ok: Studio opens the scene that it was started with")

if __name__ == "__main__": main()

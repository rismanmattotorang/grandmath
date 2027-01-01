#!/usr/bin/env python3
"""Gate G0: open GrandMath and check that the window, the panel and the data folder work.

usage: check_window.py <grandmath> [--picture <file>]
Starts the app with an empty home folder. Passes if the first window opens, the app is
still running a few seconds later, it keeps its data in its own folders, nothing is named
after Zed, and it asked for no web address (GM-SHELL-3, GM-SHELL-7). Web requests are seen
through a proxy setting, so a connection that ignores the proxy would be missed. On Linux
the script starts its own display with Xvfb. On Windows it uses --data-dir.
"""
import argparse, json, os, pathlib, platform, socket, subprocess, sys, tempfile, threading, time

OPENED = "the first window is open"

def find(home, name):
    return next((p for p in home.rglob(name) if p.is_file()), None)

def watch_requests():
    """A proxy that notes what it is asked for and refuses."""
    server, asked = socket.create_server(("127.0.0.1", 0)), []
    def serve():
        while True:
            connection, _ = server.accept()
            with connection:
                asked.append(connection.recv(2048).split(b"\r\n")[0].decode(errors="replace"))
                connection.sendall(b"HTTP/1.1 403 Forbidden\r\n\r\n")
    threading.Thread(target=serve, daemon=True).start()
    return f"http://127.0.0.1:{server.getsockname()[1]}", asked

def wait_for_window(app, home, seconds):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if app.poll() is not None: sys.exit(f"GrandMath stopped with code {app.returncode}")
        log = find(home, "GrandMath.log")
        if log and OPENED in log.read_text(errors="replace"): return
        time.sleep(0.2)
    sys.exit(f"no window after {seconds} seconds")

def take_picture(file, environment):
    grab = "Add-Type -A System.Drawing,System.Windows.Forms; $a=[Windows.Forms.Screen]::PrimaryScreen.Bounds; $b=New-Object Drawing.Bitmap $a.Width,$a.Height; [Drawing.Graphics]::FromImage($b).CopyFromScreen($a.Location,[Drawing.Point]::Empty,$a.Size); $b.Save($env:GRANDMATH_PICTURE)"
    if platform.system() == "Windows": environment = environment | {"GRANDMATH_PICTURE": file}
    command = ["powershell", "-NoProfile", "-Command", grab] if platform.system() == "Windows" else ["screencapture", "-x", file] if platform.system() == "Darwin" else ["import", "-window", "root", file]
    try: subprocess.run(command, env=environment, check=True, timeout=30)
    except (OSError, subprocess.SubprocessError) as error: print(f"no picture: {error}")

def check(binary, picture, home, environment):
    told = subprocess.run([binary, "--printenv"], env=environment | {"GRANDMATH_TOLD": "yes"}, capture_output=True, text=True, timeout=30).stdout
    if json.loads(told).get("GRANDMATH_TOLD") != "yes": sys.exit("the login shell cannot pass its settings on")
    proxy, asked = watch_requests()
    for name in ("http_proxy", "https_proxy", "all_proxy"): environment[name] = environment[name.upper()] = proxy
    for name in ("no_proxy", "NO_PROXY"): environment.pop(name, None)
    errors = home / "errors.txt"
    # Windows names the folders of a person itself, whatever the environment says.
    command = [binary, "--data-dir", str(home / "data")] if platform.system() == "Windows" else [binary]
    with open(errors, "w") as stream:
        app = subprocess.Popen(command, env=environment, stdout=stream, stderr=stream)
    try:
        started = time.monotonic()
        wait_for_window(app, home, 60)
        print(f"window open after {time.monotonic() - started:.1f} s")
        time.sleep(6)
        if app.poll() is not None: sys.exit(f"GrandMath stopped with code {app.returncode} after its window opened")
        if picture: take_picture(picture, environment)
    finally:
        if app.poll() is None: app.terminate()
        try: app.wait(10)
        except subprocess.TimeoutExpired: app.kill()
        for source in (find(home, "GrandMath.log"), errors):
            if source and (text := source.read_text(errors="replace").strip()): print(f"--- {source.name}\n{text[-4000:]}")
    if not find(home, "*.sqlite"): sys.exit("no database was written")
    strays = [str(p) for p in home.rglob("*") if p.name.lower().startswith("zed")]
    if strays: sys.exit(f"named after Zed: {strays}")
    if asked: sys.exit(f"asked for the web at start: {asked}")
    print("ok: window, own folders, no web requests")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("binary"); parser.add_argument("--picture")
    options = parser.parse_args()
    binary = str(pathlib.Path(options.binary).resolve())
    picture = options.picture and str(pathlib.Path(options.picture).resolve())
    display = None
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder:
        home = pathlib.Path(folder).resolve()
        environment = {k: v for k, v in os.environ.items() if not k.startswith("XDG_")} | {"HOME": folder}
        if platform.system() == "Linux":
            environment.pop("WAYLAND_DISPLAY", None)
            reader, writer = os.pipe()
            display = subprocess.Popen(["Xvfb", "-displayfd", str(writer), "-screen", "0", "1280x800x24"], pass_fds=[writer], stderr=subprocess.DEVNULL)
            os.close(writer)
            environment["DISPLAY"] = ":" + os.read(reader, 16).decode().strip()
            runtime = home / "runtime"; runtime.mkdir(mode=0o700); environment["XDG_RUNTIME_DIR"] = str(runtime)
        try: check(binary, picture, home, environment)
        finally:
            if display: display.terminate()

if __name__ == "__main__": main()

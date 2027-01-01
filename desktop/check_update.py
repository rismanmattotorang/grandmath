#!/usr/bin/env python3
"""Unpacks the Linux package, opens it in a real window and lets it update itself.

usage: check_update.py <GrandMath-….tar.gz> [--pictures <folder>]
A small server on this computer stands in for GitHub. Its first answer has a wrong checksum.
Needs what check_lessons.py needs.
"""
import argparse, hashlib, http.server, io, json, os, pathlib, re, signal, sys, tarfile, tempfile, threading, time

from check_lessons import App

def newer(package):
    """The same package with one more file, as the next version would have."""
    made = io.BytesIO()
    with tarfile.open(package) as old, tarfile.open(fileobj=made, mode="w:gz", compresslevel=1) as new:
        for member in old: new.addfile(member, old.extractfile(member) if member.isfile() else None)
        new.addfile(tarfile.TarInfo("GrandMath/of-the-next-version"))
    return made.getvalue()

class Releases(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        server = self.server; here = f"http://127.0.0.1:{server.server_port}"
        if self.path == "/package": body = server.package
        else:
            digest = hashlib.sha256(server.package if server.honest else b"something else").hexdigest()
            asset = {"name": server.name, "browser_download_url": f"{here}/package", "size": len(server.package), "digest": f"sha256:{digest}"}
            body = json.dumps({"tag_name": "v99.0.0", "html_url": f"{here}/notes", "assets": [asset]}).encode()
        self.send_response(200); self.send_header("content-length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def log_message(self, *_): pass

def running(program):
    """The processes of this installation."""
    found = []
    for entry in pathlib.Path("/proc").glob("[0-9]*"):
        try:
            if os.readlink(entry / "exe").removesuffix(" (deleted)") == str(program): found.append(int(entry.name))
        except OSError: pass
    return found

def check(app, server, folder):
    app.opened("the unpacked app opens")
    for _ in range(40): app.do("mousemove", 150, 500, "click", 5)
    time.sleep(0.5); app.picture("update-button")
    button = lambda: app.do("mousemove", 231, 745, "click", 1)
    button(); app.expect("GrandMath 99.0.0 is there", "the app finds the newer version when asked"); time.sleep(0.7); app.picture("update-question")
    if (folder / ".next-update").exists(): sys.exit("something was downloaded before the learner agreed")
    app.do("key", "Return"); app.expect("no update: The download is damaged", "a download with a wrong checksum is refused", 60)
    if sorted(p.name for p in folder.iterdir()) != ["bin", "grandmath-package", "share"]: sys.exit("the refused download left files")
    time.sleep(0.5); app.picture("update-refused")
    server.honest = True
    app.do("key", "Escape"); button(); app.expect("GrandMath 99.0.0 is there", "the learner tries again"); time.sleep(0.7)
    app.do("key", "Return"); app.expect("the update waits for a restart", "the download is unpacked and checked", 90); time.sleep(0.7); app.picture("update-ready")
    if (folder / "of-the-next-version").exists(): sys.exit("the files changed while the app runs")
    app.do("key", "Return")
    end = time.monotonic() + 60
    while time.monotonic() < end:
        new = [one for one in running(folder / "bin/grandmath") if one != app.process.pid]
        if app.process.poll() is not None and new and len(re.findall("the first window is open", app.log())) == 2: break
        time.sleep(0.2)
    else: sys.exit(f"the new version did not start\n{app.log()[-3000:]}")
    time.sleep(1); app.picture("update-done")
    names = sorted(p.name for p in folder.iterdir())
    if names != ["bin", "grandmath-package", "of-the-next-version", "share"]: sys.exit(f"wrong files after the update: {names}")
    print("ok: the new version is in place and runs, and nothing of the old one is left")

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("package", type=pathlib.Path); parser.add_argument("--pictures", type=pathlib.Path)
    options = parser.parse_args()
    if options.pictures: options.pictures.mkdir(parents=True, exist_ok=True)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Releases)
    server.package, server.name, server.honest = newer(options.package), options.package.name, False
    threading.Thread(target=server.serve_forever, daemon=True).start()
    os.environ["GRANDMATH_RELEASES"] = f"http://127.0.0.1:{server.server_port}/latest"
    os.environ["NO_PROXY"] = os.environ["no_proxy"] = "127.0.0.1"
    with tempfile.TemporaryDirectory() as home:
        home = pathlib.Path(home).resolve()
        with tarfile.open(options.package) as package: package.extractall(home, filter="data")
        folder = home / "GrandMath"
        app = App(str(folder / "bin/grandmath"), home, options.pictures)
        try: check(app, server, folder)
        finally:
            for one in running(folder / "bin/grandmath"):
                if one != app.process.pid: os.kill(one, signal.SIGTERM)
            app.close()
    print("ok: the update works")

if __name__ == "__main__": main()

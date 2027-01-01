#!/usr/bin/env python3
"""Reads the window the way a screen reader does, through the accessibility bus of Linux (GM-A11Y-4).

usage: dbus-run-session -- python3 check_screen_reader.py <grandmath>
Says what Orca would find in the Atlas and the stage, and presses a button through the bus.
Needs what check_lessons.py needs, at-spi2-core, python3-gi and gir1.2-atspi-2.0.
"""
import pathlib, subprocess, sys, tempfile, time

import gi
gi.require_version("Atspi", "2.0")
from gi.repository import Atspi, Gio, GLib

from check_lessons import App

def switch_on():
    """Apps offer their tree only while this says that someone listens."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    for name in ("IsEnabled", "ScreenReaderEnabled"):
        bus.call_sync("org.a11y.Bus", "/org/a11y/bus", "org.freedesktop.DBus.Properties", "Set",
                      GLib.Variant("(ssv)", ("org.a11y.Status", name, GLib.Variant("b", True))), None, 0, 5000)

def walk(node):
    if node is None: return
    yield node
    for at in range(node.get_child_count()): yield from walk(node.get_child_at_index(at))

def app_tree():
    desktop = Atspi.get_desktop(0)
    for at in range(desktop.get_child_count()):
        one = desktop.get_child_at_index(at)
        if one and "grandmath" in (one.get_name() or "").lower(): return one

def find(role, name, seconds=15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        try:
            for node in walk(app_tree()):
                if node.get_role_name() in role and name in (node.get_name() or ""): return node
        except GLib.Error: pass  # the picture changed while it was read
        time.sleep(0.3)
    seen = [f"{node.get_role_name()}: {node.get_name()}" for node in walk(app_tree())]
    sys.exit(f"no {role} with the name {name}. Found:\n" + "\n".join(seen[:80]))

def main():
    switch_on()
    with tempfile.TemporaryDirectory() as folder:
        app = App(str(pathlib.Path(sys.argv[1]).resolve()), pathlib.Path(folder), None)
        try:
            app.opened("the window opens")
            button, image = ("button", "push button"), ("image", "icon")
            find(button, "Euclid's algorithm as cutting squares. 5 steps, 11 s"); print("ok: a lesson in the Atlas has a name and its length")
            find(button, "Remove"); find(button, "Check for updates"); print("ok: the buttons of the Atlas have names")
            find(image, "A rectangle 48 wide and 18 high"); print("ok: the picture is described")
            find(("slider",), "Timeline"); print("ok: the timeline is a slider")
            find(button, "Step forward").get_action_iface().do_action(0)
            app.expect("euclid-gcd-48-18 is at 2000", "a screen reader presses Step forward")
            find(("status bar", "statusbar", "label", "status"), "Step 2 of 5"); print("ok: the new step is announced")
        finally: app.close()
    print("ok: a screen reader finds its way")

if __name__ == "__main__": main()

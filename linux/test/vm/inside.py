#!/usr/bin/env python3
"""Asked in the machine, in the user's own session, by cases.py: a word and its answer in JSON.
  focused        whether a field has the focus, by fcitx5's account, and what program's
  tray <words>   that line of the menu under fcitx5's icon in the desktop's own tray clicked
  learned        a sum for each file the engine keeps
  ask <JSON>     the settings program's own door (ask.rs)"""
import hashlib
import json
import os
import subprocess
import sys

from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def call(name, path, interface, method, args=None):
    return bus.call_sync(name, path, interface, method, args, None, 0, 5000).unpack()


def focused():
    said, = call("org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", "DebugInfo")
    return [line.strip() for line in said.splitlines() if "IC [" in line and "focus:1" in line]


def tray(words):
    items, = call("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", "org.freedesktop.DBus.Properties", "Get",
                  GLib.Variant("(ss)", ("org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")))
    for item in items:
        name = item.split("/")[0]
        try:
            # a line has what it is called and its number
            _, (_, _, lines) = call(name, "/MenuBar", "com.canonical.dbusmenu", "GetLayout",
                                    GLib.Variant("(iias)", (0, -1, [])))
        except GLib.Error:
            continue
        for number, has, _ in lines:
            if words in has.get("label", ""):
                call(name, "/MenuBar", "com.canonical.dbusmenu", "Event",
                     GLib.Variant("(isvu)", (number, "clicked", GLib.Variant("s", ""), 0)))
                return True
    return False


def learned():
    top, kept = os.path.expanduser("~/.local/share/youmo"), {}
    for folder, inside, names in os.walk(top):
        inside[:] = [d for d in inside if d != "packs"]
        for name in names:
            with open(f"{folder}/{name}", "rb") as file:
                kept[os.path.relpath(f"{folder}/{name}", top)] = hashlib.sha256(file.read()).hexdigest()
    return kept


def ask(what):
    return json.loads(subprocess.run(["/tests/ask"], input=what + "\n", capture_output=True, text=True, timeout=60).stdout)


print(json.dumps({"focused": focused, "tray": tray, "learned": learned, "ask": ask}[sys.argv[1]](*sys.argv[2:])))

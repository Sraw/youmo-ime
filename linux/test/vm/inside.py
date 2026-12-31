#!/usr/bin/env python3
"""Asked in the machine, in the user's own session, by cases.py: a word and its answer in JSON.
  focused        whether a field has the focus, by fcitx5's account, and what program's
  tray <words>   that line of the menu under fcitx5's icon in the desktop's own tray clicked
  learned        a sum for each file the engine keeps
  ask <JSON>     the settings program's own door (ask.rs)
  pack <file>    a text pack taken in there
  scale <n> <session>    GNOME's, or Cinnamon's, which has it from there"""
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


def pack(path):
    # what is read of it is let go with the program that read it
    with subprocess.Popen(["/tests/ask"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as one:
        def said(**what):
            one.stdin.write(json.dumps(what) + "\n")
            one.stdin.flush()
            return json.loads(one.stdout.readline())
        read = said(do="pack.file", file=path)
        return said(do="pack.use", token=read["token"]) if "token" in read else read


def scale(n, session):
    whose = "cinnamon.Muffin" if session == "cinnamon" else "gnome.Mutter"
    at = (f"org.{whose}.DisplayConfig", f"/org/{whose.replace('.', '/')}/DisplayConfig", f"org.{whose}.DisplayConfig")
    serial, ((about, modes, _),), _, _ = call(*at, "GetCurrentState")
    mode = next(m[0] for m in modes if m[6].get("is-current"))
    # 1: until the session ends
    call(*at, "ApplyMonitorsConfig", GLib.Variant("(uua(iiduba(ssa{sv}))a{sv})", (
        serial, 1, [(0, 0, float(n), 0, True, [(about[0], mode, {})])], {})))


ASKED = {"focused": focused, "tray": tray, "learned": learned, "ask": ask, "pack": pack, "scale": scale}
print(json.dumps(ASKED[sys.argv[1]](*sys.argv[2:])))

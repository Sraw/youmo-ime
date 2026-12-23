#!/usr/bin/env python3
"""A GNOME session without a screen or logind, fcitx5 in it: does the shell come up, does a program get typed in, what is drawn."""
import os
import shutil
import subprocess

from gi.repository import Gio, GLib

import field as f
from screen import ACTIVE, OUT, fields, look, run, settle, start, told

os.environ.update(XDG_RUNTIME_DIR="/tmp/run", XDG_SESSION_TYPE="wayland", XDG_CURRENT_DESKTOP="GNOME", LANG="C.UTF-8",
                  XDG_SESSION_DESKTOP="gnome", LIBGL_ALWAYS_SOFTWARE="1", GSETTINGS_BACKEND="keyfile",
                  WAYLAND_DISPLAY="wayland-9")
os.makedirs("/tmp/run", 0o700, exist_ok=True)
system = subprocess.Popen(["dbus-daemon", "--session", "--print-address", "--nofork"], stdout=subprocess.PIPE, text=True)
os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = system.stdout.readline().strip()
start(["python3", "-m", "dbusmock", "--system", "--template", "logind"], name="logind")
settle(2)
# before the shell, which finds it as IBus by a file in the configuration both have
fc = f.Fcitx(ACTIVE, tap=True)
os.environ["XDG_CONFIG_HOME"] = f"{fc.home}/config"
run("gsettings", "set", "org.gnome.desktop.interface", "enable-animations", "false")
KIMPANEL = "/usr/share/gnome-shell/extensions/kimpanel@kde.org"
if os.path.isdir("../extra/kimpanel"):
    shutil.copytree("../extra/kimpanel", KIMPANEL)
    with open(f"{KIMPANEL}/metadata.json.in") as said, open(f"{KIMPANEL}/metadata.json", "w") as meta:
        meta.write(said.read().replace("@localedir@", "/usr/share/locale"))
    run("glib-compile-schemas", f"{KIMPANEL}/schemas")
    run("gsettings", "set", "org.gnome.shell", "disable-extension-version-validation", "true")
    run("gsettings", "set", "org.gnome.shell", "enabled-extensions", "['kimpanel@kde.org']")
shell = start(["gnome-shell", "--headless", "--unsafe-mode", "--wayland", "--virtual-monitor", "1200x700",
               "--wayland-display", "wayland-9"])
bus = Gio.bus_get_sync(Gio.BusType.SESSION)


def owned(name):
    return bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "NameHasOwner",
                         GLib.Variant("(s)", (name,)), None, 0, 2000)[0]


look("the shell is up", f.wait(lambda: owned("org.gnome.Shell.Screenshot") or shell.poll() is not None, 60),
     shell.poll())
settle(4)


def ask(path, interface, method, args=None, name="org.gnome.Mutter.RemoteDesktop"):
    return bus.call_sync(name, path, interface, method, args, None, 0, 15000)


def shoot(name):
    ask("/org/gnome/Shell/Screenshot", "org.gnome.Shell.Screenshot", "Screenshot",
        GLib.Variant("(bbs)", (False, False, f"{OUT}/{name}.png")), "org.gnome.Shell.Screenshot")


session = ask("/org/gnome/Mutter/RemoteDesktop", "org.gnome.Mutter.RemoteDesktop", "CreateSession")[0]
ask(session, "org.gnome.Mutter.RemoteDesktop.Session", "Start")
KEYS = {"\n": 28, " ": 57, "\t": 15, "a": 30, "g": 34, "h": 35, "i": 23, "n": 49, "o": 24, "w": 17, "z": 44, "e": 18,
        "ESC": 1}


def key(text):
    for c in ([text] if text in KEYS else text):
        for down in (True, False):
            ask(session, "org.gnome.Mutter.RemoteDesktop.Session", "NotifyKeyboardKeycode",
                GLib.Variant("(ub)", (KEYS[c], down)))
            f.pump(0.03)
    settle(0.6)


shoot("gnome")
key("ESC")
fc.calls()
zenity = start(["zenity", "--entry", "--text=GTK 4"], name="zenity")
settle(4)
look("gtk4 told", told(fc))
look("gtk4 fields", fields(fc))
key("nihao")
shoot("gnome-typing")
key(" ")
key("\n")
settle(1)
look("gtk4 got", repr(open(f"{OUT}/zenity.out").read()), "exit", zenity.poll())
look("letters the engine had", sum(c.startswith("key") for c in fc.calls()))
open(f"{OUT}/fcitx.log", "w").write(fc.log())

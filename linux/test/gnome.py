#!/usr/bin/env python3
"""A GNOME session without a screen or logind, fcitx5 in it: does the shell come up, does a program get typed in, what is
drawn, and does the engine say so where nothing can be copied. `gnome.py settings`: is nothing learned of what is typed in
our own window, whose program GNOME does not name (WebKitGTK fetched first: webkit.sh)."""
import os
import shutil
import subprocess
import sys

from gi.repository import Gio, GLib

import field as f
from screen import ACTIVE, OUT, copied, fields, holds, look, run, settle, start, told, wrong

os.environ.update(XDG_RUNTIME_DIR="/tmp/run", XDG_SESSION_TYPE="wayland", XDG_CURRENT_DESKTOP="GNOME", LANG="C.UTF-8",
                  XDG_SESSION_DESKTOP="gnome", LIBGL_ALWAYS_SOFTWARE="1", GSETTINGS_BACKEND="keyfile",
                  WAYLAND_DISPLAY="wayland-9")
os.makedirs("/tmp/run", 0o700, exist_ok=True)
system = subprocess.Popen(["dbus-daemon", "--session", "--print-address", "--nofork"], stdout=subprocess.PIPE, text=True)
os.environ["DBUS_SYSTEM_BUS_ADDRESS"] = system.stdout.readline().strip()
start(["python3", "-m", "dbusmock", "--system", "--template", "logind"], name="logind")
settle(2)
# before the shell, which finds it as IBus by a file in the configuration both have
OURS = sys.argv[1:] == ["settings"]
# our settings find the engine only where nothing is between
fc = f.Fcitx(ACTIVE, tap=not OURS)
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
KEYS = {"\n": 28, "CONTROL": 29, "v": 47, "3": 4, "s": 31, " ": 57, "\t": 15, "a": 30, "g": 34, "h": 35, "i": 23, "n": 49, "o": 24, "w": 17, "z": 44, "e": 18,
        "ESC": 1}


def turn(c, down):
    ask(session, "org.gnome.Mutter.RemoteDesktop.Session", "NotifyKeyboardKeycode", GLib.Variant("(ub)", (KEYS[c], down)))
    f.pump(0.03)


def key(text):
    for c in ([text] if text in KEYS else text):
        turn(c, True)
        turn(c, False)
    settle(0.6)


def typed_in_ours(name, **env):
    """Whether our own window teaches, the field reached by Tab, with these for GTK."""
    program = start(["/usr/bin/youmo-settings"], {**fc.where, "LANG": "zh_CN.UTF-8", **env}, f"settings-{name}")
    settle(6)
    there = []
    for _ in range(20):
        there = [line for line in fields(fc) if "focus:1" in line]
        if there:
            break
        key("\t")
    settle(1.2)
    before = fc.learned()
    for _ in range(2):
        key("shishi")
        key("3")
    shoot(f"gnome-settings-{name}")
    settle(2.5)
    after = fc.learned()
    changed = sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))
    look(f"{name}: our own window", "ok" if there and not changed else "WRONG", there, changed)
    program.terminate()
    program.wait(10)
    settle()
    return bool(there) and not changed


shoot("gnome")
key("ESC")
if OURS:
    one = fc.field()
    one.call("FocusOut")
    subprocess.run(["./webkit.sh", "run"], check=True)
    # by the shell, for which every program is gnome-shell, and by fcitx5's module, which has the program's own name
    good = [typed_in_ours("shell", GTK_IM_MODULE="wayland"), typed_in_ours("module")]
    sys.exit(not all(good))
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
holds("gtk4 got", open(f"{OUT}/zenity.out").read(), "你好")
look("letters the engine had", sum(c.startswith("key") for c in fc.calls()))
# GNOME gives its clipboard to no program without a window, but by Xwayland, which is not here; vm/cases.py pastes it
holds("nothing copied, and said so", copied(), "没复制成")
open(f"{OUT}/fcitx.log", "w").write(fc.log())
sys.exit(bool(wrong))

#!/usr/bin/env python3
"""KWin without a screen, fcitx5 started by it as its virtual keyboard: typing in a program, fcitx5's window there, and what the
engine copies pasted."""
import os
import shutil
import subprocess
import sys

import field as f
from screen import ACTIVE, OUT, copied, fields, holds, look, pasted, run, settle, start, told, wrong

os.environ.update(XDG_RUNTIME_DIR="/tmp/run", XDG_SESSION_TYPE="wayland", XDG_CURRENT_DESKTOP="KDE", LANG="C.UTF-8",
                  LIBGL_ALWAYS_SOFTWARE="1", KWIN_WAYLAND_NO_PERMISSION_CHECKS="1")
os.makedirs("/tmp/run", 0o700, exist_ok=True)
XML = "/usr/share/plasma-wayland-protocols/fake-input.xml"
subprocess.run("wayland-scanner client-header %s /tmp/fake-input.h && wayland-scanner private-code %s /tmp/fake-input.c && "
               "gcc -c /tmp/fake-input.c -o /tmp/fake-input.o && "
               "g++ -I/tmp fake-keys.cpp /tmp/fake-input.o -lwayland-client -o /tmp/fake-keys" % (XML, XML), shell=True,
               check=True)
# a copy has not the file's capability, which a container may not give
shutil.copy("/usr/bin/kwin_wayland", "/tmp/kwin_wayland")
# in a window of an X server that shows none, whose picture can be taken: KWin takes its own by OpenGL only
WHERE = ("--x11-display", ":8") if os.path.exists("/usr/bin/Xvfb") else ("--virtual",)
if WHERE != ("--virtual",):
    start(["Xvfb", ":8", "-screen", "0", "1200x700x24"])
    f.wait(lambda: os.path.exists("/tmp/.X11-unix/X8"))
fc = f.Fcitx(ACTIVE, tap=True, env={"XDG_CONFIG_DIRS": "/etc/xdg"},
             through=("/tmp/kwin_wayland", *WHERE, "--width", "1200", "--height", "700", "--no-lockscreen", "--socket",
                      "wayland-9", "--inputmethod", "{}"))
os.environ["WAYLAND_DISPLAY"] = "wayland-9"
settle(3)
fc.ask(do="fcitx5.theme", on=True)
KEYS = {"\n": 28, " ": 57, "a": 30, "g": 34, "h": 35, "i": 23, "n": 49, "o": 24, "w": 17, "z": 44, "e": 18}


def key(text):
    run("/tmp/fake-keys", *(str(KEYS[c]) for c in text))
    settle(0.6)


def shoot(name):
    if WHERE != ("--virtual",):
        run("import", "-display", ":8", "-window", "root", f"{OUT}/{name}.png")


fc.calls()
zenity = start(["zenity", "--entry", "--text=GTK 4"], name="zenity")
settle(4)
look("gtk4 told", told(fc))
look("gtk4 fields", fields(fc))
key("nihao")
shoot("kde-typing")
key(" ")
key("\n")
settle(1)
holds("gtk4 got", open(f"{OUT}/zenity.out").read(), "你好")
look("letters the engine had", sum(c.startswith("key") for c in fc.calls()))
copied()
pasted(lambda: (run("/tmp/fake-keys", "29+47"), settle(), key("\n")))
open(f"{OUT}/fcitx.log", "w").write(fc.log())
open(f"{OUT}/kwin.log", "w").write(open(f"{fc.home}/through").read())
sys.exit(bool(wrong))

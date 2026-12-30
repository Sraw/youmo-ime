#!/usr/bin/env python3
"""Programs of X11 on fcitx5 5.0.21: XIM, GTK 2; and the theme's picture there."""
import os
import subprocess
import sys

import field as f
from screen import ACTIVE, OUT, fields, holds, look, run, settle, start, told, wrong

os.environ.update(DISPLAY=":7", XMODIFIERS="@im=fcitx", LANG="zh_CN.UTF-8", LC_ALL="zh_CN.UTF-8")
GTK2 = """
import ctypes, sys
g = ctypes.CDLL("libgtk-x11-2.0.so.0")
o = ctypes.CDLL("libgobject-2.0.so.0")
for n in ("gtk_window_new", "gtk_entry_new", "gtk_entry_get_text"): getattr(g, n).restype = ctypes.c_void_p
g.gtk_init(None, None)
w, e = (ctypes.c_void_p(x) for x in (g.gtk_window_new(0), g.gtk_entry_new()))
g.gtk_window_set_title(w, b"gtk2"); g.gtk_container_add(w, e); g.gtk_window_move(w, 60, 300)
done = ctypes.CFUNCTYPE(None, ctypes.c_void_p, ctypes.c_void_p)(
    lambda *_: (print(repr(ctypes.string_at(g.gtk_entry_get_text(e)).decode()), flush=True), g.gtk_main_quit()))
o.g_signal_connect_data(e, b"activate", done, None, None, 0)
g.gtk_widget_show_all(w); g.gtk_main()
"""
start(["Xvfb", ":7", "-screen", "0", "1000x600x24"])
f.wait(lambda: os.path.exists("/tmp/.X11-unix/X7"))
start(["openbox"])
run("xsetroot", "-solid", "#8fa0b0") if os.path.exists("/usr/bin/xsetroot") else None
settle(1)
fc = f.Fcitx(ACTIVE, tap=True)
fc.ask(do="fcitx5.theme", on=True)
settle(1)


def key(*keys):
    for k in keys:
        run("xdotool", "key", "--delay", "40", *([k] if k in ("space", "Return") else k))
    settle(0.5)


def opened(command, name, title, env=None):
    fc.calls()
    process = start(command, env, name)
    run("xdotool", "search", "--sync", "--onlyvisible", "--name", title, "windowactivate", "--sync", seconds=30)
    settle(1)
    look(f"{name} told", told(fc))
    look(f"{name} fields", fields(fc))
    return process


def codes(name):
    calls = fc.calls()
    look(f"{name} told", [c for c in calls if c.startswith("focus")])
    calls = [c for c in calls if c.startswith("key")]
    look(f"{name} keys", calls[:4], "of", len(calls))


terminal = opened(["xterm", "-title", "xim", "-geometry", "60x10+60+60", "-fa", "Noto Sans Mono CJK SC", "-e", "sh", "-c",
                   "cat > /tmp/xterm"], "xterm", "xim")
key("ni")
run("import", "-window", "root", f"{OUT}/xterm.png")
key("space", "nihao")
codes("xterm")
for module in "xim", "fcitx":
    gtk = opened([sys.executable, "-c", GTK2], f"gtk2-{module}", "gtk2", {"GTK_IM_MODULE": module})
    key("ni", "space", "nihao")
    run("import", "-window", "root", f"{OUT}/gtk2-{module}.png")
    codes(f"gtk2-{module}")
    run("xdotool", "search", "--name", "xim", "windowactivate", "--sync")
    settle(0.5)
    if module == "xim":
        key("Return")
        holds("xterm left in the middle of nihao", open("/tmp/xterm").read(), "你nihao")
    run("xdotool", "search", "--name", "gtk2", "windowactivate", "--sync")
    key("Return")
    try:
        gtk.wait(5)
    except subprocess.TimeoutExpired:
        gtk.kill()
    holds(f"gtk2-{module} left in the middle of nihao", open(f"{OUT}/gtk2-{module}.out").read(), "你nihao")
open(f"{OUT}/fcitx.log", "w").write(fc.log())
fc.close()
sys.exit(bool(wrong))

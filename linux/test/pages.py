#!/usr/bin/env python3
"""The settings program's own window on X11 with WebKitGTK: a picture of each page, a second start, a file picked, and the
first page as fcitx5 is missing. In the deb12 container: see README.md."""
import os
import subprocess
import sys

import field as f
import headless as h
from screen import OUT, look, run, settle, start

subprocess.run(["./webkit.sh", "run"], check=True)
os.environ.update(DISPLAY=":7", LANG="zh_CN.UTF-8", LC_ALL="zh_CN.UTF-8", GTK_IM_MODULE="fcitx", NO_AT_BRIDGE="1")
start(["Xvfb", ":7", "-screen", "0", "1040x760x24"])
f.wait(lambda: os.path.exists("/tmp/.X11-unix/X7"))
start(["openbox"])
settle(1)
TITLE = "幽默输入法设置"
# as they stand in the list at the left, from the top
PAGES = ["home", "methods", "window", "keys", "words", "phrases", "common", "quick", "rare", "backup"]
LIST = (100, 124, 37)
wrong = []


def right(what, is_so, *said):
    look(what, "ok" if is_so else "WRONG", *said)
    wrong.extend([] if is_so else [what])


def windows():
    found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", TITLE], capture_output=True, text=True).stdout
    return found.split()


def shoot(name):
    settle(0.7)
    run("import", "-window", "root", f"{OUT}/{name}.png")


def opened(env, *page):
    process = start(["/usr/bin/youmo-settings", *page], env, "settings")
    f.wait(lambda: windows(), 40)
    settle(3)
    return process


def click(x, y):
    run("xdotool", "mousemove", str(x), str(y), "click", "1")


if __name__ == "__main__":
    fc = f.Fcitx(h.NO_SHIFT)
    fc.field()
    first = opened(fc.where)
    right("a window", len(windows()) == 1, windows())
    shoot("home")
    for i, name in enumerate(PAGES[1:], 1):
        click(LIST[0], LIST[1] + i * LIST[2])
        shoot(name)
    second = start(["/usr/bin/youmo-settings", "add"], fc.where, "second")
    right("a second start ends", f.wait(lambda: second.poll() is not None, 10), second.poll())
    settle(1)
    right("one window still", len(windows()) == 1, windows())
    shoot("add")
    first.terminate()
    first.wait()
    # no fcitx5 there, as the program finds it
    fc.process.terminate()
    fc.process.wait(10)
    one = opened({**fc.where, "PATH": fc.home})
    shoot("none")
    one.terminate()
    one.wait()
    fc.close()
    look("wrong", wrong)
    sys.exit(bool(wrong))

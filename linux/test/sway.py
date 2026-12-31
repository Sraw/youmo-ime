#!/usr/bin/env python3
"""fcitx5's window and real programs in a sway without a screen: the theme's pictures, what fields are said to be, what
leaving one in the middle of a word leaves in it."""
import json
import os
import shutil
import sys

import field as f
from pointer import Keyboard
from screen import ACTIVE, OUT, fields, look, run, settle, start, told, wrong

SCALE = "1"
KEYBOARD = None


def session(scale, **fcitx):
    """The compositor and the fcitx5 in it."""
    global SCALE, KEYBOARD
    SCALE = str(scale)
    os.environ.update(WLR_BACKENDS="headless", WLR_RENDERER="pixman", WLR_LIBINPUT_NO_DEVICES="1", LANG="C.UTF-8",
                      XDG_RUNTIME_DIR="/tmp/run")
    os.makedirs("/tmp/run", 0o700, exist_ok=True)
    with open("/tmp/sway.conf", "w") as conf:
        size = f"{1200 * scale}x{700 * scale}"
        conf.write(f"output HEADLESS-1 resolution {size} scale {scale}\ndefault_border none\nxwayland disable\n"
                   "output HEADLESS-1 bg #8fa0b0 solid_color\n")
    # a copy has not the file's capability, which a container may not give
    shutil.copy("/usr/bin/sway", "/tmp/sway")
    start(["/tmp/sway", "-c", "/tmp/sway.conf"])
    f.wait(lambda: any(n.startswith("wayland-") and not n.endswith(".lock") for n in os.listdir("/tmp/run")))
    os.environ["WAYLAND_DISPLAY"] = "wayland-1"
    f.wait(lambda: any(n.startswith("sway-ipc") for n in os.listdir("/tmp/run")))
    os.environ["SWAYSOCK"] = "/tmp/run/" + next(n for n in os.listdir("/tmp/run") if n.startswith("sway-ipc"))
    # one that stays: a window loses the focus as the last keyboard goes
    KEYBOARD = Keyboard()
    return f.Fcitx(ACTIVE, **fcitx)


def windows(node=None):
    node = node or json.loads(run("swaymsg", "-t", "get_tree"))
    if node.get("pid") and node["type"] in ("con", "floating_con"):
        yield node
    for child in node["nodes"] + node["floating_nodes"]:
        yield from windows(child)


def opened(command, name, app):
    process = start(command, name=name)
    if not f.wait(lambda: any(app in (w.get("app_id") or "") for w in windows()), 30):
        look(name, "did not open", [w.get("app_id") for w in windows()])
    settle(2)
    return process


def go(app):
    run("swaymsg", f'[app_id=".*{app}.*"] focus')
    settle()


def title(app):
    return next((w["name"] for w in windows() if app in (w.get("app_id") or "")), None)


def key(*args):
    KEYBOARD.type(*args)
    settle(0.6)


def taught(fc, what, before, should):
    """Whether what was typed since `before` left something in the user's folder."""
    settle(2.5)
    does = fc.learned() != before
    look(f"{what} teaches", does, "ok" if does == should else "WRONG")


def shoot(name):
    run("grim", f"{OUT}/{name}-{SCALE}.png")


def main():
    fc = session(int(sys.argv[1]) if len(sys.argv) > 1 else 1, tap=True)
    fc.ask(do="fcitx5.theme", on=True)
    # A field of GTK 4's
    fc.calls()
    zenity = opened(["zenity", "--entry", "--text=GTK 4"], "zenity", "zenity")
    look("gtk4 told", told(fc))
    look("gtk4 fields", fields(fc))
    key("nihao")
    shoot("gtk4")
    key(" ")
    key("zhongwen")
    opened(["foot", "sh", "-c", "cat > /tmp/foot"], "foot", "foot")
    look("foot told", told(fc))
    settle(2)
    before = fc.learned()
    key("ni ")
    taught(fc, "foot", before, False)
    key("nihao")
    shoot("foot")
    go("zenity")
    shoot("gtk4-left")
    key("-k", "Return")
    settle()
    look("gtk4 left in the middle of zhongwen", repr(open(f"{OUT}/zenity.out").read()), "exit", zenity.poll())
    go("foot")
    key("-k", "Return")
    key("-M", "ctrl", "d", "-m", "ctrl")
    look("foot left in the middle of nihao", repr(open("/tmp/foot").read()))
    said = open(fc.calls_path).read().splitlines()
    look("the text before the cursor told, GTK 4 and foot", [c for c in said if c.startswith("before")])

    # Chromium: the page says in its title what is in the field
    PAGE = ("data:text/html,<title>-</title><input id=i {} autofocus style='font-size:30px'><script>i.oninput=i.onblur="
            "()=>document.title='['+i.value+']'</script>")
    for name, kind, extra in [("plain", "", []), ("incognito", "", ["--incognito"]), ("password", "type=password", []),
                              ("url", "type=url", [])]:
        fc.calls()
        browser = opened(["chromium", "--no-sandbox", "--ozone-platform=wayland", "--disable-gpu", "--no-first-run",
                          f"--user-data-dir=/tmp/chromium-{name}", *extra, "--app=" + PAGE.format(kind)], f"chromium-{name}",
                         "chrom")
        look(f"chromium {name} fields", [line for line in fields(fc) if "focus:1" in line])
        look(f"chromium {name} told", sorted({c.split(" ", 2)[-1] for c in told(fc)}))
        settle(2)
        before = fc.learned()
        key("ni ")
        taught(fc, f"chromium {name}", before, name in ("plain", "url"))
        key("nihao")
        shoot(f"chromium-{name}")
        opened(["foot", "cat"], "foot2", "foot")
        look(f"chromium {name} left in the middle of nihao", title("chrom"))
        calls = fc.calls()
        look(f"chromium {name} text before the cursor told", [c for c in calls if c.startswith("before")])
        look(f"chromium {name} letters the engine had", sum(c.startswith("key") for c in calls))
        run("swaymsg", '[app_id="foot"] kill')
        browser.terminate()
        browser.wait(20)
        f.wait(lambda: not any("chrom" in (w.get("app_id") or "") for w in windows()))
    open(f"{OUT}/fcitx.log", "w").write(fc.log())
    fc.close()


if __name__ == "__main__":
    main()
    sys.exit(bool(wrong))

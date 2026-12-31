#!/usr/bin/env python3
"""The settings program's own window in a sway without a screen, by its keys: what is typed there teaches nothing, a second
start brings it to the front, a file picked and one saved, and the desktop's dark. In the arch container, WebKitGTK fetched
first (webkit.sh): see README.md."""
import os
import subprocess
import sys

from gi.repository import Gio, GLib

import field as f
import sway
from look import pixels
from screen import fields, look, run, settle, start

APP = "youmo-settings"
PAPER = {"light": bytes.fromhex("f6f7f9"), "dark": bytes.fromhex("15171a")}
wrong = []


def right(what, is_so, *said):
    look(what, "ok" if is_so else "WRONG", *said)
    wrong.extend([] if is_so else [what])


class Portal:
    """The desktop's word on light and dark, where no desktop is."""
    ABOUT = """<node><interface name="org.freedesktop.portal.Settings">
      <method name="Read"><arg type="s" direction="in"/><arg type="s" direction="in"/><arg type="v" direction="out"/></method>
      <method name="ReadAll"><arg type="as" direction="in"/><arg type="a{sa{sv}}" direction="out"/></method>
      <signal name="SettingChanged"><arg type="s"/><arg type="s"/><arg type="v"/></signal></interface></node>"""
    AT, NAME = "/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings"
    KEY = ("org.freedesktop.appearance", "color-scheme")

    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        self.scheme = 2
        self.bus.register_object(self.AT, Gio.DBusNodeInfo.new_for_xml(self.ABOUT).interfaces[0], self._asked, None, None)
        Gio.bus_own_name_on_connection(self.bus, "org.freedesktop.portal.Desktop", 0, None, None)

    def _asked(self, _bus, _sender, _path, _interface, method, args, call):
        now = GLib.Variant("u", self.scheme)
        if method == "ReadAll":
            call.return_value(GLib.Variant("(a{sa{sv}})", ({self.KEY[0]: {self.KEY[1]: now}},)))
        elif args.unpack() == self.KEY:
            # one more round it, as the real one has
            call.return_value(GLib.Variant("(v)", (GLib.Variant("v", now),)))
        else:
            call.return_dbus_error("org.freedesktop.portal.Error.NotFound", "no such setting")

    def turn(self, dark):
        self.scheme = 1 if dark else 2
        self.bus.emit_signal(None, self.AT, self.NAME, "SettingChanged",
                             GLib.Variant("(ssv)", (*self.KEY, GLib.Variant("u", self.scheme))))
        settle(1.5)


def ours():
    return [w for w in sway.windows() if w.get("app_id") == APP]


def tab(times=1):
    for _ in range(times):
        sway.key("-k", "Tab")


def to_a_field(fc):
    """The next place to type in, by Tab; fcitx5's account of it."""
    for _ in range(20):
        there = [line for line in fields(fc) if "focus:1" in line]
        if there:
            return there[0]
        tab()
    return None


def teach():
    # neither time the first, so that where it is learned it changes something
    for _ in range(2):
        sway.key("shishi")
        sway.key("3")


def typed_in(fc, name, **env):
    """What is typed on the first page, with these for GTK."""
    os.environ.update(env)
    program = sway.opened(["/usr/bin/youmo-settings"], f"settings-{name}", APP)
    right(f"{name}: the window's program", len(ours()) == 1, [w.get("app_id") for w in sway.windows()])
    there = to_a_field(fc)
    right(f"{name}: a field", there is not None, there)
    settle(1.2)
    before = fc.learned()
    teach()
    sway.shoot(f"window-{name}")
    settle(2.5)
    after = fc.learned()
    changed = sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))
    right(f"{name}: nothing learned", not changed, changed)
    return program


def elsewhere(fc):
    """Another program, with the dialog left open."""
    dialog = next((w["id"] for w in ours() if w["focused"]), None)
    right("the dialog has the focus", dialog is not None)
    other = sway.opened(["zenity", "--entry", "--text=GTK 4"], "zenity", "zenity")
    fc.control("Activate")
    settle(1)
    before = fc.learned()
    teach()
    settle(2.5)
    right("learned in another program meanwhile", fc.learned() != before)
    other.terminate()
    other.wait(10)
    run("swaymsg", f"[con_id={dialog}] focus")
    settle(1)


def picks(fc, tabs, path, name):
    """The button that many Tabs on pressed, and `path` given to the dialog that comes."""
    tab(tabs)
    sway.key("-k", "space")
    right(f"{name}: a dialog", f.wait(lambda: len(ours()) == 2, 10), [w["name"] for w in ours()])
    settle(1)
    # an open dialog has a place for a path from the first / on; a new file's name is one
    if name == "open":
        elsewhere(fc)
        sway.key("/")
    # else the path would be typed in Chinese
    fc.control("Deactivate")
    sway.key("-M", "ctrl", "a", "-m", "ctrl")
    sway.key(path)
    sway.shoot(f"window-{name}")
    sway.key("-k", "Return")
    right(f"{name}: the dialog is gone", f.wait(lambda: len(ours()) == 1, 10), [w["name"] for w in ours()])
    settle(1)


def main():
    subprocess.run(["./webkit.sh", "run"], check=True)
    portal = Portal()
    fc = sway.session(1, settings={"input_methods": ["engine-pinyin", "keyboard-us"]})
    os.environ.update(fc.where)
    os.environ.update(LANG="zh_CN.UTF-8", NO_AT_BRIDGE="1")
    one = fc.field()
    f.pump(1.5)
    one.call("FocusOut")

    # through the compositor, and then as the program itself has it, by fcitx5's module
    first = typed_in(fc, "compositor", GTK_IM_MODULE="wayland")
    first.terminate()
    first.wait(10)
    del os.environ["GTK_IM_MODULE"]
    first = typed_in(fc, "module")

    # behind another window, asked for again
    sway.opened(["foot", "cat"], "foot", "foot")
    look("the settings behind", not ours()[0]["focused"])
    second = start(["/usr/bin/youmo-settings", "add"], name="second")
    right("a second start ends", f.wait(lambda: second.poll() is not None, 10), second.poll())
    settle(2)
    right("one window, in front", [w["focused"] for w in ours()] == [True], [(w.get("app_id"), w["focused"]) for w in sway.windows()])
    there = [line for line in fields(fc) if "focus:1" in line]
    right("the word to add has the cursor", any("program:youmo-settings" in line for line in there), there)
    sway.shoot("window-add")
    first.terminate()
    first.wait(10)

    # the desktop turns dark with the window open, and light again
    first = sway.opened(["/usr/bin/youmo-settings", "quick"], "settings-quick", APP)
    for name, other in ("light", "dark"), ("dark", "light"), ("light", "dark"):
        portal.turn(name == "dark")
        shot = pixels()[2]
        right(f"{name} by the desktop", PAPER[name] * 40 in shot and PAPER[other] * 40 not in shot)
        sway.shoot(f"window-{name}")

    # the search, then a new one, the import and the export
    right("the search", to_a_field(fc) is not None)
    table = f"{fc.home}/some.mb"
    with open(table, "w") as out:
        out.write("dh 12345\n")
    picks(fc, 2, table, "open")
    # what it would do is asked, with 导入 to begin with
    sway.key("-k", "Return")
    settle(1)
    rows = [r["content"] for r in fc.ask(do="quick")["rows"]]
    right("the file is taken in", rows == ["12345"], rows)
    saved = f"{fc.home}/saved.mb"
    picks(fc, 1, saved, "save")
    said = open(saved).read() if os.path.exists(saved) else None
    right("the file is written", bool(said) and "dh 12345" in said, said)
    first.terminate()
    first.wait(10)
    fc.close()
    look("wrong", wrong)
    return bool(wrong)


if __name__ == "__main__":
    sys.exit(main())

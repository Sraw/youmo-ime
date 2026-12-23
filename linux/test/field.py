"""A fcitx5 of its own on a bus of its own, and a text field on it as a program's: over fcitx5's D-Bus interface, no screen."""
import os
import shutil
import subprocess
import tempfile
import time

from gi.repository import Gio, GLib

PREEDIT, PASSWORD, EMAIL, URL = 1 << 1, 1 << 3, 1 << 7, 1 << 12
CLIENT_UNFOCUS_COMMIT, TERMINAL, SENSITIVE, REPEATS = 1 << 5, 1 << 32, 1 << 36, 1 << 38
SHIFT, CONTROL = 1, 4
SHIFT_L, SHIFT_R, CONTROL_L, BACKSPACE, LEFT = 0xFFE1, 0xFFE2, 0xFFE3, 0xFF08, 0xFF51

# another of fcitx5's, such as pinyin, to see whose doing something is
IM = os.environ.get("IM", "youmo")

# X11's codes of a US keyboard: fcitx5 reads the key anew by them where it has a layout of its own
_ROWS = {10: "1234567890-=", 24: "qwertyuiop[]", 38: "asdfghjkl;'", 52: "zxcvbnm,./"}
_CODES = {ord(c): first + i for first, row in _ROWS.items() for i, c in enumerate(row)}
_CODES |= {ord(" "): 65, ord("F"): 41, ord("("): 18, SHIFT_L: 50, SHIFT_R: 62, CONTROL_L: 37, BACKSPACE: 22}


def pump(seconds=0.05):
    end = time.monotonic() + seconds
    context = GLib.MainContext.default()
    while time.monotonic() < end:
        if not context.iteration(False):
            time.sleep(0.001)


def wait(what, seconds=10):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if what():
            return True
        pump(0.02)
    return False


class Fcitx:
    """`config`: the text of fcitx5's own config file; none: its defaults. `files`: others, by their path from its home.
    `others`: input methods beside ours. `through`: what starts it in its own time, {} being the script that does."""

    def __init__(self, config="", env=None, files=None, through=("{}",), others=()):
        self.home = tempfile.mkdtemp(prefix="youmo-")
        os.makedirs(f"{self.home}/config/fcitx5")
        for path, content in (files or {}).items():
            os.makedirs(os.path.dirname(f"{self.home}/{path}"), exist_ok=True)
            with open(f"{self.home}/{path}", "wb") as f:
                f.write(content if isinstance(content, bytes) else content.encode())
        with open(f"{self.home}/config/fcitx5/config", "w") as f:
            f.write(config)
        with open(f"{self.home}/config/fcitx5/profile", "w") as f:
            f.write(f"[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM={IM}\n"
                    f"[Groups/0/Items/0]\nName=keyboard-us\nLayout=\n[Groups/0/Items/1]\nName={IM}\nLayout=\n"
                    + "".join(f"[Groups/0/Items/{i}]\nName={name}\nLayout=\n" for i, name in enumerate(others, 2)) +
                    "[GroupOrder]\n0=Default\n")
        self.calls_path = f"{self.home}/calls"
        env = {**os.environ, "XDG_CONFIG_HOME": f"{self.home}/config", "XDG_DATA_HOME": f"{self.home}/data",
               "YOUMO_CALLS": self.calls_path, **(env or {})}
        self.log_path = f"{self.home}/log"
        start = f"{self.home}/start"
        with open(start, "w") as f:
            f.write(f"#!/bin/sh\nexec fcitx5 2>{self.log_path}\n")
        os.chmod(start, 0o755)
        self.process = subprocess.Popen([w.replace("{}", start) for w in through], env=env, stdout=subprocess.DEVNULL,
                                        stderr=open(f"{self.home}/through", "w"))
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        if not wait(lambda: self._owned("org.fcitx.Fcitx5")):
            raise RuntimeError("fcitx5 is not up: " + self.log())

    def _owned(self, name):
        return self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                                  "NameHasOwner", GLib.Variant("(s)", (name,)), None, 0, 2000)[0]

    def log(self):
        return open(self.log_path, errors="replace").read() if os.path.exists(self.log_path) else ""

    def calls(self):
        """What the addon asked of the stand-in's door, since the last look."""
        lines = open(self.calls_path).read().splitlines() if os.path.exists(self.calls_path) else []
        new, self._read = lines[getattr(self, "_read", 0):], len(lines)
        return new

    def control(self, method, args=None):
        return self.bus.call_sync("org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", method, args, None,
                                  0, 5000)

    def field(self, capability=PREEDIT, program="gedit"):
        return Field(self, capability, program)

    def close(self):
        self.process.terminate()
        self.process.wait(10)
        shutil.rmtree(self.home, ignore_errors=True)


class Field:
    def __init__(self, fcitx, capability, program):
        self.fcitx = fcitx
        self.text, self.at = "", 0
        self.preedit, self.preedit_cursor = "", -1
        self.events = []
        self.path = fcitx.bus.call_sync(
            "org.fcitx.Fcitx5", "/org/freedesktop/portal/inputmethod", "org.fcitx.Fcitx.InputMethod1",
            "CreateInputContext", GLib.Variant("(a(ss))", ([("program", program)] if program else [],)), None, 0,
            5000)[0]
        fcitx.bus.signal_subscribe("org.fcitx.Fcitx5", "org.fcitx.Fcitx.InputContext1", None, self.path, None, 0,
                                   self._heard)
        self.kind(capability)
        self.call("FocusIn")
        fcitx.control("SetCurrentIM", GLib.Variant("(s)", ("youmo",)))

    def call(self, method, args=None):
        return self.fcitx.bus.call_sync("org.fcitx.Fcitx5", self.path, "org.fcitx.Fcitx.InputContext1", method, args,
                                        None, 0, 5000)

    def kind(self, capability):
        self.call("SetSupportedCapability", GLib.Variant("(t)", ((1 << 42) - 1,)))
        self.call("SetCapability", GLib.Variant("(t)", (capability,)))

    def _insert(self, text):
        self.text = self.text[:self.at] + text + self.text[self.at:]
        self.at += len(text)

    def _heard(self, _bus, _sender, _path, _interface, signal, args):
        args = args.unpack()
        if signal == "CommitString":
            self.events.append(("commit", args[0]))
            self._insert(args[0])
        elif signal == "UpdateFormattedPreedit":
            self.preedit, self.preedit_cursor = "".join(t for t, _ in args[0]), args[1]
        elif signal == "ForwardKey" and not args[2]:
            self.events.append(("forward", args[0]))
            if args[0] == LEFT:
                self.at -= 1

    def key(self, sym, states=0, up=False):
        """Whether fcitx5 took it; a character it did not take goes into the field, as in a program."""
        began = time.monotonic()
        taken = self.call("ProcessKeyEvent", GLib.Variant("(uuubu)", (sym, _CODES.get(sym, 0), states, up, 0)))[0]
        self.took_ms = (time.monotonic() - began) * 1000
        pump(0.002)
        if not up and not taken and 0x20 <= sym < 0x7F and not states & CONTROL:
            self._insert(chr(sym))
        return taken

    def tap(self, sym, states=0):
        taken = self.key(sym, states)
        own = {SHIFT_L: SHIFT, SHIFT_R: SHIFT, CONTROL_L: CONTROL}.get(sym, 0)
        self.key(sym, states | own, up=True)
        return taken

    def type(self, text):
        for c in text:
            self.tap(ord(c))
        pump()

    def im(self):
        return self.fcitx.control("CurrentInputMethod")[0]

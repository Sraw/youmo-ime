"""A fcitx5 and an engine of their own on a bus of their own, and a text field as a program's: over fcitx5's D-Bus
interface, no screen."""
import json
import os
import shutil
import signal
import socket
import struct
import subprocess
import sys
import tempfile
import time

from gi.repository import Gio, GLib

PREEDIT, PASSWORD, SURROUNDING, EMAIL, URL = 1 << 1, 1 << 3, 1 << 6, 1 << 7, 1 << 12
CLIENT_UNFOCUS_COMMIT, TERMINAL, SENSITIVE, CLIENT_SIDE = 1 << 5, 1 << 32, 1 << 36, 1 << 39
SHIFT, CONTROL, ALT = 1, 4, 8
SHIFT_L, SHIFT_R, CONTROL_L, BACKSPACE, LEFT, ESCAPE, DELETE = 0xFFE1, 0xFFE2, 0xFFE3, 0xFF08, 0xFF51, 0xFF1B, 0xFFFF
CONTROL_R = 0xFFE4
UP, DOWN, TAB = 0xFF52, 0xFF54, 0xFF09

# another of fcitx5's, such as pinyin, to see whose doing something is
IM = os.environ.get("IM", "youmo")

# X11's codes of a US keyboard: fcitx5 reads the key anew by them where it has a layout of its own
_ROWS = {10: "1234567890-=", 24: "qwertyuiop[]", 38: "asdfghjkl;'", 52: "zxcvbnm,./"}
_CODES = {ord(c): first + i for first, row in _ROWS.items() for i, c in enumerate(row)}
_CODES |= {ord(" "): 65, ord("`"): 49, ord("\\"): 51, ord("|"): 51, ord("("): 18, ord('"'): 48, ord("_"): 20,
           ord("F"): 41, ord("U"): 30, SHIFT_L: 50, SHIFT_R: 62, CONTROL_L: 37, CONTROL_R: 105, BACKSPACE: 22, ESCAPE: 9, DELETE: 119,
           LEFT: 113, UP: 111, DOWN: 116, TAB: 23, ord("A"): 38}

ENGINE = "/usr/libexec/youmo/youmo-engine"
PACK = "/cache/target/pack/text.youmopack"
_PACKS = "/tmp/packs"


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


def pids():
    """The engines that run, not one that ended and is still listed."""
    found = []
    for pid in filter(str.isdigit, os.listdir("/proc")):
        try:
            name = open(f"/proc/{pid}/comm").read().strip()
            # killed, its first thread may end before the others, which hold the socket still
            if name == "youmo-engine" and any(state(f"/proc/{pid}/task/{one}") != "Z" for one in os.listdir(f"/proc/{pid}/task")):
                found.append(int(pid))
        except OSError:
            continue
    return found


def state(task):
    try:
        return open(f"{task}/stat").read().rsplit(") ", 1)[1][0]
    except OSError:
        return "Z"


def kill_engine():
    for pid in pids():
        os.kill(pid, signal.SIGKILL)
    if not wait(lambda: not pids()):
        raise RuntimeError("an engine that does not die")


def packs():
    """A folder with the text pack in use, as an engine left it that took it in: once for all."""
    if not os.path.exists(_PACKS):
        home = tempfile.mkdtemp(prefix="first-")
        os.makedirs(f"{home}/youmo/packs")
        shutil.copy(PACK, f"{home}/youmo/packs/text.youmopack")
        env = {**os.environ, "XDG_DATA_HOME": home, "XDG_RUNTIME_DIR": home, "XDG_STATE_HOME": home}
        os.chmod(home, 0o700)
        first = subprocess.Popen([ENGINE], env=env)
        there = wait(lambda: os.path.exists(f"{home}/youmo/packs/current"), 240)
        first.kill()
        first.wait()
        if not there:
            raise RuntimeError("the pack was not taken: " + open(f"{home}/youmo/logs/engine.log").read())
        os.rename(f"{home}/youmo/packs", _PACKS)
    return _PACKS


class Fcitx:
    """`config`: the text of fcitx5's own config file; none: its defaults. `files`: others, by their path from its home.
    `others`: input methods beside ours. `through`: what starts it in its own time, {} being the script that does.
    `settings`: the engine's. `tap`: what the addon says to it is written down, and the engine is not the bus's to start.
    `pack`: whether it has the text pack. `alone`: ours is the only input method there."""

    def __init__(self, config="", env=None, files=None, through=("{}",), others=(), settings=None, tap=False, pack=True,
                 alone=False):
        self.home = tempfile.mkdtemp(prefix="youmo-")
        os.makedirs(f"{self.home}/config/fcitx5")
        for path, content in (files or {}).items():
            os.makedirs(os.path.dirname(f"{self.home}/{path}"), exist_ok=True)
            with open(f"{self.home}/{path}", "wb") as f:
                f.write(content if isinstance(content, bytes) else content.encode())
        with open(f"{self.home}/config/fcitx5/config", "w") as f:
            f.write(config)
        with open(f"{self.home}/config/fcitx5/profile", "w") as f:
            names = ([] if alone else ["keyboard-us"]) + [IM, *others]
            f.write(f"[Groups/0]\nName=Default\nDefault Layout=us\nDefaultIM={IM}\n"
                    + "".join(f"[Groups/0/Items/{i}]\nName={name}\nLayout=\n" for i, name in enumerate(names)) +
                    "[GroupOrder]\n0=Default\n")
        # a session with a compositor has one
        run = os.environ.get("XDG_RUNTIME_DIR") or f"{self.home}/run"
        os.makedirs(run, 0o700, exist_ok=True)
        self.data = f"{self.home}/data/youmo"
        os.makedirs(f"{self.data}/packs")
        if pack:
            for name in os.listdir(packs()):
                os.link(f"{packs()}/{name}", f"{self.data}/packs/{name}")
        if settings:
            self.set(settings)
        self.where = {"XDG_CONFIG_HOME": f"{self.home}/config", "XDG_DATA_HOME": f"{self.home}/data",
                      "XDG_STATE_HOME": f"{self.home}/state", "XDG_RUNTIME_DIR": run,
                      # as a desktop tells the bus
                      **{k: os.environ[k] for k in ("DISPLAY", "WAYLAND_DISPLAY") if k in os.environ}, **(env or {})}
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        # for what the bus starts, the engine
        self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                           "UpdateActivationEnvironment", GLib.Variant("(a{ss})", (self.where,)), None, 0, 2000)
        self.calls_path = f"{self.home}/calls"
        self.tapped = tap
        self.tap = []
        if tap:
            self.start_engine()
            wait(lambda: os.path.exists(f"{self.home}/real/youmo/typing.sock"))
            self.tap.append(subprocess.Popen([sys.executable, f"{os.path.dirname(os.path.abspath(__file__))}/tap.py",
                                              f"{run}/youmo/typing.sock", f"{self.home}/real/youmo/typing.sock",
                                              self.calls_path]))
            wait(lambda: os.path.exists(f"{run}/youmo/typing.sock"))
        self.log_path = f"{self.home}/log"
        script = f"{self.home}/start"
        with open(script, "w") as f:
            f.write(f"#!/bin/sh\nexec fcitx5 2>>{self.log_path}\n")
        os.chmod(script, 0o755)
        self.through = [w.replace("{}", script) for w in through]
        self.start()

    def start(self):
        self.process = subprocess.Popen(self.through, env={**os.environ, **self.where}, stdout=subprocess.DEVNULL,
                                        stderr=open(f"{self.home}/through", "a"))
        if not wait(lambda: self._owned("org.fcitx.Fcitx5")):
            raise RuntimeError("fcitx5 is not up: " + self.log())
        self.ready = False

    def set(self, settings):
        with open(f"{self.data}/settings.json", "w") as f:
            json.dump(settings, f)

    def start_engine(self):
        """By hand, behind the tap."""
        real = f"{self.home}/real"
        os.makedirs(real, 0o700, exist_ok=True)
        self.tap.append(subprocess.Popen([ENGINE], env={**os.environ, **self.where, "XDG_RUNTIME_DIR": real}))

    def engine_log(self):
        path = f"{self.home}/state/youmo/logs/engine.log"
        return open(path).read() if os.path.exists(path) else ""

    def learned(self):
        """What is kept of what was typed, byte for byte."""
        kept = {}
        for folder, inside, names in os.walk(self.data):
            inside[:] = [d for d in inside if d != "packs"]
            for name in names:
                with open(f"{folder}/{name}", "rb") as f:
                    kept[os.path.relpath(f"{folder}/{name}", self.data)] = f.read()
        return kept

    def _owned(self, name):
        return self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus",
                                  "NameHasOwner", GLib.Variant("(s)", (name,)), None, 0, 2000)[0]

    def log(self):
        return open(self.log_path, errors="replace").read() if os.path.exists(self.log_path) else ""

    def ask(self, **what):
        """What the settings program would ask of the engine; its answer."""
        run = f"{self.home}/real" if self.tapped else self.where["XDG_RUNTIME_DIR"]
        path = f"{run}/youmo/admin.sock"
        if not self.tapped:
            self.bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "StartServiceByName",
                               GLib.Variant("(su)", ("io.github.sraw.youmo.Engine", 0)), None, 0, 20000)
        with socket.socket(socket.AF_UNIX) as s:
            s.settimeout(20)
            s.connect(path)
            body = b"\0" + json.dumps(what).encode()
            s.sendall(struct.pack("<I", len(body)) + body)
            answer, more = b"", 1
            while more:
                size, more = struct.unpack("<IB", s.recv(5, socket.MSG_WAITALL))
                answer += s.recv(size - 1, socket.MSG_WAITALL)
        answer = json.loads(answer)
        if "error" in answer:
            raise RuntimeError(f"{what}: {answer}")
        return answer

    def window(self):
        """fcitx5's settings of its own window."""
        got = self.control("GetConfig", GLib.Variant("(s)", ("fcitx://config/addon/classicui",))).unpack()[0]
        return {k: v for k, v in got.items() if isinstance(v, str)}

    def calls(self):
        """What the addon said to the engine through the tap, since the last look."""
        lines = open(self.calls_path).read().splitlines() if os.path.exists(self.calls_path) else []
        new, self._read = lines[getattr(self, "_read", 0):], len(lines)
        return new

    def control(self, method, args=None):
        return self.bus.call_sync("org.fcitx.Fcitx5", "/controller", "org.fcitx.Fcitx.Controller1", method, args, None,
                                  0, 5000)

    def field(self, capability=PREEDIT, program="gedit"):
        return Field(self, capability, program)

    def stop(self):
        self.process.terminate()
        self.process.wait(10)

    def close(self):
        self.stop()
        kill_engine()
        for one in self.tap:
            one.kill()
            one.wait()
        shutil.rmtree(f"{self.where['XDG_RUNTIME_DIR']}/youmo", ignore_errors=True)
        shutil.rmtree(self.home, ignore_errors=True)


class Field:
    def __init__(self, fcitx, capability, program):
        self.fcitx = fcitx
        self.text, self.at = "", 0
        self.preedit, self.preedit_cursor = "", -1
        # with CLIENT_SIDE
        self.above, self.candidates, self.highlighted, self.layout = "", [], -1, 0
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
        if not fcitx.ready and not capability & PASSWORD:
            self.get_ready()
            fcitx.ready = True

    def get_ready(self, seconds=20):
        """Until the engine has a letter; how long that took."""
        began = time.monotonic()
        while time.monotonic() - began < seconds:
            self.tap(ord("n"))
            pump()
            there = self.preedit != ""
            # else a letter would only go on with the word begun without it
            self.tap(BACKSPACE)
            pump()
            self.text, self.at, self.events = "", 0, []
            if there:
                return time.monotonic() - began
        raise RuntimeError("no engine: " + self.fcitx.engine_log() + self.fcitx.log())

    def call(self, method, args=None):
        return self.fcitx.bus.call_sync("org.fcitx.Fcitx5", self.path, "org.fcitx.Fcitx.InputContext1", method, args,
                                        None, 0, 5000)

    def kind(self, capability):
        self.call("SetSupportedCapability", GLib.Variant("(t)", ((1 << 42) - 1,)))
        self.call("SetCapability", GLib.Variant("(t)", (capability,)))

    def holds(self, text, cursor=None):
        """What the program says it has; the cursor at its end where not told."""
        at = len(text) if cursor is None else cursor
        self.call("SetSurroundingText", GLib.Variant("(suu)", (text, at, at)))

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
        elif signal == "UpdateClientSideUI":
            self.above = "".join(t for t, _ in args[2])
            self.candidates, self.highlighted, self.layout = args[4], args[5], args[6]

    def key(self, sym, states=0, up=False, repeat=False, at=0):
        """Whether fcitx5 took it; a character it did not take goes into the field, as in a program."""
        began = time.monotonic()
        taken = self.call("ProcessKeyEvent", GLib.Variant("(uuubu)", (sym, _CODES.get(sym, 0), states | repeat << 31, up, at)))[0]
        self.took_ms = (time.monotonic() - began) * 1000
        pump(0.002)
        if not up and not taken and 0x20 <= sym < 0x7F and not states & (CONTROL | ALT):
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


class Tray:
    """A panel's, which has fcitx5's icon and the menu under it. Made before the Fcitx it is of."""
    HOST = """<node><interface name="org.kde.StatusNotifierWatcher">
      <method name="RegisterStatusNotifierItem"><arg type="s" direction="in"/></method>
      <method name="RegisterStatusNotifierHost"><arg type="s" direction="in"/></method>
      <property name="IsStatusNotifierHostRegistered" type="b" access="read"/>
      <property name="ProtocolVersion" type="i" access="read"/>
      <property name="RegisteredStatusNotifierItems" type="as" access="read"/>
      <signal name="StatusNotifierHostRegistered"/></interface></node>"""

    def __init__(self):
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        self.item = None
        has = {"IsStatusNotifierHostRegistered": GLib.Variant("b", True), "ProtocolVersion": GLib.Variant("i", 0),
               "RegisteredStatusNotifierItems": GLib.Variant("as", [])}
        self.object = self.bus.register_object("/StatusNotifierWatcher", Gio.DBusNodeInfo.new_for_xml(self.HOST).interfaces[0],
                                               self._registered, lambda *a: has[a[4]], None)
        self.name = Gio.bus_own_name_on_connection(self.bus, "org.kde.StatusNotifierWatcher", 0, None, None)

    def close(self):
        self.bus.unregister_object(self.object)
        Gio.bus_unown_name(self.name)

    def _registered(self, _bus, sender, _path, _interface, method, _args, call):
        if method == "RegisterStatusNotifierItem":
            self.item = sender
        call.return_value(None)

    def _call(self, path, interface, method, args):
        return self.bus.call_sync(self.item, path, interface, method, args, None, 0, 5000).unpack()

    def icon(self):
        pump(0.1)
        return self._call("/StatusNotifierItem", "org.freedesktop.DBus.Properties", "Get",
                          GLib.Variant("(ss)", ("org.kde.StatusNotifierItem", "IconName")))[0]

    def menu(self):
        """Each line's words: whether it is marked, and its number."""
        pump(0.1)
        _, (_, _, lines) = self._call("/MenuBar", "com.canonical.dbusmenu", "GetLayout", GLib.Variant("(iias)", (0, -1, [])))
        return {has.get("label", ""): (bool(has.get("toggle-state")), number) for number, has, _ in lines}

    def click(self, words):
        self._call("/MenuBar", "com.canonical.dbusmenu", "Event",
                   GLib.Variant("(isvu)", (self.menu()[words][1], "clicked", GLib.Variant("s", ""), 0)))
        pump(0.3)


class ThroughIBus:
    """A field as GNOME's shell tells fcitx5 of it on Wayland, in the place of IBus: an application's own words come by the
    shell, whose one context changes its kind."""

    def __init__(self, fcitx):
        self.fcitx = fcitx
        self.path = self._ask("/org/freedesktop/IBus", "org.freedesktop.IBus", "CreateInputContext",
                              GLib.Variant("(s)", ("gnome-shell",)))[0]
        self.call("SetCapabilities", GLib.Variant("(u)", (1 | 8 | 32,)))

    def _ask(self, path, interface, method, args=None):
        return self.fcitx.bus.call_sync("org.fcitx.Fcitx5", path, interface, method, args, None, 0, 5000)

    def call(self, method, args=None):
        return self._ask(self.path, "org.freedesktop.IBus." + ("Service" if method == "Destroy" else "InputContext"), method, args)

    def kind(self, purpose=0, hints=0):
        self._ask(self.path, "org.freedesktop.DBus.Properties", "Set",
                  GLib.Variant("(ssv)", ("org.freedesktop.IBus.InputContext", "ContentType", GLib.Variant("(uu)", (purpose, hints)))))
        # which GNOME's shell tells of again and again
        self.call("SetCursorLocation", GLib.Variant("(iiii)", (10, 10, 1, 20)))

    def holds(self, text):
        said = GLib.Variant("(sa{sv}sv)", ("IBusText", {}, text, GLib.Variant("(sa{sv}av)", ("IBusAttrList", {}, []))))
        self.call("SetSurroundingText", GLib.Variant("(vuu)", (said, len(text), len(text))))

    def type(self, text):
        """Which of them were taken."""
        taken = ""
        for c in text:
            for up in 0, 1 << 30:
                if self.call("ProcessKeyEvent", GLib.Variant("(uuu)", (ord(c), _CODES[ord(c)] - 8, up)))[0] and not up:
                    taken += c
            pump(0.01)
        return taken


_SHELL = """<node><interface name="org.gnome.Shell"><property name="OverviewActive" type="b" access="read"/></interface>
<interface name="org.gnome.Shell.Introspect"><method name="GetRunningApplications"><arg type="a{sa{sv}}" direction="out"/>
</method></interface></node>"""


def shell_with(program):
    """This process as GNOME's shell and its portal, which says to the shell's question that `program` is in front: from
    5.1.22 on fcitx5 has a context of its own for it then. Before the Fcitx."""
    bus = Gio.bus_get_sync(Gio.BusType.SESSION)
    node = Gio.DBusNodeInfo.new_for_xml(_SHELL)
    running = GLib.Variant("(a{sa{sv}})", ({program: {"active-on-seats": GLib.Variant("as", ["seat0"])}},))
    for path, interface in zip(("/org/gnome/Shell", "/org/gnome/Shell/Introspect"), node.interfaces):
        bus.register_object(path, interface, lambda *call: call[-1].return_value(running), lambda *_: GLib.Variant("b", False), None)
    for name in "org.gnome.Shell", "org.gnome.Shell.Introspect", "org.freedesktop.impl.portal.desktop.gnome":
        bus.call_sync("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus", "RequestName",
                      GLib.Variant("(su)", (name, 4)), None, 0, 2000)

    def asks():
        # fcitx5 listens for one to the shell's own name on the bus and its answer, which there is none of for nobody
        bus.call(bus.get_unique_name(), "/org/gnome/Shell/Introspect", "org.gnome.Shell.Introspect",
                 "GetRunningApplications", None, None, 0, 2000, None, lambda *_: None)
        pump(0.1)
    return asks

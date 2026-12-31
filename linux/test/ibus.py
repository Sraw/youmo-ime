#!/usr/bin/env python3
"""The program IBus starts in a real IBus without a screen, the engine and the text pack behind it. In a container: see
README.md. A field here is as a program's by IBus's own D-Bus interface."""
import contextlib
import glob
import os
import re
import signal
import subprocess
import sys
import time

from gi.repository import Gio, GLib

import field as f
import headless as h
from headless import SHOWS, again, case, holds, place, same, starts, teach
from settings import names, told

h.CASES.clear()
PROGRAM = "/usr/libexec/youmo/ibus-engine-youmo"
RELEASED = 1 << 30
# what the program can show, as GTK's module says of itself; and that it tells of its text
SHOW, TELLS = 1 | 2 | 4 | 8 | 16, 32
URL, PASSWORD, PIN, TERMINAL = 5, 8, 9, 10
PRIVATE, HIDDEN = 1 << 11, 1 << 12


def programs():
    """Ours that IBus started."""
    def runs(pid):
        try:
            return open(f"/proc/{pid}/cmdline").read().startswith(PROGRAM) and f.state(f"/proc/{pid}") != "Z"
        except OSError:
            return False
    return [int(pid) for pid in os.listdir("/proc") if pid.isdigit() and runs(pid)]


class IBus(f.Fcitx):
    """`cache`: whether it looks for input methods anew as it starts. What else is as for Fcitx."""

    def __init__(self, cache="auto", **others):
        self.cache = cache
        super().__init__(**others)

    def start(self):
        self.process = subprocess.Popen(
            ["ibus-daemon", "--panel=disable", "--config=disable", "--emoji-extension=disable", "--verbose",
             f"--cache={self.cache}"],
            env={**os.environ, **self.where}, stdout=subprocess.DEVNULL, stderr=open(self.log_path, "a"))
        if not f.wait(lambda: self._address()):
            raise RuntimeError("IBus is not up: " + self.log())
        self.ibus = Gio.DBusConnection.new_for_address_sync(
            self._address(), Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION,
            None, None)
        self.ready = self.on = False

    def _address(self):
        for path in glob.glob(f"{self.home}/config/ibus/bus/*"):
            said = dict(line.split("=", 1) for line in open(path).read().splitlines() if line.startswith("IBUS_"))
            if said.get("IBUS_DAEMON_PID") == str(self.process.pid):
                return said["IBUS_ADDRESS"]

    def lists_us(self):
        said = subprocess.run(["ibus", "list-engine"], env={**os.environ, **self.where, "IBUS_ADDRESS": self._address()},
                              capture_output=True, text=True).stdout
        return re.search(r"^\s*youmo - 幽默输入法$", said, re.M) is not None

    def panel(self):
        """What the desktop shows the list with, from now on: the bus of one that is."""
        if not hasattr(self, "_panel"):
            self._panel = Gio.DBusConnection.new_for_address_sync(
                self._address(), Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT |
                Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
            Gio.bus_own_name_on_connection(self._panel, "org.freedesktop.IBus.Panel", 0, None, None)
            f.pump(0.3)
        return self._panel

    def field(self, kind=(0, 0), program="gtk3-im:gedit", caps=SHOW, commits=False):
        return Field(self, kind, program, caps, commits)


class Field(f.Field):
    """`commits`: it puts what is composed into its text itself as it is left, as GTK's module does."""

    def __init__(self, ibus, kind, program, caps, commits):
        self.fcitx = ibus
        self.text, self.at = "", 0
        self.preedit, self.preedit_cursor = "", -1
        self.above, self.candidates, self.highlighted, self.layout, self.table = "", [], -1, 0, None
        self.events, self.menu, self.commits = [], {}, commits
        self.path = ibus.ibus.call_sync("org.freedesktop.IBus", "/org/freedesktop/IBus", "org.freedesktop.IBus",
                                        "CreateInputContext", GLib.Variant("(s)", (program,)), None, 0, 5000).unpack()[0]
        ibus.ibus.signal_subscribe("org.freedesktop.IBus", "org.freedesktop.IBus.InputContext", None, self.path, None, 0,
                                   self._heard)
        self.call("SetCapabilities", GLib.Variant("(u)", (caps,)))
        if commits:
            self._set("ClientCommitPreedit", GLib.Variant("(b)", (True,)))
        self.kind(kind)
        self.call("FocusIn")
        # as the desktop does, for all fields: the next has it from the one before
        if not ibus.on:
            ibus.ibus.call_sync("org.freedesktop.IBus", "/org/freedesktop/IBus", "org.freedesktop.IBus", "SetGlobalEngine",
                                GLib.Variant("(s)", ("youmo",)), None, 0, 20000)
            ibus.on = True
        if not ibus.ready and kind[0] not in (PASSWORD, PIN):
            self.get_ready()
            ibus.ready = True

    def _set(self, name, value):
        self.fcitx.ibus.call_sync("org.freedesktop.IBus", self.path, "org.freedesktop.DBus.Properties", "Set",
                                  GLib.Variant("(ssv)", ("org.freedesktop.IBus.InputContext", name, value)), None, 0, 5000)

    def call(self, method, args=None):
        return self.fcitx.ibus.call_sync("org.freedesktop.IBus", self.path, "org.freedesktop.IBus.InputContext", method,
                                         args, None, 0, 20000)

    def kind(self, kind):
        self._set("ContentType", GLib.Variant("(uu)", kind))

    def leave(self, to=None):
        # GTK's module does it before it tells IBus
        if self.commits and self.preedit:
            self._insert(self.preedit)
            self.preedit = ""
        if to:
            # a click, which waits for neither
            self.fcitx.ibus.call("org.freedesktop.IBus", self.path, "org.freedesktop.IBus.InputContext", "FocusOut", None, None,
                                 0, 20000, None, None)
            to.call("FocusIn")
        else:
            self.call("FocusOut")
        f.pump()

    def holds(self, text, cursor=None):
        at = len(text) if cursor is None else cursor
        said = GLib.Variant("(sa{sv}sv)", ("IBusText", {}, text, GLib.Variant("(sa{sv}av)", ("IBusAttrList", {}, []))))
        self.call("SetSurroundingText", GLib.Variant("(vuu)", (said, at, at)))

    def _heard(self, _bus, _sender, _path, _interface, signal_, args):
        args = args.unpack()
        if signal_ == "CommitText":
            self.events.append(("commit", args[0][2]))
            self._insert(args[0][2])
        elif signal_ in ("UpdatePreeditText", "UpdatePreeditTextWithMode"):
            self.preedit, self.preedit_cursor = (args[0][2], args[1]) if args[2] else ("", 0)
        elif signal_ == "ForwardKeyEvent" and not args[2] & RELEASED:
            self.events.append(("forward", args[0]))
            if args[0] == f.LEFT:
                self.at -= 1
        elif signal_ == "UpdateAuxiliaryText":
            self.above = args[0][2] if args[1] else ""
        elif signal_ == "UpdateLookupTable":
            self._list(args[0] if args[1] else None)
        elif signal_ == "RegisterProperties":
            # each line's words: its name, whether it is marked and the sign it has
            self.menu = {p[4][2]: (p[2], bool(p[9]), p[11][2]) for p in args[0][2]}

    def _list(self, table):
        """The page a panel would show of it."""
        self.table, self.candidates, self.highlighted = table, [], -1
        if table:
            _, _, size, cursor, shown, _, self.layout, words, labels = table
            first = cursor // size * size
            self.candidates = [(label[2], word[2]) for label, word in zip(labels, words[first:first + size])]
            self.highlighted = cursor - first if shown else -1

    def key(self, sym, states=0, up=False, repeat=False, at=0):
        began = time.monotonic()
        code = f._CODES[sym] - 8 if sym in f._CODES else 0
        taken = self.call("ProcessKeyEvent", GLib.Variant("(uuu)", (sym, code, states | RELEASED * up)))[0]
        self.took_ms = (time.monotonic() - began) * 1000
        f.pump(0.002)
        if not up and not taken and 0x20 <= sym < 0x7F and not states & (f.CONTROL | f.ALT):
            self._insert(chr(sym))
        return taken

    def click(self, words):
        self.call("PropertyActivate", GLib.Variant("(su)", (self.menu[words][0], 1)))
        f.pump(0.3)

    def panel(self, what, args=None):
        """As the desktop's panel says it that shows the list."""
        self.fcitx.panel().emit_signal(None, "/org/freedesktop/IBus/Panel", "org.freedesktop.IBus.Panel", what, args)
        f.pump(0.2)

    def im(self):
        return self.call("GetEngine").unpack()[0][2]


f.Fcitx = IBus


# ---- typing


@case()
def a_word_is_typed(ib):
    t = ib.field()
    t.type("nihao")
    same((t.preedit, t.preedit_cursor, t.text), ("ni hao", 6, ""))
    same(t.candidates[0][1].split()[0], "你好")
    t.type(" ")
    same((t.text, t.preedit, t.candidates), ("你好", "", []))
    same((t.tap(ord("a"), f.CONTROL), t.tap(f.BACKSPACE)), (False, False))
    t.type("1")
    same(t.text, "你好1")


@case()
def a_page_is_turned_by_keys_and_by_the_panel_whose_click_picks(ib):
    t = ib.field()
    ib.panel()
    t.type("shi")
    first = t.candidates
    holds(len(t.table[7]) > len(first), "no page after it for the panel")
    t.type("=")
    second = t.candidates
    holds(second and second != first, (first, second))
    t.type("-")
    same(t.candidates, first)
    t.panel("PageDown")
    same(t.candidates, second)
    t.panel("PageUp")
    same(t.candidates, first)
    t.panel("CursorDown")
    same((t.candidates, t.highlighted), (first, 1))
    # a click of another button is none
    t.panel("CandidateClicked", GLib.Variant("(uuu)", (2, 3, 0)))
    same(t.text, "")
    t.panel("CandidateClicked", GLib.Variant("(uuu)", (2, 1, 0)))
    same((t.text, t.preedit), (first[2][1].split()[0], ""))


@case(files={"data/youmo/host-config/conf/punctuation.conf": "TypePairedPunctuationsTogether=True\n"})
def the_cursor_goes_between_a_pair(ib):
    t = ib.field()
    t.tap(ord('"'), f.SHIFT)
    f.pump()
    same((t.text, t.at), ("“”", 1))
    t.type("ni ")
    same(t.text, "“你”")
    # with a word begun, which goes in first
    t.type("ni")
    t.tap(ord('"'), f.SHIFT)
    f.pump()
    same((t.text, t.at, t.preedit), ("“你你“””", 4, ""))


@case()
def the_keys_of_the_shared_script_do_what_they_do_with_no_ibus_between(ib):
    t = ib.field()
    # as new as the one told directly
    t.leave()
    f.kill_engine()
    again(ib)
    t.call("FocusIn")
    t.get_ready()
    through, steps, last, held, before, pressed = [], [], 0, set(), 0, 0
    for sym, states, up, repeat, at in h.script():
        # IBus says no time: a Shift is held for as long as the script has it, and none for just as long as counts
        gap, before = at - before, at
        if held & {f.SHIFT_L, f.CONTROL_L} and gap >= 100:
            time.sleep({249: 0.15, 250: 0.4, 251: 0.4}.get(gap, gap / 1000))
        # nor that a key repeats, which is then one that was not let go
        sym = last if repeat else sym
        (held.discard if up else held.add)(sym)
        last = last if up else sym
        t.events.clear()
        # the script loses releases too: all that can be told by is what IBus tells
        repeat = not up and sym == pressed
        pressed = sym if not up else 0 if sym == pressed else pressed
        steps.append((sym, states, up, repeat, int(time.monotonic() * 1000)))
        taken = t.key(sym, states, up)
        f.pump(0.004)
        commit = "".join(e[1] for e in t.events if e[0] == "commit")
        through.append((str(int(taken)), commit, t.preedit, " ".join(a.strip() + b for a, b in t.candidates)))
    t.leave()
    f.kill_engine()
    again(ib)
    engine = subprocess.Popen([f.ENGINE], env={**os.environ, **ib.where})
    # what the wait for the engine typed there
    first = [(ord("n"), 0, False, False, 1), (ord("n"), 0, True, False, 2), (f.BACKSPACE, 0, False, False, 3),
             (f.BACKSPACE, 0, True, False, 4)]
    lines = "".join(f"{sym} {states} {f._CODES[sym]} {int(up)} {int(repeat)} {at}\n"
                    for sym, states, up, repeat, at in first + steps)
    told = subprocess.run(["/tests/direct", ib.where["XDG_RUNTIME_DIR"] + "/youmo", ib.data], input=lines,
                          capture_output=True, text=True)
    engine.kill()
    holds(told.returncode == 0, told.stderr)
    direct = [tuple(line.split("\t")) for line in told.stdout.split("\n")[len(first):-1]]
    same(len(direct), len(through))
    differ = [i for i, (a, b) in enumerate(zip(direct, through)) if a != b]
    print(f"    {len(steps)} steps, {sum(s[3] for s in steps)} of them repeats, {sum(d[2] != '' for d in direct)} with a composition, "
          f"{sum(d[1] != '' for d in direct)} that put text in; {len(differ)} differ")
    holds(not differ, [(i, steps[i], direct[i], through[i]) for i in differ[:3]])


# ---- a field left in the middle of a word


@contextlib.contextmanager
def stopped(pids):
    assert pids
    for pid in pids:
        os.kill(pid, signal.SIGSTOP)
    try:
        yield
    finally:
        for pid in pids:
            os.kill(pid, signal.SIGCONT)


def both(ib, first, second):
    """Two fields, the first of them in focus. IBus passes over the FocusIn of one that never said FocusOut, and what
    came late would then go into neither."""
    t = ib.field(**first)
    t.leave()
    other = ib.field(**second)
    other.leave()
    t.call("FocusIn")
    return t, other


@case()
def leaving_the_field_leaves_what_was_on_show_once(ib):
    for commits in (False, True):
        t, other = both(ib, dict(commits=commits), dict(program="gtk3-im:kate"))
        t.type("nihao")
        # ours is held till IBus has gone on to the next, where what it says of the one before would go: sooner, IBus drops
        # it. A second commit is dropped by `outrun` here, so only a build with neither guard is red
        with stopped(programs()):
            t.leave(other)
        f.pump(0.3)
        same((t.text, t.preedit, other.text), ("ni hao", "", ""), f"commits={commits}")
        other.type("ni ")
        same((t.text, other.text), ("ni hao", "你"))
        other.leave()


@case()
def a_click_in_the_text_and_another_input_method_leave_it_once_too(ib):
    t = ib.field()
    t.type("nihao")
    t.call("Reset")
    f.pump()
    same((t.text, t.preedit, t.candidates), ("ni hao", "", []))
    t.type("ni ")
    same(t.text, "ni hao你")


@case()
def either_shift_puts_the_letters_in_and_turns_to_english_and_back(ib):
    t = ib.field()
    t.type("nihao")
    t.events.clear()
    t.tap(f.SHIFT_L)
    f.pump()
    same((t.events, t.preedit, t.im()), ([("commit", "nihao")], "", "youmo"))
    same(t.menu["英文"][2], "英")
    t.type("ab ")
    t.tap(f.SHIFT_R)
    t.type("hao ")
    same(t.text, "nihaoab 好")
    same(t.menu["中文"][2], "中")
    # held long, it is none tapped
    t.key(f.SHIFT_L)
    time.sleep(0.6)
    t.key(f.SHIFT_L, f.SHIFT, up=True)
    t.type("ni ")
    same(t.text, "nihaoab 好你")


# ---- what is learned


@case()
def a_word_picked_in_an_ordinary_field_is_kept_over_an_engine_that_dies(ib):
    t = ib.field()
    before = ib.learned()
    word = teach(t)
    holds(f.wait(lambda: ib.learned() != before, 5), "nothing kept")
    f.kill_engine()
    t.get_ready()
    same(place(t, word), 0, word)


QUIET = [("private", (0, PRIVATE), "gtk3-im:gedit"), ("terminal", (TERMINAL, 0), "gnome-shell"),
         ("terminal by its name", (0, 0), "gtk4-im:kgx"), ("unknown", (0, 0), "gtk3-im:"), ("XIM's", (0, 0), "xim"),
         ("our own settings", (0, 0), "gtk3-im:youmo-settings")]


@case()
def nothing_is_kept_of_what_is_typed_where_it_is_not_to_be(ib):
    t = ib.field()
    t.type("ni ")
    # what an engine writes as it goes on: the state of an ordinary field typed in before
    f.pump(1.5)
    t.leave()
    wrong = []
    for name, kind, program in QUIET:
        t = ib.field(kind, program)
        f.pump(1.2)
        before = ib.learned()
        word = teach(t)
        same(len(t.text), 2 * len(word), name)
        f.pump(2.5)
        after = ib.learned()
        changed = sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))
        if changed:
            wrong.append((name, changed))
        t.leave()
    for kind in ((PASSWORD, 0), (PIN, 0), (0, HIDDEN)):
        before = ib.learned()
        t = ib.field(kind)
        t.type("shishi3shishi3")
        f.pump(2.5)
        same((t.text, t.preedit), ("shishi3shishi3", ""), f"{kind}")
        if ib.learned() != before:
            wrong.append((kind, "changed"))
        t.leave()
    same(wrong, [], "written")


@case()
def a_word_learned_in_fcitx5_is_first_here_and_both_at_once_spoil_nothing(ib):
    if not os.path.exists("/usr/bin/fcitx5"):
        raise h.NotHere("no fcitx5")
    t = ib.field()
    # the same user's, in the same session: they find the one engine
    script = f"{ib.home}/fcitx5"
    with open(script, "w") as s:
        s.write(f"#!/bin/sh\nexec fcitx5 --disable=ibusfrontend,waylandim 2>>{ib.log_path}\n")
    os.chmod(script, 0o755)
    fcitx5 = subprocess.Popen([script], env={**os.environ, **ib.where})
    try:
        holds(f.wait(lambda: ib._owned("org.fcitx.Fcitx5")), "fcitx5 is not up")
        ib.ready = False
        other = f.Field(ib, SHOWS, "gedit")
        word = teach(other)
        same((place(t, word), len(f.pids())), (0, 1), word)
        for turn in range(30):
            for field, letters in ((t, "nihao "), (other, "zhongguo "), (t, "shijie "), (other, "women ")):
                field.type(letters)
        same((t.text, other.text[len(word) * 2:]), ("你好世界" * 30, "中国我们" * 30))
        f.pump(2)
        f.kill_engine()
        t.get_ready()
        same(place(t, word), 0, "after another engine read the file")
        holds("damaged" not in ib.engine_log() and not [n for n in ib.learned() if "bad" in n or "broken" in n], ib.engine_log())
    finally:
        fcitx5.terminate()
        fcitx5.wait(10)


@case(tap=True)
def the_engine_is_told_what_the_field_is_and_the_text_before_the_cursor(ib):
    for kind, program, said in (((0, 0), "gtk3-im:gedit", " program"), ((TERMINAL, 0), "gnome-shell", " terminal"),
                                ((URL, 0), "gnome-shell", " program address"), ((0, 0), "xim", " unknown"),
                                ((0, PRIVATE), "gnome-shell", " program private")):
        t = ib.field(kind, program, SHOW | TELLS)
        ib.calls()
        t.leave()
        t.call("FocusIn")
        # IBus tells of no text that is as the one of the field before
        t.holds(f"我在{said}你好")
        t.type("n")
        calls = ib.calls()
        same([re.sub(r"\d+", "", c, count=1).replace("focus ", "", 1) for c in calls if c.startswith("focus ") and "none" not in c][-1:], [said])
        # as with fcitx5: an address is read as well, and no terminal, no private field and none of an unknown program's
        told = [c.split(" ", 2)[2] for c in calls if c.startswith("before ")]
        same(bool(told), said in (" program", " program address"), f"{program} {kind} {told}")
        t.tap(f.ESCAPE)
        t.leave()


@case()
def another_program_on_ibuss_bus_makes_no_ordinary_field_of_a_passwords(ib):
    t = ib.field()
    t.type("ni ")
    f.pump(1.5)
    t.leave()
    before = ib.learned()
    t = ib.field((PASSWORD, 0))
    other = Gio.DBusConnection.new_for_address_sync(
        ib._address(), Gio.DBusConnectionFlags.AUTHENTICATION_CLIENT | Gio.DBusConnectionFlags.MESSAGE_BUS_CONNECTION, None, None)
    refused = 0
    # each of the engines there may be
    for number in range(1, 9):
        try:
            other.call_sync("io.github.sraw.youmo.IBus", f"/org/freedesktop/IBus/Engine/{number}",
                            "org.freedesktop.DBus.Properties", "Set",
                            GLib.Variant("(ssv)", ("org.freedesktop.IBus.Engine", "ContentType", GLib.Variant("(uu)", (0, 0)))),
                            None, 0, 5000)
        except GLib.Error as e:
            refused += "AccessDenied" in e.message
    t.type("shishi3shishi3")
    f.pump(2.5)
    same((refused, t.text, t.preedit, ib.learned() == before), (8, "shishi3shishi3", "", True))


@case()
def a_field_that_turns_into_a_passwords_has_the_letters_taken_off_at_once(ib):
    t = ib.field()
    t.type("ni ")
    f.pump(1.5)
    before = ib.learned()
    t.events.clear()
    t.type("nihao")
    t.kind((PASSWORD, 0))
    f.pump(0.3)
    same(t.preedit, "")
    t.call("Reset")
    f.pump()
    same((t.text, t.events), ("你", []))
    t.type("shishi3shishi3")
    f.pump(2.5)
    same((t.text, t.preedit, ib.learned() == before), ("你shishi3shishi3", "", True))


@case()
def a_field_said_to_be_ordinary_as_it_is_left_keeps_the_letters_and_the_next_is_a_passwords_still(ib):
    t = ib.field((0, PRIVATE), "gnome-shell")
    t.type("nihao")
    # GNOME has one context for all, and leaves a field so
    t.kind((0, 0))
    t.call("Reset")
    t.leave()
    same((t.text, t.preedit), ("ni hao", ""))
    t.kind((PASSWORD, 0))
    t.call("FocusIn")
    t.type("ni ")
    same((t.text, t.preedit), ("ni haoni ", ""))


@case()
def what_a_slow_engine_answers_does_not_go_into_the_next_field(ib):
    t, other = both(ib, {}, dict(kind=(PASSWORD, 0), program="gtk3-im:kate"))
    t.type("nihao")
    with stopped(f.pids()):
        # asked for and not waited for, as a program does
        ib.ibus.call("org.freedesktop.IBus", t.path, "org.freedesktop.IBus.InputContext", "ProcessKeyEvent",
                     GLib.Variant("(uuu)", (ord(" "), 57, 0)), None, 0, 20000, None, None)
        f.pump(0.05)
        t.call("FocusOut")
        other.call("FocusIn")
    f.pump(1)
    same((t.text, other.text, other.preedit, other.candidates), ("ni hao", "", "", []))


# ---- an engine in trouble


@case()
def an_engine_that_dies_loses_and_doubles_no_letter_and_is_back_in_three_seconds(ib):
    t = ib.field()
    t.type("niha")
    f.kill_engine()
    died = time.monotonic()
    t.type("o ")
    same((t.text, t.preedit), ("nihao ", ""))
    t.get_ready()
    took = time.monotonic() - died
    print(f"    Chinese again after {took:.2f} s")
    t.type("nihao ")
    same(t.text, "你好")
    holds(took < 3, f"{took:.2f} s")


@case()
def an_engine_that_hangs_costs_one_wait_and_types_nothing_after(ib):
    t = ib.field()
    t.type("niha")
    for pid in f.pids():
        os.kill(pid, signal.SIGSTOP)
    waits, began = [], time.monotonic()
    for c in "o ni hao ":
        t.key(ord(c))
        waits.append(t.took_ms)
        t.key(ord(c), up=True)
    print("    waited", [round(w) for w in waits], "ms")
    f.pump(5 - (time.monotonic() - began))
    for pid in f.pids():
        os.kill(pid, signal.SIGCONT)
    f.pump(1)
    same((t.text, t.preedit), ("nihao ni hao ", ""))
    same((sum(w > 100 for w in waits), max(waits) < 450), (1, True))
    t.get_ready()
    t.type("nihao ")
    same(t.text, "你好")


@case(pack=False)
def without_the_text_pack_why_is_said_and_goes_by_itself(ib):
    ib.ready = True
    t = ib.field()
    # a word each: one begun before the engine is there goes on without it
    holds(f.wait(lambda: t.type(" n") or t.above, 20), "never said")
    t.type("i ")
    holds("还没有文字包" in t.above, t.above)
    f.pump(8.5)
    same((t.above, t.text.replace(" n", "")), ("", "i "))


@case(pack=False)
def an_engine_that_cannot_run_is_tried_three_times_and_the_user_is_told_why(ib):
    f.pump(1)
    f.kill_engine()
    subprocess.run(["rm", "-rf", ib.data], check=True)
    # a file in the folder's place
    open(ib.data, "w").close()
    ib.ready = True
    t = ib.field()
    said = h.type_on(ib, t, 25)
    print(f"    started {starts(ib)} times; said {set(said)}")
    same((starts(ib), {"数据文件夹建不了" in s for s in said}), (3, {True}))
    same(set(t.text), set("ni "))


# ---- the menu, and the program itself


@case()
def the_menu_is_the_engines_and_there_before_anything_is_typed(ib):
    ib.ready = True
    t = ib.field()
    holds(f.wait(lambda: "设置…" in t.menu), "no lines")
    same([t.menu[w][1] for w in ("全角", "繁體", "中文标点")], [False, False, True])
    t.click("繁體")
    same(t.menu["繁體"][1], True)
    t.type("guojia ")
    same(t.text, "國家")
    t.click("繁體")
    # GNOME's sign for the input method
    same(list(t.menu.values())[0], ("InputMode", False, "中"))
    t.click("中文")
    same(list(t.menu.values())[0], ("InputMode", False, "英"))
    t.type("ni ")
    same(t.text, "國家ni ")
    t.click("英文")
    t.type("ni ")
    same(t.text, "國家ni 你")


@case()
def ours_ends_with_ibus_and_one_serves_every_field(ib):
    for name in ("gedit", "kate", "mousepad"):
        ib.field(program=f"gtk3-im:{name}").type("ni ")
    same(len(programs()), 1)
    ib.stop()
    holds(f.wait(lambda: not programs(), 5), "it runs on")


@case()
def ours_leaves_no_core(ib):
    ib.field().type("ni ")
    # the user may read this link of each program of theirs that may leave one, as of IBus itself
    holds(os.readlink(f"/proc/{ib.process.pid}/exe").endswith("ibus-daemon"), "nothing can be told here")
    ours, = programs()
    try:
        may = os.readlink(f"/proc/{ours}/exe")
    except PermissionError:
        may = None
    holds(may is None, "it may leave one")


@case()
def an_ibus_that_runs_has_it_once_it_is_restarted_after_the_package_came(ib):
    file = "/usr/share/ibus/component/youmo.xml"
    os.rename(file, "/tmp/youmo.xml")
    try:
        ib.stop()
        ib.start()
        same(ib.lists_us(), False)
        os.rename("/tmp/youmo.xml", file)
        f.pump(1)
        same(ib.lists_us(), False, "it looked by itself")
        ib.stop()
        ib.start()
        same(ib.lists_us(), True)
        t = ib.field()
        t.type("nihao ")
        same(t.text, "你好")
    finally:
        if not os.path.exists(file):
            os.rename("/tmp/youmo.xml", file)


@case()
def the_settings_first_page_says_whether_it_is_on_here(ib):
    env = {**ib.where, "XDG_CURRENT_DESKTOP": "X", "GSETTINGS_BACKEND": "keyfile"}
    general = ["org.freedesktop.ibus.general", "preload-engines"]

    def page(engines, **more):
        subprocess.run(["gsettings", "set", *general, engines], env={**os.environ, **env}, check=True)
        said = told({**env, **more})
        return said["ibus"], said["enabled"], names(said)
    same(page("['xkb:us::eng']"), (True, False, ["off"]))
    same(page("['xkb:us::eng', 'youmo']"), (True, True, []))
    # one that hangs
    os.kill(ib.process.pid, signal.SIGSTOP)
    try:
        began = time.monotonic()
        same(page("['youmo']"), (True, False, ["silent"]))
        holds(time.monotonic() - began < 6, "waited for too long")
    finally:
        os.kill(ib.process.pid, signal.SIGCONT)
    ib.stop()
    holds("stopped" in page("['youmo']")[2], "no IBus")


@case()
def a_key_over_ibus_is_short(ib):
    t = ib.field()
    trips = []
    for _ in range(60):
        for c in "nihao ":
            t.key(ord(c))
            trips.append(t.took_ms)
            t.key(ord(c), up=True)
    trips.sort()
    print(f"    p50 {trips[len(trips) // 2]:.2f} ms, p99 {trips[len(trips) * 99 // 100]:.2f} ms, most {trips[-1]:.2f} ms")
    holds(trips[len(trips) * 99 // 100] < 60, trips[-5:])


if __name__ == "__main__":
    sys.exit(h.main(sys.argv[1:]))

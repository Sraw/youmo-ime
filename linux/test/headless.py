#!/usr/bin/env python3
"""The addon in a real fcitx5 without a screen, the stand-in's toy engine behind it. In a container: see README.md."""
import os
import signal
import statistics
import subprocess
import sys
import tempfile

from gi.repository import GLib

import field as f

CASES = []
# fcitx5's default, said because deepin's has none
LEFT_SHIFT = "[Hotkey]\n[Hotkey/AltTriggerKeys]\n0=Shift_L\n"


def case(config="", echo=False):
    def add(run):
        CASES.append((run, config, echo))
        return run
    return add


def same(got, want, what=""):
    if got != want:
        raise AssertionError(f"{what} got {got!r}, want {want!r}")


@case()
def a_word_is_typed(fc):
    t = fc.field()
    t.type("nihao")
    same((t.preedit, t.preedit_cursor, t.text), ("ni hao", 6, ""))
    t.type(" ")
    same((t.text, t.preedit), ("你好", ""))
    t.type("nihao3")
    same(t.text, "你好尼")


@case()
def the_cursor_stands_where_the_engine_says(fc):
    t = fc.field()
    t.type("lv")
    # fcitx5 counts bytes: 4, 3 and 1 of them
    same((t.preedit, t.preedit_cursor), ("𠮷好lv", 8))


@case()
def keys_nobody_takes_are_the_programs(fc):
    t = fc.field()
    same(t.tap(ord("a"), f.CONTROL), False)
    same(t.tap(f.BACKSPACE), False)
    t.type("1")
    same(t.text, "1")


@case()
def the_cursor_goes_between_a_pair(fc):
    t = fc.field()
    t.type("(")
    f.pump()
    t.type("ni ")
    same(t.text, "（你）")


@case()
def leaving_the_field_puts_the_letters_in_once_without_spaces(fc):
    t = fc.field()
    t.type("nihao")
    t.call("FocusOut")
    f.pump()
    same([e for e in t.events], [("commit", "nihao")])
    same(t.preedit, "")


@case()
def a_program_that_commits_by_itself_gets_nothing_from_us(fc):
    t = fc.field(f.PREEDIT | f.CLIENT_UNFOCUS_COMMIT)
    t.type("nihao")
    t.call("FocusOut")
    f.pump()
    same(t.events, [])


@case()
def a_program_that_shows_no_composition_gets_the_letters_from_us(fc):
    t = fc.field(0)
    t.type("nihao")
    t.call("FocusOut")
    f.pump()
    same(t.events, [("commit", "nihao")])


@case(config=LEFT_SHIFT)
def left_shift_turns_to_the_keyboard_and_back_with_the_letters_in(fc):
    t = fc.field()
    t.type("nihao")
    t.tap(f.SHIFT_L)
    f.pump()
    same((t.text, t.im()), ("nihao", "keyboard-us"))
    t.tap(f.SHIFT_L)
    same(t.im(), "youmo")
    t.type("ni ")
    same(t.text, "nihao你")


@case(config=LEFT_SHIFT)
def fcitx5s_shift_leaves_none_of_the_shifts_to_the_engine(fc):
    t = fc.field()
    fc.calls()
    t.tap(f.SHIFT_R)
    t.key(f.SHIFT_L)
    t.key(ord("A"), f.SHIFT)
    t.key(ord("A"), f.SHIFT, up=True)
    t.key(f.SHIFT_L, f.SHIFT, up=True)
    same([c.split()[3] for c in fc.calls() if c.startswith("key")], ["sym=41", "sym=41"])
    same(t.im(), "youmo")


@case(config="[Hotkey]\nAltTriggerKeys=\n")
def without_fcitx5s_shift_both_go_to_the_engine(fc):
    t = fc.field()
    fc.calls()
    t.tap(f.SHIFT_L)
    t.tap(f.SHIFT_R)
    same([c.split(" ", 2)[2].split(" code")[0] for c in fc.calls() if c.startswith("key")],
         ["down sym=ffe1 states=0", "up sym=ffe1 states=1", "down sym=ffe2 states=0", "up sym=ffe2 states=1"])


@case()
def control_and_space_turns_to_the_keyboard_with_the_letters_in(fc):
    t = fc.field()
    t.type("nihao")
    fc.calls()
    t.tap(ord(" "), f.CONTROL)
    f.pump()
    same((t.text, t.im()), ("nihao", "keyboard-us"))
    same([c for c in fc.calls() if "sym=20 " in c], [])


@case()
def fcitx5s_own_punctuation_and_characters_change_nothing_of_ours(fc):
    if not os.path.exists("/usr/share/fcitx5/inputmethod/pinyin.conf"):
        print("   none of them on this system")
        return
    fc.close()
    fc = f.Fcitx(others=["pinyin"])
    t = fc.field()
    # its own pinyin brings them in
    fc.control("SetCurrentIM", GLib.Variant("(s)", ("pinyin",)))
    t.type("ni ")
    fc.control("SetCurrentIM", GLib.Variant("(s)", ("youmo",)))
    t.text, t.at = "", 0
    try:
        there = [a for a in ("punctuation", "chttrans", "fullwidth") if f"Loaded addon {a}" in fc.log()]
        print("   loaded:", *there)
        same("punctuation" in there, True)
        _ours_alone(fc, t)
    finally:
        fc.close()


def _ours_alone(fc, t):
    fc.calls()
    t.tap(ord("."), f.CONTROL)
    t.tap(ord("F"), f.CONTROL | f.SHIFT)
    same(len([c for c in fc.calls() if c.startswith("key") and " down " in c]), 2)
    t.type("zhongwen ,")
    same(t.text, "中文,")


@case()
def the_engine_is_told_what_the_field_is(fc):
    for capability, program, want in [
        (f.PREEDIT, "gedit", "program"),
        (f.PREEDIT, "", "unknown"),
        (f.PREEDIT | f.TERMINAL, "foot", "terminal"),
        (f.PREEDIT | f.SENSITIVE, "chromium", "program private"),
        (f.PREEDIT | f.URL, "chromium", "program address"),
    ]:
        fc.calls()
        fc.field(capability, program)
        same([c.split(" ", 2)[2] for c in fc.calls() if c.startswith("focus") and "none" not in c][-1], want, program)


@case()
def a_field_that_turns_private_is_told_again(fc):
    t = fc.field()
    fc.calls()
    t.kind(f.PREEDIT | f.SENSITIVE)
    same([c.split(" ", 2)[2] for c in fc.calls()], ["program private"])


@case()
def a_password_never_reaches_the_engine(fc):
    t = fc.field()
    t.type("ni")
    t.kind(f.PREEDIT | f.PASSWORD)
    fc.calls()
    t.type("nihao")
    same([c for c in fc.calls() if c.startswith("key")], [])
    same(t.text, "nihao")


@case(config="[Behavior]\nAllowInputMethodForPassword=True\n")
def a_password_the_user_lets_us_have_is_said_to_be_one(fc):
    if subprocess.run(["fcitx5", "--version"], capture_output=True, text=True).stdout.startswith("5.0."):
        print("   5.0 has no such setting: a password is never ours there")
        return
    fc.calls()
    fc.field(f.PREEDIT | f.PASSWORD)
    same([c.split(" ", 2)[2] for c in fc.calls() if c.startswith("focus")][-1], "program secret")


@case()
def fields_do_not_mix(fc):
    one, two = fc.field(), fc.field()
    two.type("ni")
    one.call("FocusIn")
    one.type("zhongwen ")
    # a fcitx5 of before focus groups for these fields lets both have the focus
    two.call("FocusOut")
    f.pump()
    same((one.text, two.text), ("中文", "ni"))


@case(echo=True)
def an_engine_that_dies_loses_and_doubles_no_letter(fc):
    t = fc.field()
    t.type("niha")
    fc.echo.kill()
    t.type("o ")
    same((t.text, t.preedit), ("nihao ", ""))


@case(echo=True)
def an_engine_that_hangs_costs_one_wait(fc):
    t = fc.field()
    t.type("niha")
    fc.echo.send_signal(signal.SIGSTOP)
    waits = []
    for c in "o ni":
        t.key(ord(c))
        waits.append(t.took_ms)
        t.key(ord(c), up=True)
    print("   waited", [round(w) for w in waits], "ms")
    same((t.text, sum(w > 100 for w in waits), max(waits) < 200), ("nihao ni", 1, True))


@case(echo=True)
def a_trip_to_the_engine_is_short(fc):
    t = fc.field()
    whole = []
    for _ in range(400):
        for c in "nihao ":
            t.key(ord(c))
            whole.append(t.took_ms)
            t.key(ord(c), up=True)
    trips = sorted(int(c.split()[1]) for c in fc.calls() if c.startswith("trip"))
    for name, all_ in ("socket", [n / 1000 for n in trips]), ("key over D-Bus", sorted(whole)):
        print(f"   {name}: p50 {statistics.median(all_):.3f} ms, p99 {all_[len(all_) * 99 // 100]:.3f} ms, "
              f"most {all_[-1]:.3f} ms, {len(all_)} of them")
    same((statistics.median(trips) < 500, trips[len(trips) * 99 // 100] < 5000), (True, True))


def run(one, config, echo):
    env, other = {}, None
    if echo:
        path = tempfile.mktemp(prefix="echo-")
        other = subprocess.Popen(["youmo-echo", path])
        f.wait(lambda: os.path.exists(path))
        env["YOUMO_ECHO"] = path
    fc = f.Fcitx(config, env)
    fc.echo = other
    try:
        one(fc)
    finally:
        log = fc.log()
        fc.close()
        if other:
            other.kill()
        for line in log.splitlines():
            if "youmo" in line and "ailed" in line or "rash" in line:
                print("  ", line)


if __name__ == "__main__":
    chosen = [c for c in CASES if len(sys.argv) < 2 or sys.argv[1] in c[0].__name__]
    failed = 0
    for one, config, echo in chosen:
        try:
            run(one, config, echo)
            print("ok  ", one.__name__, flush=True)
        except Exception as e:  # a case that breaks is a case that fails, and the others still run
            failed += 1
            print("FAIL", one.__name__, "-", e, flush=True)
    print(f"{len(chosen) - failed} of {len(chosen)} pass")
    sys.exit(failed > 0 or not chosen)

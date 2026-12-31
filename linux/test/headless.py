#!/usr/bin/env python3
"""The addon in a real fcitx5 without a screen, the engine and the text pack behind it. In a container: see README.md."""
import os
import re
import signal
import socket
import statistics
import subprocess
import sys
import time

from gi.repository import GLib

import field as f

CASES = []
# fcitx5's default, said because deepin's has none
LEFT_SHIFT = "[Hotkey]\n[Hotkey/AltTriggerKeys]\n0=Shift_L\n"
NO_SHIFT = "[Hotkey]\nAltTriggerKeys=\n"
NO_KEYS = "[Hotkey]\n" + "".join(f"{name}=\n" for name in (
    "TriggerKeys", "AltTriggerKeys", "EnumerateForwardKeys", "EnumerateBackwardKeys", "EnumerateGroupForwardKeys",
    "EnumerateGroupBackwardKeys", "ActivateKeys", "DeactivateKeys", "TogglePreedit"))
PINYIN, ENGLISH = "engine-pinyin", "keyboard-us"
SHOWS = f.PREEDIT | f.CLIENT_SIDE


def case(**fcitx):
    def add(run):
        CASES.append((run, fcitx))
        return run
    return add


def same(got, want, what=""):
    if got != want:
        raise AssertionError(f"{what} got {got!r}, want {want!r}")


def holds(is_so, what):
    if not is_so:
        raise AssertionError(what)


class NotHere(Exception):
    """What the case is of is not on this system: neither passed nor failed."""


def old():
    """5.0.21's, which lacks a few of the later settings."""
    return subprocess.run(["fcitx5", "--version"], capture_output=True, text=True).stdout.startswith("5.0.")


# ---- typing


@case()
def a_word_is_typed(fc):
    t = fc.field(SHOWS)
    t.type("nihao")
    same((t.preedit, t.preedit_cursor, t.text), ("ni hao", 6, ""))
    same(t.candidates[0][1].split()[0], "你好")
    t.type(" ")
    same((t.text, t.preedit, t.candidates), ("你好", "", []))


@case()
def the_cursor_stands_where_the_engine_says(fc):
    t = fc.field(SHOWS)
    t.type("nihao")
    for _ in range(6):
        words = [c[1].split()[0] for c in t.candidates]
        if "你" in words:
            break
        t.type("=")
    t.type(str(words.index("你") + 1))
    # fcitx5 counts bytes, three for the first of these
    same((t.preedit.replace(" ", ""), t.preedit_cursor), ("你hao", len(t.preedit.encode())))
    t.tap(f.LEFT)
    f.pump()
    same(t.preedit_cursor, len(t.preedit.encode()) - 1)


@case()
def keys_nobody_takes_are_the_programs(fc):
    t = fc.field()
    same(t.tap(ord("a"), f.CONTROL), False)
    same(t.tap(f.BACKSPACE), False)
    t.type("1")
    same(t.text, "1")


# no page of the settings has it: a backup brings it
@case(files={"data/youmo/host-config/conf/punctuation.conf": "TypePairedPunctuationsTogether=True\n"})
def the_cursor_goes_between_a_pair(fc):
    t = fc.field()
    t.tap(ord('"'), f.SHIFT)
    f.pump()
    same((t.text, t.at), ("“”", 1))
    t.type("ni ")
    same(t.text, "“你”")


@case()
def a_long_word_by_every_key_of_a_page(fc):
    t = fc.field(SHOWS)
    t.type("shi")
    first = [c[1] for c in t.candidates]
    t.type("=")
    second = [c[1] for c in t.candidates]
    holds(first and second and first != second, (first, second))
    t.type("-")
    same([c[1] for c in t.candidates], first)
    t.type("3")
    same(t.text, first[2].split()[0])


# ---- a field left in the middle of a word


@case()
def leaving_the_field_puts_the_letters_in_once_without_spaces(fc):
    t = fc.field()
    t.type("nihao")
    t.call("FocusOut")
    f.pump()
    same(t.events, [("commit", "nihao")])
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
    fc.field()
    t = fc.field(0)
    t.type("nihao")
    t.call("FocusOut")
    f.pump()
    same((t.events, t.preedit), ([("commit", "nihao")], ""))


@case(config=LEFT_SHIFT)
def left_shift_turns_to_the_keyboard_and_back_with_the_letters_in(fc):
    t = fc.field()
    t.type("nihao")
    t.tap(f.SHIFT_L)
    f.pump()
    same((t.text, t.im()), ("nihao", "keyboard-us"))
    t.type("abc")
    t.tap(f.SHIFT_L)
    same(t.im(), "youmo")
    t.type("ni ")
    same(t.text, "nihaoabc你")


@case()
def control_and_space_turns_to_the_keyboard_with_the_letters_in(fc):
    t = fc.field()
    t.type("nihao")
    t.tap(ord(" "), f.CONTROL)
    f.pump()
    same((t.text, t.im()), ("nihao", "keyboard-us"))


@case()
def the_programs_own_end_of_a_composition_drops_it(fc):
    t = fc.field()
    t.type("nihao")
    t.call("Reset")
    f.pump()
    same((t.preedit, t.text), ("", ""))
    t.type("ni ")
    same(t.text, "你")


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


# ---- Shift and shortcuts, in fcitx5's default settings and without its Shift


@case(config=LEFT_SHIFT, tap=True)
def fcitx5s_shift_leaves_none_of_the_shifts_to_the_engine(fc):
    t = fc.field()
    fc.calls()
    t.tap(f.SHIFT_R)
    t.key(f.SHIFT_L)
    t.key(ord("A"), f.SHIFT)
    t.key(ord("A"), f.SHIFT, up=True)
    t.key(f.SHIFT_L, f.SHIFT, up=True)
    f.pump()
    same([c.split()[3] for c in fc.calls() if c.startswith("key")], ["sym=41", "sym=41"])
    same(t.im(), "youmo")


@case(config=LEFT_SHIFT)
def right_shift_changes_nothing_where_fcitx5_has_the_left(fc):
    t = fc.field()
    t.tap(f.SHIFT_R)
    t.type("ni ")
    t.tap(f.SHIFT_R)
    t.type("hao ")
    same(t.text, "你好")


@case(config=LEFT_SHIFT)
def a_shift_held_over_a_letter_turns_nothing(fc):
    t = fc.field()
    t.type("ni ")
    for held in (f.SHIFT_L, f.SHIFT_R):
        t.key(held)
        t.key(ord("A"), f.SHIFT)
        t.key(ord("A"), f.SHIFT, up=True)
        t.key(held, f.SHIFT, up=True)
        t.tap(f.ESCAPE)
        f.pump()
    same(t.im(), "youmo")
    t.type("ni ")
    same(t.text.replace("A", ""), "你你")


@case(config=NO_SHIFT)
def without_fcitx5s_shift_either_turns_the_engine_to_english_and_back(fc):
    t = fc.field()
    t.type("ni")
    t.tap(f.SHIFT_L)
    t.type("ab ")
    t.tap(f.SHIFT_R)
    t.type("hao ")
    same((t.text, t.im()), ("niab 好", "youmo"))


@case(config=NO_SHIFT)
def a_shift_held_long_turns_nothing(fc):
    t = fc.field()
    t.key(f.SHIFT_L, at=1000)
    t.key(f.SHIFT_L, f.SHIFT, up=True, at=2000)
    t.type("ni ")
    same(t.text, "你")
    t.key(f.SHIFT_L, at=3000)
    t.key(f.SHIFT_L, f.SHIFT, up=True, at=3100)
    t.type("ni ")
    same(t.text, "你ni ", "held for a moment")


@case(config=LEFT_SHIFT, alone=True)
def the_only_input_method_there_has_the_left_shift_itself(fc):
    t = fc.field()
    t.type("ni ")
    t.tap(f.SHIFT_L)
    t.type("ab ")
    t.tap(f.SHIFT_L)
    t.type("hao ")
    same((t.text, t.im()), ("你ab 好", "youmo"))


@case(tap=True)
def control_and_space_never_reaches_the_engine(fc):
    t = fc.field()
    fc.calls()
    t.tap(ord(" "), f.CONTROL)
    f.pump()
    t.tap(ord(" "), f.CONTROL)
    t.type("n")
    # the key let go after the turn back may be ours
    same([c.split()[3] for c in fc.calls() if c.startswith("key") and " down " in c], ["sym=6e"])


@case(config=NO_KEYS)
def the_keys_of_the_shared_script_do_what_they_do_with_no_fcitx5_between(fc):
    steps = script()
    t = fc.field(SHOWS)
    # as new as the one told directly
    t.call("FocusOut")
    f.kill_engine()
    again(fc)
    t.call("FocusIn")
    t.get_ready()
    through, waits = [], []
    for sym, states, up, repeat, at in steps:
        t.events.clear()
        taken = t.key(sym, states, up, repeat, at)
        waits.append(t.took_ms)
        f.pump(0.004)
        commit = "".join(e[1] for e in t.events if e[0] == "commit")
        through.append((str(int(taken)), commit, t.preedit, " ".join(a.strip() + b for a, b in t.candidates)))
    t.call("FocusOut")
    f.kill_engine()
    again(fc)
    run = fc.where["XDG_RUNTIME_DIR"] + "/youmo"
    engine = subprocess.Popen([f.ENGINE], env={**os.environ, **fc.where})
    # what the wait for the engine typed there
    first = [(ord("n"), 0, False, False, 1), (ord("n"), 0, True, False, 2), (f.BACKSPACE, 0, False, False, 3),
             (f.BACKSPACE, 0, True, False, 4)]
    lines = "".join(f"{sym} {states} {f._CODES[sym]} {int(up)} {int(repeat)} {at}\n"
                    for sym, states, up, repeat, at in first + steps)
    told = subprocess.run(["/tests/direct", run, fc.data], input=lines, capture_output=True, text=True)
    engine.kill()
    holds(told.returncode == 0, told.stderr)
    direct = [tuple(line.split("\t")) for line in told.stdout.split("\n")[len(first):-1]]
    same(len(direct), len(through))
    differ = [i for i, (a, b) in enumerate(zip(direct, through)) if a != b]
    print(f"    {len(steps)} steps, {sum(d[2] != '' for d in direct)} with a composition, "
          f"{sum(d[1] != '' for d in direct)} that put text in; {len(differ)} differ")
    if differ:
        slow = max(range(len(waits)), key=waits.__getitem__)
        print(f"    the longest a key took: {waits[slow]:.0f} ms, at step {slow}")
        for i in range(max(0, differ[0] - 30), differ[0] + 2):
            print("   ", i, steps[i], direct[i], through[i], f"{waits[i]:.0f} ms")
    holds(not differ, [(i, steps[i], direct[i], through[i]) for i in differ[:3]])


@case(config=NO_KEYS)
def a_display_that_hangs_makes_no_copy_wait_longer_than_a_key_does(fc):
    fc.field().call("FocusOut")
    f.kill_engine()
    os.makedirs("/tmp/.X11-unix", exist_ok=True)
    # one that takes whoever comes and never says a word
    hangs = socket.socket(socket.AF_UNIX)
    hangs.bind("/tmp/.X11-unix/X9")
    hangs.listen(8)
    engine = subprocess.Popen([f.ENGINE], env={**os.environ, **fc.where, "DISPLAY": ":9", "WAYLAND_DISPLAY": ""})
    try:
        lines = [f"{sym} 0 {f._CODES[sym]} {up} 0 {i}" for i, (sym, up) in enumerate((ord(c), up) for c in "ni" for up in (0, 1))]
        told = subprocess.run(["/tests/direct", fc.where["XDG_RUNTIME_DIR"] + "/youmo", fc.data], input="\n".join([*lines, "copy"]),
                              capture_output=True, text=True, timeout=60)
        holds(told.returncode == 0, told.stderr)
        same(told.stdout.splitlines()[-1], "没复制成，再试一次\tni")
    finally:
        engine.kill()
        engine.wait()
        hangs.close()
        os.remove("/tmp/.X11-unix/X9")


def again(fc):
    """What was learned put away, as if nothing had been typed."""
    for name in os.listdir(fc.data):
        if name not in ("packs", "settings.json"):
            subprocess.run(["rm", "-rf", f"{fc.data}/{name}"], check=True)


def script():
    """parity/keys/hardware-keys-in.txt's keys: `down <key> <ctrl> <shift> <alt> <repeat> <ms after>`, `up <key> <ms after>`."""
    syms = {"SHIFT": f.SHIFT_L, "CTRL": f.CONTROL_L, "SPACE": ord(" ")}
    own = {f.SHIFT_L: f.SHIFT, f.CONTROL_L: f.CONTROL}
    steps, at, held, other, letters = [], 100_000, set(), ord("n"), 0
    for line in open("hardware-keys-in.txt"):
        what, *rest = line.split()
        if what not in ("down", "up"):
            continue
        at += int(rest[-1])
        if rest[0] == "OTHER" and what == "down":
            other, letters = ord("nihao"[letters % 5]), letters + 1
        sym = syms.get(rest[0], other)
        if what == "down":
            ctrl, shift, alt, repeat = (r == "1" for r in rest[1:5])
            states = f.CONTROL * ctrl | f.SHIFT * shift | f.ALT * alt
            held.add(sym)
            steps.append((sym, states & ~own.get(sym, 0), False, repeat, at))
        else:
            steps.append((sym, sum(own.get(h, 0) for h in held | {sym}), True, False, at))
            held.discard(sym)
    return steps


@case(config=NO_SHIFT, settings={"input_methods": [PINYIN, "engine-wubi", ENGLISH]})
def the_computers_shortcuts(fc):
    t = fc.field(SHOWS)
    both = f.CONTROL | f.SHIFT
    t.tap(ord("F"), both)
    t.type("guojia ")
    same(t.text, "國家", "traditional")
    t.tap(ord("F"), both)
    t.tap(ord("."), f.CONTROL)
    t.type(",")
    t.tap(ord("."), f.CONTROL)
    t.type(",")
    same(t.text, "國家,，", "marks")
    t.tap(ord(" "), f.SHIFT)
    t.type("1")
    t.tap(ord(" "), f.SHIFT)
    t.type("1")
    same(t.text, "國家,，１1", "full width")
    t.tap(ord("U"), both)
    t.type("4f60 ")
    same(t.text, "國家,，１1你", "unicode")
    t.text, t.at = "", 0
    t.type("ni")
    t.tap(ord('"'), both)
    f.pump()
    same((t.text, "五笔" in t.above), ("ni", True), f"the next input method, over it {t.above!r}")
    t.type("ggll")
    same(t.text, "ni一", "wubi")


@case()
def what_was_learned_of_a_candidate_is_forgotten_by_shift_and_delete(fc):
    t = fc.field(SHOWS)

    def words():
        t.type("ni")
        return [c[1].split()[0] for c in t.candidates]

    first = words()
    for _ in range(3):
        t.type(str(words().index(first[2]) + 1) if t.preedit == "" else "3")
    learned = words()
    same(learned[0], first[2], "learned")
    text = t.text
    t.tap(f.DELETE, f.SHIFT)
    f.pump()
    holds("忘掉" in t.above and first[2] in t.above, t.above)
    same((t.preedit, t.text), ("ni", text))
    t.tap(f.ESCAPE)
    same(words(), first)


# ---- as on the other computers


# what the engine starts for its pages; here it only says which one it was asked for
SETTINGS = "/usr/bin/youmo-settings"


def pages(fc):
    """The settings program's place taken: gives what reads the pages asked for since the last look."""
    asked = f"{fc.home}/pages"
    if os.path.lexists(SETTINGS):
        os.remove(SETTINGS)
    with open(SETTINGS, "w") as out:
        out.write(f'#!/bin/sh\necho "$1" >>{asked}\n')
    os.chmod(SETTINGS, 0o755)

    def since():
        f.wait(lambda: os.path.exists(asked), 3)
        got = open(asked).read().split() if os.path.exists(asked) else []
        if got:
            os.remove(asked)
        return got
    return since


def words(t):
    return [c[1].split()[0] for c in t.candidates]


@case(config=NO_SHIFT)
def the_highlight_goes_by_the_arrows_and_tab_and_pages_by_a_pair_of_their_own(fc):
    t = fc.field(SHOWS)
    holds(not any(t.tap(k) for k in (f.UP, f.DOWN, f.TAB)), "the program's where nothing is typed")
    t.type("shi")
    first = words(t)
    for key, states, at in ((f.DOWN, 0, 1), (f.TAB, 0, 2), (f.UP, 0, 1), (f.TAB, f.SHIFT, 0), (f.DOWN, 0, 1), (f.DOWN, 0, 2)):
        holds(t.tap(key, states), key)
        f.pump()
        same(t.highlighted, at)
    t.type(" ")
    same(t.text, first[2])
    t.type("shi]")
    same((t.text, "】" in str(t.candidates)), (first[2] + first[0], True), "a mark by default, to pick from")
    t.tap(f.ESCAPE)
    fc.ask(**{"do": "settings.set", "values": {"desk_page_keys": "Brackets"}})
    t.type("shi")
    first = words(t)
    t.type("]")
    second = words(t)
    t.type("[")
    same((second != first, words(t)), (True, first))
    t.tap(f.ESCAPE)


@case(config=NO_SHIFT)
def a_word_is_added_from_what_was_just_typed_and_not_over_a_click(fc):
    since = pages(fc)
    t = fc.field(SHOWS)
    keys = f.CONTROL | f.ALT | f.SHIFT

    def adding():
        # the engine starts it no more often
        time.sleep(1.1)
        holds(t.tap(ord("A"), keys), "not ours")
        same(since(), ["add"])
        return fc.ask(do="words.typed")["text"]

    t.type("ni ")
    t.type("shi ")
    same(adding(), t.text)
    t.type("ni ")
    # what a click does to a composition's field, by GTK and Qt
    t.call("Reset")
    f.pump()
    at = len(t.text)
    t.type("shi ")
    same(adding(), t.text[at:], "after a click only what came since")
    # a program that tells where its cursor is and no more
    t.kind(SHOWS | f.SURROUNDING)
    t.call("FocusIn")
    t.type("ni ")
    t.holds("别处")
    f.pump()
    at = len(t.text)
    t.type("shi ")
    same(adding(), t.text[at:], "the cursor elsewhere")


@case()
def fcitx5s_own_settings_lead_to_ours(fc):
    for uri in "fcitx://config/addon/youmo", "fcitx://config/inputmethod/youmo":
        _, described = fc.control("GetConfig", GLib.Variant("(s)", (uri,))).unpack()
        said = [option for _, options in described for option in options]
        same([(kind, more["External"]) for _, kind, _, _, more in said], [("External", "/usr/bin/youmo-settings")], uri)


@case(config=NO_SHIFT)
def the_trays_menu_adds_a_word_and_leaves_the_users_habits_out(fc):
    since = pages(fc)
    tray = f.Tray()
    try:
        holds(f.wait(lambda: tray.item), "no icon")
        t = fc.field(SHOWS)
        fc.ask(**{"do": "phrases.put", "new": {"key": "dyz", "order": 1, "value": "长安街一号"}})

        def first():
            t.type("dyz")
            word = words(t)[:1]
            t.tap(f.ESCAPE)
            f.pump()
            return word
        same(first(), ["长安街一号"])
        same(tray.menu()["不用我的输入习惯"][0], False)
        tray.click("不用我的输入习惯")
        same((tray.menu()["不用我的输入习惯"][0], first() != ["长安街一号"]), (True, True))
        tray.click("不用我的输入习惯")
        same(first(), ["长安街一号"])
        t.type("ni ")
        tray.click("加词…")
        same((since(), fc.ask(do="words.typed")["text"]), (["add"], t.text))
        # fcitx5 is one client for all programs: only a field of the same one has what was typed in the last
        for first, second, has in ("one", "one", True), ("one", "two", False), ("gnome-shell", "gnome-shell", False):
            # the engine starts the settings no more often
            time.sleep(1.1)
            t = fc.field(SHOWS, first)
            f.pump(0.5)
            t.type("ni ")
            fc.field(SHOWS, second)
            f.pump(0.5)
            tray.click("加词…")
            same((since(), fc.ask(do="words.typed")["text"]), (["add"], t.text if has else ""), (first, second))
    finally:
        tray.close()


# ---- every input method


METHODS = [
    ({"input_methods": [PINYIN, ENGLISH]}, "zhongwen ", "中文"),
    ({"input_methods": ["engine-shuangpin", ENGLISH], "ShuangpinProfile": "Ziranma"}, "nihk ", "你好"),
    ({"input_methods": ["engine-shuangpin", ENGLISH], "ShuangpinProfile": "Xiaohe"}, "nihc ", "你好"),
    ({"input_methods": ["engine-wubi", ENGLISH]}, "ggll", "一"),
    ({"input_methods": ["engine-wubi", ENGLISH], "WubiVersion": "86"}, "trnt ", "我"),
    ({"input_methods": ["engine-wubi", ENGLISH], "WubiVersion": "98"}, "trny ", "我"),
    ({"input_methods": ["engine-wubipinyin", ENGLISH]}, "ggll ", "一"),
    ({"input_methods": ["engine-wubipinyin", ENGLISH]}, "nihao ", "你好"),
    ({"input_methods": ["engine-cangjie", ENGLISH]}, "onf ", "你"),
    ({"input_methods": ["engine-ziranma", ENGLISH]}, "ni ", "尼"),
    ({"input_methods": ["engine-erbi", ENGLISH]}, "a ", "安"),
    ({"input_methods": [ENGLISH]}, "hello ", "hello "),
    ({"input_methods": [PINYIN, ENGLISH], "AuxCode": "Ziranma"}, "zhen`jv ", "镇"),
]


@case()
def every_input_method_types(fc):
    t = fc.field(SHOWS)
    for settings, keys, want in METHODS:
        fc.set(settings)
        # the engine looks once a second, as the user goes back to typing
        time.sleep(1.2)
        t.tap(f.ESCAPE)
        time.sleep(1.2)
        t.tap(f.ESCAPE)
        t.text, t.at = "", 0
        t.type(keys)
        print("   ", settings["input_methods"][0], settings.get("ShuangpinProfile") or settings.get("WubiVersion") or "",
              repr(keys), "->", repr(t.text))
        same(t.text, want, settings)


# ---- what a field is


@case(tap=True)
def the_engine_is_told_what_the_field_is(fc):
    fc.field()
    for capability, program, want in [
        (f.PREEDIT, "gedit", "program"),
        (f.PREEDIT, "", "unknown"),
        (f.PREEDIT | f.TERMINAL, "code", "terminal"),
        (f.PREEDIT, "org.kde.konsole", "terminal"),
        (f.PREEDIT | f.SENSITIVE, "chromium", "program private"),
        (f.PREEDIT | f.URL, "chromium", "program address"),
    ]:
        fc.calls()
        fc.field(capability, program)
        f.pump()
        same([c.split(" ", 2)[2] for c in fc.calls() if c.startswith("focus") and "none" not in c][-1], want, program)


@case(tap=True)
def a_field_that_turns_private_is_told_again_and_keeps_its_letters(fc):
    t = fc.field()
    t.type("ni")
    fc.calls()
    t.kind(f.PREEDIT | f.SENSITIVE)
    f.pump()
    same([c.split(" ", 2)[2] for c in fc.calls() if c.startswith("focus")], ["program private"])
    same((t.text, t.preedit), ("ni", ""))


@case(tap=True)
def a_password_never_reaches_the_engine(fc):
    t = fc.field()
    t.type("ni")
    t.kind(f.PREEDIT | f.PASSWORD)
    holds([c for c in fc.calls() if c.startswith("key")], "before it was one")
    t.type("nihao")
    same([c for c in fc.calls() if c.startswith("key")], [])
    same(t.text, "nihao")


@case(config="[Behavior]\nAllowInputMethodForPassword=True\n", tap=True)
def a_password_the_user_lets_us_have_is_said_to_be_one(fc):
    if old():
        raise NotHere("5.0 has no such setting: a password is never ours there")
    fc.field()
    fc.calls()
    t = fc.field(f.PREEDIT | f.PASSWORD)
    f.pump()
    same([c.split(" ", 2)[2] for c in fc.calls() if c.startswith("focus") and "none" not in c][-1], "program secret")
    t.type("nihao ")
    same((t.text, t.preedit), ("nihao ", ""))


PRIVATE, HIDDEN = 1 << 11, 1 << 12


def by_ibus(fc):
    fc.field().call("FocusOut")
    t = f.ThroughIBus(fc)
    t.call("FocusIn")
    fc.control("SetCurrentIM", GLib.Variant("(s)", ("youmo",)))
    same(t.type("shishi3"), "shishi3")
    fc.calls()
    return t


def kinds_by_ibus(fc, t):
    # GNOME's shell leaves its one context and comes back to it, or stays in it
    for back in True, False:
        same(t.type("ni"), "ni")
        if back:
            t.call("FocusOut")
            t.call("FocusIn")
        fc.calls()
        t.kind(0, HIDDEN)
        t.holds("secret")
        taken = t.type("nihao3")
        t.holds("secretnihao3")
        heard = fc.calls()
        same([c for c in heard if c.startswith(("key", "before"))], [])
        same(taken, "")
        same([c.split()[-1] for c in heard if c.startswith("focus") and "none" not in c][-1:], ["secret"])
        # what the shell told last is still the password's text
        t.kind()
        same(t.type("ni "), "ni ")
        t.holds("一")
        t.type("hao")
        heard = fc.calls()
        holds([c for c in heard if c.startswith("key")], "an ordinary one again")
        same([c.split(" ", 2)[2] for c in heard if c.startswith("before")], [] if old() else ["一"])
        t.type(" ")


@case(tap=True)
def a_password_by_ibuss_hint_alone_is_one(fc):
    t = by_ibus(fc)
    kinds_by_ibus(fc, t)
    # told before it has the focus, which is given it by a key as well
    t.call("FocusOut")
    t.kind(0, HIDDEN)
    same(t.type("ni"), "")
    t.kind()
    same(t.type("ni"), "ni")
    # one that is not in front makes no password of the one that is
    other = f.ThroughIBus(fc)
    other.kind(0, HIDDEN)
    same(t.type("h"), "h")
    other.call("Destroy")


@case(tap=True)
def nothing_is_kept_of_what_ibus_says_is_private_or_hidden_or_a_terminal(fc):
    t = by_ibus(fc)
    f.pump(4)
    was = fc.learned()
    for purpose, hints, taken in (0, PRIVATE, "shishi3shijie2"), (0, HIDDEN, ""), (0, PRIVATE | HIDDEN, ""), (10, 0, "shishi3shijie2"):
        t.kind(purpose, hints)
        same(t.type("shishi3shijie2"), taken)
    holds([c for c in fc.calls() if c.startswith("focus") and c.split()[-1] == "terminal"], "a terminal")
    f.pump(4)
    holds(was and fc.learned() == was, "nothing more")
    t.kind()
    t.type("shijie2women2")
    # 5.0.21 does not say which program it is, so nothing is learned at all
    holds(old() or f.wait(lambda: fc.learned() != was, 15), "learned in an ordinary one")


@case()
def a_terminal_by_ibus_has_the_marks_of_a_shell_and_keeps_its_own_switch(fc):
    def ours(purpose):
        """Whether the comma is ours; a half-width one is left to the program."""
        t.kind(purpose)
        taken = t.type("ni ,")
        same(taken[:3], "ni ")
        return taken[3:] == ","

    def switched():
        for up in 0, 1 << 30:
            t.call("ProcessKeyEvent", GLib.Variant("(uuu)", (ord("."), 52, 1 << 2 | up)))

    t = by_ibus(fc)
    same([ours(10), ours(0)], [False, True])
    t.kind(10)
    switched()
    same([ours(10), ours(0)], [True, True])
    switched()
    same([ours(0), ours(10)], [False, True])


# ---- the text before the cursor

READS = SHOWS | f.SURROUNDING


@case()
def the_text_before_the_cursor_ranks_the_next_word(fc):
    fc.field()
    for text, keys, alone, there in [("他在银行取", "qian ", "前", "钱"), ("她眼睛里都是", "lei ", "类", "泪"),
                                     ("他很会打", "qiu ", "求", "球")]:
        for before, want in (("", alone), (text, there)):
            t = fc.field(READS)
            t.holds(before + "，后面", len(before))
            t.type(keys)
            same(t.text, want, before)
            t.call("FocusOut")


@case(tap=True)
def the_text_before_the_cursor_is_told_as_a_word_is_begun_and_of_no_field_not_to_be_read(fc):
    t = fc.field(READS)

    def told():
        return [c.split(" ", 2)[2] for c in fc.calls() if c.startswith("before")]

    t.holds("零" + "一" * 64 + "二三", 65)
    f.pump()
    same(told(), [], "nothing is typed yet")
    t.type("ni")
    # the program's word on it in the middle of one
    t.holds("一")
    t.type("hao")
    same(told(), ["一" * 64])
    t.type(" ")
    t.holds("一你好")
    t.type("ni ")
    same(told(), ["一你好"])
    # and with no word from it, the engine knows what it put in
    t.type("hao ")
    same(told(), [])
    # nor is one told that is from before a key the program had
    t.holds("一你好你")
    t.tap(f.BACKSPACE)
    t.type("ni ")
    same(told(), [])
    t.call("FocusOut")
    for capability, program in [(f.SENSITIVE, "gedit"), (f.PASSWORD, "gedit"), (f.TERMINAL, "gedit"), (0, "foot"),
                                (0, "")]:
        t = fc.field(READS | capability, program)
        t.holds("不给人看")
        t.type("ni ")
        t.call("FocusOut")
        same(told(), [], (capability, program))


# ---- learning


def place(t, word):
    """Where `word` stands for its letters."""
    t.type("shishi")
    words = [c[1].split()[0] for c in t.candidates]
    t.tap(f.ESCAPE)
    f.pump()
    return words.index(word) if word in words else 99


def teach(t):
    """The third word there is picked, twice."""
    word = ""
    for _ in range(2):
        t.type("shishi")
        words = [c[1].split()[0] for c in t.candidates]
        word = word or next(w for w in words[2:] if len(w) == 2)
        t.type(str(words.index(word) + 1))
    return word


@case()
def a_word_picked_in_an_ordinary_field_is_kept_over_an_engine_that_dies(fc):
    t = fc.field(SHOWS)
    before = fc.learned()
    word = teach(t)
    holds(f.wait(lambda: fc.learned() != before, 5), "nothing kept")
    f.kill_engine()
    t.get_ready()
    now = place(t, word)
    print(f"    {word} from the third place or a later one to {now}")
    same(now, 0)


# the same in each field that teaches nothing, by what tells it from an ordinary one
QUIET = [("private", SHOWS | f.SENSITIVE, "gedit"), ("terminal", SHOWS | f.TERMINAL, "gedit"),
         ("terminal by its name", SHOWS, "foot"), ("unknown", SHOWS, ""),
         ("our own settings", SHOWS, "youmo-settings")]


@case()
def nothing_is_kept_of_what_is_typed_where_it_is_not_to_be(fc):
    t = fc.field(SHOWS)
    t.type("ni ")
    # what an engine writes as it goes on: the state of an ordinary field typed in before
    f.pump(1.5)
    t.call("FocusOut")
    wrong = []
    for name, capability, program in QUIET:
        t = fc.field(capability, program)
        f.pump(1.2)
        before = fc.learned()
        word = teach(t)
        same(len(t.text), 2 * len(word), name)
        f.pump(2.5)
        after = fc.learned()
        changed = sorted(n for n in before.keys() | after.keys() if before.get(n) != after.get(n))
        if changed:
            wrong.append((name, changed))
        t.call("FocusOut")
    same(wrong, [], "written")


@case(config="[Behavior]\nAllowInputMethodForPassword=True\n")
def nothing_is_kept_of_a_password(fc):
    if old():
        raise NotHere("5.0 has no such setting: a password is never ours there")
    fc.field()
    f.pump(1.5)
    before = fc.learned()
    t = fc.field(SHOWS | f.PASSWORD)
    t.type("shishi3shishi3")
    f.pump(2.5)
    same((t.text, fc.learned() == before), ("shishi3shishi3", True))


@case()
def the_engine_leaves_no_core_and_shows_its_memory_to_nobody(fc):
    fc.field().type("ni ")
    engines = f.pids()
    holds(engines, "no engine runs")
    other = subprocess.Popen(["sleep", "60"])
    try:
        # a container's root has no right to look into others, only into what may be dumped
        holds(os.readlink(f"/proc/{other.pid}/exe"), "nothing to compare with")
    finally:
        other.kill()
        other.wait()
    for pid in engines:
        try:
            holds(False, os.readlink(f"/proc/{pid}/exe"))
        except PermissionError:
            continue


@case()
def right_control_is_the_programs_alone_and_held(fc):
    # where a computer can listen it is the key to speak by
    t = fc.field(SHOWS)
    for held in 0, 1.5:
        down = t.key(f.CONTROL_R)
        f.pump(held)
        up = t.key(f.CONTROL_R, f.CONTROL, up=True)
        same((down, up, t.above, t.preedit, t.text), (False, False, "", "", ""), f"{held} s")
    t.type("nihao ")
    same(t.text, "你好")


@case()
def a_terminal_has_the_marks_of_a_shell(fc):
    t = fc.field(f.PREEDIT, "org.kde.konsole")
    t.type("ni ,")
    same(t.text, "你,")
    t = fc.field(f.PREEDIT, "gedit")
    t.type("ni ,")
    same(t.text, "你，")


# ---- fcitx5's own modules


@case(config=NO_SHIFT)
def fcitx5s_own_punctuation_and_characters_change_nothing_of_ours(fc):
    if not os.path.exists("/usr/share/fcitx5/inputmethod/pinyin.conf"):
        raise NotHere("none of them on this system")
    fc.close()
    # and one of them is set to have ours changed
    fc = f.Fcitx(others=["pinyin"], files={"config/fcitx5/conf/chttrans.conf": "[EnabledIM]\n0=youmo\n"})
    try:
        t = fc.field()
        # its own pinyin brings them in
        fc.control("SetCurrentIM", GLib.Variant("(s)", ("pinyin",)))
        t.type("ni ")
        fc.control("SetCurrentIM", GLib.Variant("(s)", ("youmo",)))
        t.text, t.at = "", 0
        there = [a for a in ("punctuation", "chttrans", "fullwidth") if f"Loaded addon {a}" in fc.log()]
        print("    loaded:", *there)
        same("punctuation" in there, True)
        t.type("guojia ,")
        same(t.text, "国家，")
        t.tap(ord("F"), f.CONTROL | f.SHIFT)
        t.tap(ord("."), f.CONTROL)
        t.type("guojia ,")
        same(t.text, "国家，國家,")
        t.tap(ord(" "), f.SHIFT)
        t.type("1")
        same(t.text, "国家，國家,１")
    finally:
        fc.close()


# ---- the engine's troubles


@case()
def an_engine_that_dies_loses_and_doubles_no_letter_and_is_back_in_three_seconds(fc):
    t = fc.field()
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
def an_engine_that_hangs_costs_one_wait_and_types_nothing_after(fc):
    t = fc.field()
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


@case()
def a_word_whose_engine_hung_as_the_trays_menu_was_asked_for_is_not_lost(fc):
    t = fc.field()
    t.type("nihao")
    for pid in f.pids():
        os.kill(pid, signal.SIGSTOP)
    # of the same kind to the engine, and the menu is asked for anew
    t.kind(f.PREEDIT | f.SURROUNDING)
    for pid in f.pids():
        os.kill(pid, signal.SIGCONT)
    f.pump(1)
    same((t.text, t.preedit), ("", "ni hao"))
    t.type(" ")
    same((t.text, t.preedit), ("nihao ", ""))
    t.get_ready()
    t.type("nihao ")
    same(t.text, "你好")


def starts(fc):
    return len(re.findall("engine 0|the folder will not do", fc.engine_log()))


def type_on(fc, t, seconds, each=lambda: None):
    """A word in a field come to anew, again and again; what was said over the first letters, for eight seconds and once."""
    said, began = [], time.monotonic()
    while time.monotonic() - began < seconds:
        t.type("n")
        said.append((time.monotonic(), t.above))
        t.type("i ")
        each()
        t.call("FocusOut")
        t.call("FocusIn")
        f.pump(0.3)
    when = [at for at, words in said if words]
    holds(when and 5 < when[-1] - when[0] < 8.5, f"said for {when and when[-1] - when[0]:.1f} s")
    same(said[-1][1], "", "at the end")
    return [words for _, words in said if words]


@case(pack=False)
def without_the_text_pack_why_is_said_once_in_each_program(fc):
    fc.ready = True
    for program in ("gedit", "kate"):
        t = fc.field(SHOWS, program)
        # a word each: one begun before the engine is there goes on without it. fcitx5's own 中 may be there first.
        holds(f.wait(lambda: t.type(" n") or "还没有文字包" in t.above, 20), "never said")
        t.type("i ")
        holds("还没有文字包" in t.above, f"{program}: {t.above!r}")
        same(t.text.replace(" n", ""), "i ", "the letters are the program's")
        f.pump(6)
        holds("还没有文字包" in t.above, "gone too soon")
        f.pump(2.5)
        same(t.above, "", "eight seconds later, with no key")
        t.type("n")
        same(t.above, "", "nor with the next word")
        t = fc.field(SHOWS, program)
        t.type("ni ")
        same((t.above, t.text), ("", "ni "), "in another field of the same program")
    # one field for all programs
    t = fc.field(SHOWS, "gnome-shell")
    t.type("n")
    holds("还没有文字包" in t.above, f"in the shell's: {t.above!r}")
    f.pump(8.5)
    t.type("i")
    same(t.above, "")
    t.call("FocusOut")
    t.call("FocusIn")
    t.type("n")
    holds("还没有文字包" in t.above, "come to anew")


@case()
def an_engine_that_cannot_start_yet_is_there_once_it_can_and_the_menu_has_no_lines_till_then(fc):
    tray = f.Tray()
    try:
        holds(f.wait(lambda: tray.item), "no icon")
        t = fc.field()
        holds(f.wait(lambda: "设置…" in tray.menu()), "no lines at first")
        os.rename(fc.data, fc.data + ".away")
        open(fc.data, "w").close()
        f.kill_engine()
        t.call("FocusOut")
        t.call("FocusIn")
        # until then the menu is asked for again and again, which costs none of the three tries
        holds(f.wait(lambda: "设置…" not in tray.menu(), 20), "lines that do nothing")
        os.remove(fc.data)
        os.rename(fc.data + ".away", fc.data)
        t.get_ready(3)
        t.type("nihao ")
        same(t.text, "你好")
        holds(f.wait(lambda: "设置…" in tray.menu()), "no lines again")
    finally:
        tray.close()


@case(pack=False)
def an_engine_that_cannot_run_is_tried_three_times_and_the_user_is_told_why(fc):
    f.wait(lambda: False, 1)
    f.kill_engine()
    subprocess.run(["rm", "-rf", fc.data], check=True)
    # a file in the folder's place
    open(fc.data, "w").close()
    fc.ready = True
    t = fc.field(SHOWS)
    said = type_on(fc, t, 25)
    print(f"    started {starts(fc)} times; said {set(said)}")
    same((starts(fc), {"数据文件夹建不了" in s for s in said}), (3, {True}))
    same(set(t.text), set("ni "))
    # and by itself, to whoever keeps what programs say
    alone = subprocess.run([f.ENGINE], env={**os.environ, **fc.where}, capture_output=True, text=True, timeout=30)
    print("   ", alone.returncode, alone.stderr.strip())
    same((alone.returncode, "Folder" in alone.stderr, fc.home in alone.stderr), (1, True, False))


@case()
def an_engine_that_ends_again_and_again_is_not_started_for_ever(fc):
    t = fc.field(SHOWS)
    seen = set(f.pids())

    def dies():
        # one that answered, and ends in the middle of the next
        if t.preedit == "" and t.text.endswith(("你", "呢")) and f.pids():
            t.type("n")
            f.kill_engine()
            t.type("i ")
        seen.update(f.pids())

    said = type_on(fc, t, 40, dies)
    opened = len(re.findall("opened in", fc.engine_log()))
    print(f"    {opened} engines; said {set(said)}")
    same((opened, bool(said) and {"一再退出" in s for s in said}), (3, {True}))


@case(tap=True)
def an_engine_of_another_protocol_is_said(fc):
    t = fc.field(SHOWS)
    for one in fc.tap:
        one.kill()
        one.wait()
    fc.tap.append(subprocess.Popen([sys.executable, "refuses.py", fc.where["XDG_RUNTIME_DIR"] + "/youmo/typing.sock"]))
    said = type_on(fc, t, 15)
    print(f"    said {set(said)}")
    same({"更新过" in s for s in said}, {True})
    same(set(t.text), set("ni "))


@case()
def a_trip_to_the_engine_is_short(fc):
    t = fc.field()
    whole = []
    for _ in range(300):
        for c in "nihao ":
            t.key(ord(c))
            whole.append(t.took_ms)
            t.key(ord(c), up=True)
    log = fc.engine_log()
    told = [(int(all_), int(engine)) for all_, engine in re.findall(r"key (\d+) us, engine (\d+)", log)]
    trips = sorted(all_ / 1000 for all_, _ in told)
    # a press, which is decoded and shown, and its release after it
    presses = sorted(all_ / 1000 for all_, engine in told if engine > 50)
    for name, all_ in (("the addon's call", trips), ("of a press", presses),
                       ("the call without the engine's part", sorted((a - e) / 1000 for a, e in told)),
                       ("key over D-Bus", sorted(whole))):
        print(f"    {name}: p50 {statistics.median(all_):.3f} ms, p99 {all_[len(all_) * 99 // 100]:.3f} ms, "
              f"most {all_[-1]:.3f} ms, {len(all_)} of them")
    same((statistics.median(trips) < 0.5, trips[len(trips) * 99 // 100] < 5), (True, True))


@case(config=NO_SHIFT, settings={"input_methods": [PINYIN, "engine-wubi", ENGLISH]})
def the_menu_under_the_icon_is_the_engines(fc):
    # one made after fcitx5, as a panel that was started again
    tray = f.Tray()
    try:
        holds(f.wait(lambda: tray.item), "no icon")
        t = fc.field()
        t.type("ni")
        t.tap(f.ESCAPE)

        def ours():
            menu = {words: on for words, (on, _) in tray.menu().items()}
            return {words: menu.get(words) for words in ("拼音", "五笔", "全角", "繁體", "中文标点", "设置…")}
        first = {"拼音": True, "五笔": False, "全角": False, "繁體": False, "中文标点": True, "设置…": False}
        same((ours(), tray.icon()), (first, "youmo-chinese"))
        holds("" not in [words for words, (on, _) in tray.menu().items() if on], "a line with nothing on it")
        tray.click("繁體")
        same(ours(), {**first, "繁體": True})
        t.type("guojia ")
        same(t.text, "國家")
        tray.click("繁體")
        # by the engine's own key: the icon and the menu are told of it
        t.tap(f.SHIFT_L)
        same((ours(), tray.icon()), ({**first, "全角": None, "繁體": None, "中文标点": None}, "youmo-english"))
        t.tap(f.SHIFT_L)
        same((ours(), tray.icon()), (first, "youmo-chinese"))
        t.key(ord(" "), f.SHIFT)
        same(ours()["全角"], True)
        t.key(ord(" "), f.SHIFT)
        tray.click("五笔")
        same((ours()["拼音"], ours()["五笔"]), (False, True))
        # another input method has none of it
        fc.control("SetCurrentIM", GLib.Variant("(s)", ("keyboard-us",)))
        same(set(ours().values()), {None})
    finally:
        tray.close()


@case()
def the_menu_has_its_lines_though_the_engine_is_only_starting_and_nothing_is_typed(fc):
    tray = f.Tray()
    try:
        holds(f.wait(lambda: tray.item), "no icon")
        # as after the login, the engine told of by nobody yet
        fields = [fc.field()]
        holds(f.wait(lambda: "设置…" in tray.menu()), "no lines at first")
        f.kill_engine()
        fields.append(fc.field())
        # one may be looking at them
        holds("设置…" in tray.menu(), "gone with the engine")
        holds(f.wait(f.pids), "none was started")
        f.pump(1)
        tray.click("繁體")
        same(tray.menu()["繁體"][0], True)
        tray.click("繁體")
        same(tray.menu()["繁體"][0], False)
    finally:
        tray.close()


@case(files={"config/fcitx5/conf/classicui.conf": 'Theme=default\nFont="Noto Sans 11"\n'})
def fcitx5s_theme_changes_where_it_is_asked_for_and_changes_back(fc):
    themes = f"{fc.home}/data/fcitx5/themes"
    # an old fcitx5 writes its own there
    ours = lambda: [n for n in os.listdir(themes) if n != "default"] if os.path.exists(themes) else []
    before = fc.window()
    t = fc.field()
    t.type("nihao ")
    fc.ask(**{"do": "settings.set", "values": {"candidates_window_font_size": 18, "follow_system_dark_mode": False,
                                               "normal_mode_theme": "jianlan#dark"}})
    f.pump(0.5)
    same((fc.window(), ours(), fc.ask(do="fcitx5.theme")), (before, [], {"on": False}), "untold")
    same(fc.ask(do="fcitx5.theme", on=True), {"on": True})
    now = fc.window()
    want = {**before, "Theme": "youmo", "Font": "Noto Sans 13.5"}
    if "DarkTheme" in before:
        want |= {"DarkTheme": "youmo-dark", "UseDarkTheme": "True"}
    same(now, want, "on")
    conf = lambda: open(f"{themes}/youmo/theme.conf").read()
    holds("NormalColor=#e8e9ecff" in conf(), conf())
    fc.ask(**{"do": "settings.set", "values": {"candidates_window_font_size": 20, "normal_mode_theme": "jianlan#light"}})
    holds(f.wait(lambda: fc.window()["Font"] == "Noto Sans 15"), fc.window())
    holds("NormalColor=#111111ff" in conf(), conf())
    t.type("nihao ")
    same(t.text, "你好你好")
    same(fc.ask(do="fcitx5.theme", on=False), {"on": False})
    same((fc.window(), ours()), (before, []), "off")


@case(files={"config/fcitx5/conf/classicui.conf": 'Theme=default\nFont="Noto Sans 11"\n'})
def fcitx5s_theme_follows_a_look_it_missed_and_one_the_user_chose_there_stays(fc):
    before = fc.window()
    same(fc.ask(do="fcitx5.theme", on=True), {"on": True})
    fc.stop()
    fc.ask(**{"do": "settings.set", "values": {"candidates_window_font_size": 20}})
    f.pump(1)
    fc.start()
    holds(f.wait(lambda: fc.window()["Font"] == "Noto Sans 15", 30), fc.window())
    by_hand = GLib.Variant("a{sv}", {"Theme": GLib.Variant("s", "default-dark")})
    fc.control("SetConfig", GLib.Variant("(sv)", ("fcitx://config/addon/classicui", by_hand)))
    # where fcitx5 has a dark theme too, that one is still ours
    same(fc.ask(do="fcitx5.theme"), {"on": "DarkTheme" in before})
    same(fc.ask(do="fcitx5.theme", on=False), {"on": False})
    same(fc.window(), {**before, "Theme": "default-dark"})


@case(settings={"CandidateReading": "Pinyin", "candidates_window_orientation": "Vertical"})
def the_list_stands_or_lies_and_a_reading_is_beside_its_candidate(fc):
    t = fc.field(SHOWS)
    t.type("nihao")
    vertical, horizontal = 1, 2
    same((t.layout, t.candidates[0]), (vertical, ("1 ", "你好 nǐ hǎo")))
    t.tap(f.ESCAPE)
    fc.ask(**{"do": "settings.set", "values": {"CandidateReading": "Off", "candidates_window_orientation": "Horizontal"}})
    t.type("nihao")
    same((t.layout, t.candidates[0]), (horizontal, ("1 ", "你好")))


def a_password_with_the_shells_program_in_front():
    """Last: this process is GNOME's shell from then on."""
    asks = f.shell_with("a.program")
    fc = f.Fcitx(tap=True, env={"XDG_CURRENT_DESKTOP": "GNOME", "XDG_SESSION_TYPE": "wayland"})
    try:
        asks()
        t = by_ibus(fc)
        there = f.wait(lambda: asks() or "program:a.program" in fc.control("DebugInfo")[0], 5)
        said = subprocess.run(["fcitx5", "--version"], capture_output=True, text=True).stdout
        if not there and [int(n) for n in re.findall(r"\d+", said)] < [5, 1, 22]:
            raise NotHere("fcitx5 has no context for each of the shell's programs before 5.1.22")
        holds(there, fc.control("DebugInfo")[0])
        # its context is a new one, with the keyboard
        fc.control("SetCurrentIM", GLib.Variant("(s)", ("youmo",)))
        kinds_by_ibus(fc, t)
    finally:
        fc.close()


def run(one, fcitx):
    if one is a_password_with_the_shells_program_in_front:
        return one()
    fc = f.Fcitx(**fcitx)
    try:
        one(fc)
    finally:
        log = fc.log()
        try:
            fc.close()
        except Exception:  # closed by the case itself
            pass
        for line in log.splitlines():
            if "youmo" in line and "ailed" in line or "rash" in line or "panicked" in line:
                print("    ", line)


def main(names):
    CASES.append((a_password_with_the_shells_program_in_front, {}))
    chosen = [c for c in CASES if not names or any(a in c[0].__name__ for a in names)]
    failed = away = 0
    for one, fcitx in chosen:
        began = time.monotonic()
        try:
            run(one, fcitx)
            print(f"ok   {one.__name__} ({time.monotonic() - began:.0f} s)", flush=True)
        except NotHere as e:
            away += 1
            print("away", one.__name__, "-", e, flush=True)
        except Exception as e:  # a case that breaks is a case that fails, and the others still run
            failed += 1
            print("FAIL", one.__name__, "-", type(e).__name__, e, flush=True)
    print(f"{len(chosen) - failed - away} of {len(chosen)} pass, {away} not of this system")
    return failed > 0 or not chosen


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

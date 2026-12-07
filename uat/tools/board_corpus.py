#!/usr/bin/env python3
"""The starter corpus of app/src/test/resources/board (BoardReplayTest): a debug build on an emulator records each
stretch of typing (BoardRecordProvider), one .board a session, into <out> (default that directory).

    uat/tools/board_corpus.py --port 5554 [--out <dir>] [--only taps,glide]

The packs imported first (uat.py packs --no-voice); every session starts from the app as uat.py leaves it, its
settings in the recording's head. Sessions: taps, long-press, repeat-delete, double-space, swipes, cursor-moves,
glide, strokes (笔画筛选 on the keys), nine-keys (chosen on its settings page)."""
import argparse
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import uat  # noqa: E402

REPO = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OFF = {"key_drawing": "Off", "pinyin_keyboard": "Full"}


def hold(d, xy, ms, to=None):
    x, y = xy
    tx, ty = to or xy
    d.touch(("down", x, y), ("sleep", ms / 1000), ("move", tx, ty), ("up", tx, ty))
    time.sleep(0.8)


def taps(d):
    d.type("nihao ")
    d.type("shijie ")
    d.type("wo")
    d.press("enter")


def long_press(d):
    k = d.keys(refresh=True)
    hold(d, k["a"], 700)
    # a long press then up the popup to its other choice
    hold(d, k["e"], 700, (k["e"][0] - 60, k["e"][1] - 160))
    d.type("ni")
    hold(d, k["space"], 900)


def repeat_delete(d):
    d.type("nihaoshijie")
    hold(d, d.keys()["bksp"], 1600)
    d.type("ab ")
    d.type("cd ")
    hold(d, d.keys()["bksp"], 2500)


def double_space(d):
    d.type("nihao")
    d.space()
    k = d.keys()
    d.taps([k["space"], k["space"]], gap=0.12)
    d.type("hao")
    d.taps([k["space"], k["space"]], gap=0.12)


def swipes(d):
    k = d.keys(refresh=True)
    for name, dy in (("q", -150), ("w", 150), ("e", -150)):
        x, y = k[name]
        d.swipe((x, y), (x, y + dy), ms=120, after=0.6)
    d.type("nihao")
    x, y = k["bksp"]
    d.swipe((x, y), (x - 300, y), ms=400, after=0.8)


def cursor_moves(d):
    d.type("nihao ")
    d.type("shijie ")
    k = d.keys()
    x, y = k["space"]
    d.touch(("down", x, y), *[("move", x - 20 * i, y) for i in range(1, 16)], ("up", x - 300, y))
    time.sleep(0.6)
    d.touch(("down", x, y), *[("move", x + 20 * i, y) for i in range(1, 9)], ("up", x + 160, y))
    time.sleep(0.6)
    d.type("a")


def glide(d):
    d.glide("nihao")
    d.glide("shijie")
    d.space()


def strokes(d):
    d.type("shi")
    k = d.keys(refresh=True)
    # 横 across the top row, then 竖 down a column: StrokeFilter reads them as strokes over the letters
    (ax, ay), (bx, _) = k["q"], k["p"]
    d.touch(("down", ax + 20, ay), *[("move", ax + 20 + (bx - ax - 40) * i / 10, ay) for i in range(1, 11)], ("up", bx - 20, ay))
    time.sleep(0.8)
    cx, cy = k["g"]
    d.touch(("down", cx, cy - 300), *[("move", cx, cy - 300 + 60 * i) for i in range(1, 6)], ("up", cx, cy))
    time.sleep(0.8)
    d.space()


def nine_keys(d):
    k = d.keys(refresh=True)
    # named by their letters, as uat.py's keys() reads them
    n = dict(zip("23456789", ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"]))
    d.taps([k[n[c]] for c in "64426"], gap=0.4)
    d.space()
    # 连按: the same key fast is one key pressed again
    d.taps([k[n["4"]], k[n["4"]]], gap=0.08)
    hold(d, k["bksp"], 1200)


SESSIONS = {
    "taps": (taps, {}),
    "long-press": (long_press, {}),
    "repeat-delete": (repeat_delete, {}),
    "double-space": (double_space, {}),
    "swipes": (swipes, {}),
    "cursor-moves": (cursor_moves, {}),
    "glide": (glide, {"key_drawing": "Glide"}),
    "strokes": (strokes, {"key_drawing": "StrokeFilter"}),
    "nine-keys": (nine_keys, {}),
}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", default="5554")
    ap.add_argument("--out", default=os.path.join(REPO, "app/src/test/resources/board"))
    ap.add_argument("--only")
    a = ap.parse_args()
    d = uat.Device(a.port)
    names = a.only.split(",") if a.only else list(SESSIONS)
    for name in names:
        fn, prefs = SESSIONS[name]
        uat.app_prefs(d, {**OFF, **prefs})
        if name == "nine-keys":
            # chosen as a user does: the setting's page writes what the keyboard reads with it
            uat.pinyin_keyboard(d, "九键")
        uat.board_record(d, "cancel", out=a.out)
        uat.board_record(d, "start", out=a.out)
        d.open_page("text")
        d.need_keyboard()
        fn(d)
        time.sleep(1.0)
        print(name, uat.board_record(d, "stop", name, out=a.out))
        d.hide_keyboard()


if __name__ == "__main__":
    main()

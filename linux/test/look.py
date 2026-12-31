#!/usr/bin/env python3
"""fcitx5's window by our themes, in a sway without a screen: each picture's colours are the ones the phones' theme files
name. Then the menu of a candidate, by its right button: one put first, that taken back, its report copied and pasted. The
argument is the scale. BREAK=<#rrggbb>: a colour the words
are painted with in place of the theme's, to see the check fail."""
import os
import re
import subprocess
import sys
import xml.etree.ElementTree as xml
import zipfile

import field as f
import sway
from pointer import RIGHT, Pointer
from screen import OUT, look, settle

SCALE = int(sys.argv[1]) if len(sys.argv) > 1 else 1
THEMES = ["jianlan", "chengfeng", "qingxin", "paper"]
NS = "{https://youmo-ime/theme/4}"
SHARE = "/usr/share/youmo"


def phones(theme, dark):
    """What the phones have: the bar's paper, its words and their comments, and the candidate a hardware keyboard's keys
    are on in Android's window."""
    with zipfile.ZipFile(f"{SHARE}/builtin_theme_{theme}.theme") as pack:
        root = xml.fromstring(pack.read("theme.xml"))
    colors = {}
    for group in root.iter(f"{NS}colors"):
        if group.get("variant") in (None, "dark" if dark else "light"):
            colors |= {c.get("name"): c.get("value") for c in group}
    styles = {}
    for style in root.iter(f"{NS}style"):
        for select in style.get("select").split(","):
            styles.setdefault(select.strip(), {}).update(style.attrib)

    def color(value):
        while value.startswith("@"):
            value = colors[value[1:]]
        assert re.fullmatch("#[0-9a-fA-F]{6}", value), (theme, value)
        return tuple(bytes.fromhex(value[1:]))
    return {"paper": color(styles["bar"]["fill"]), "fill": color("@genericActiveBackground"),
            "chosen": color("@genericActiveForeground"), "label": color(styles["candidate label"]["color"]),
            "word": color(styles["candidate"]["color"]), "comment": color(styles["candidate comment"]["color"])}


def pixels():
    """The screen now, as three bytes a pixel."""
    ppm = subprocess.run(["grim", "-t", "ppm", "-"], capture_output=True, check=True).stdout
    _, width, height, _ = ppm.split(maxsplit=4)[:4]
    return int(width), int(height), ppm[-int(width) * int(height) * 3:]


def panel(shot, paper):
    """Where the window is: the box of its paper, which nothing else on the screen has."""
    width, height, raw = shot
    want = bytes(paper)
    rows = [y for y in range(height) if want * 8 in raw[y * width * 3:(y + 1) * width * 3]]
    if not rows:
        return None
    lefts, rights = [], []
    for y in rows:
        row = raw[y * width * 3:(y + 1) * width * 3]
        lefts.append(row.index(want * 8) // 3)
        rights.append(row.rindex(want * 8) // 3 + 8)
    return min(lefts), rows[0], max(rights), rows[-1] + 1


def shown(paper):
    """The screen once the window is there, or as it is after five seconds."""
    for _ in range(10):
        shot = pixels()
        if panel(shot, paper):
            break
        settle(0.5)
    return shot


def rub():
    # not Escape, which closes the program's window where the engine missed a letter
    sway.key(*["-k", "BackSpace"] * len("nihao"))


def ink(shot, left, right, top, bottom, ground):
    """What is written there: the colour that is the least like the ground."""
    width, _, raw = shot
    there = {raw[(y * width + x) * 3:(y * width + x) * 3 + 3] for y in range(top, bottom) for x in range(left, right)}
    return tuple(max(there, key=lambda c: sum((a - b) ** 2 for a, b in zip(c, ground))))


# where in a cell of two characters its number, its word and its reading are, at 100%
PARTS = {"label": (12, 20), "word": (23, 51), "comment": (54, 88)}
CELL = 100
# of fcitx5's menu, at 100%
LINE = 28


if __name__ == "__main__":
    wrong = []
    fc = sway.session(SCALE, settings={"follow_system_dark_mode": False, "CandidateReading": "Pinyin",
                                       "normal_mode_theme": "jianlan#light"})
    # not a letter of ours goes to the program from here on
    fc.field()
    sway.opened(["zenity", "--entry", "--text=GTK 4"], "zenity", "zenity")
    look("the theme", fc.ask(do="fcitx5.theme", on=True), fc.window())
    for theme in THEMES:
        for version in "light", "dark":
            fc.ask(**{"do": "settings.set", "values": {"normal_mode_theme": f"{theme}#{version}"}})
            settle(0.5)
            want = phones(theme, version == "dark")
            if os.environ.get("BREAK"):
                conf = f"{fc.home}/data/fcitx5/themes/youmo/theme.conf"
                said = open(conf).read()
                open(conf, "w").write(re.sub("(?m)^NormalColor=.*", "NormalColor=" + os.environ["BREAK"], said))
                fc.control("SetConfig", f.GLib.Variant("(sv)", ("fcitx://config/addon/classicui",
                                                               f.GLib.Variant("a{sv}", {"Theme": f.GLib.Variant("s", "youmo")}))))
            sway.key("nihao")
            name = f"{theme}-{version}"
            shot = shown(want["paper"])
            sway.shoot(name)
            on = panel(shot, want["fill"]) if panel(shot, want["paper"]) else None
            far = {}
            for of, (left, right) in PARTS.items() if on else ():
                for cell, what, ground in (0, "chosen", "fill"), (CELL * SCALE, of, "paper"):
                    seen = ink(shot, on[0] + cell + left * SCALE, on[0] + cell + right * SCALE, on[1] + 4, on[3] - 4, want[ground])
                    far[f"{what} {of}" if cell == 0 else of] = max(abs(a - b) for a, b in zip(seen, want[what]))
            # at 100% no line of a letter need be wholly in its colour
            good = far and all(d <= 30 // SCALE ** 3 for d in far.values())
            look(name, "ok" if good else "WRONG", far, "in", on)
            wrong += [] if good else [name]
            rub()
    look("wrong", wrong)
    if SCALE == 1:
        # the second word put first by its menu is what a space takes from there on
        fc.ask(**{"do": "settings.set", "values": {"candidates_window_orientation": "Vertical", "CandidateReading": "Off"}})
        settle(0.5)
        sway.key("nihao")
        shot = shown(want["paper"])
        left, top, right, bottom = panel(shot, want["paper"])
        mouse = Pointer(*shot[:2])
        x, y = left + 60, top + 48
        mouse.click(x, y, RIGHT)
        sway.shoot("menu")
        # 屏蔽, and this one under it
        mouse.click(x + 30, y + 66)
        sway.shoot("menu-picked")
        rub()

        def first(name):
            """What a space takes, by a program of its own to put it in."""
            sway.key("nihao ")
            sway.key("-k", "Return")
            settle()
            return open(f"{OUT}/{name}.out").read().strip()

        def right(what, is_so, said):
            look(what, "ok" if is_so else "WRONG", said)
            wrong.extend([] if is_so else [what])

        said = first("zenity")
        right("put first by the menu", said == "拟好", said)
        sway.opened(["zenity", "--entry", "--text=GTK 4"], "again", "zenity")
        # the other one in its turn, and taken back before anything is learned of it
        # (the second now was typed with before, and has a line more: 忘掉学到的)
        for name, line in ("menu-again", 0), ("menu-undo", 4):
            sway.key("nihao")
            shown(want["paper"])
            mouse.click(x, y, RIGHT)
            sway.shoot(name)
            mouse.click(x + 30, y + 59 + line * LINE)
            rub()
        said = first("again")
        right("another taken back", said == "拟好", said)
        sway.opened(["zenity", "--entry", "--text=GTK 4"], "pasted", "zenity")
        sway.key("nihao")
        shown(want["paper"])
        mouse.click(x, y, RIGHT)
        mouse.click(x + 30, y + 59 + 2 * LINE)
        sway.shoot("menu-why")
        # its last line
        shot = pixels()
        box = panel(shot, want["paper"])
        mouse.click(box[0] + 60, box[3] - 18)
        sway.shoot("menu-copied")
        rub()
        sway.key("-M", "ctrl", "v", "-m", "ctrl")
        sway.key("-k", "Return")
        settle()
        said = open(f"{OUT}/pasted.out").read().strip()
        right("its report copied", "nihao" in said and "你好" in said, said[:200])
    open(f"{OUT}/fcitx.log", "w").write(fc.log())
    fc.close()
    sys.exit(bool(wrong))

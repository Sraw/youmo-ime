#!/usr/bin/env python3
"""The HarmonyOS guide's and version intros' pictures (entry/src/main/resources/{base,dark}/media/intro_<id>.webp) from an
emulator with the uat build on it (UAT=1 build-hap.sh, install.sh), as uat/tools/intro_shots.py takes Android's.

    HDC_SERIAL=<device> ~/.local/share/youmo-uat-venv/bin/python harmony/tools/intro-shots.py [id,...]

voice_fun is the keyboard after what was said is in the field; the sentence is typed there, not said."""
import os
import re
import sys
import tempfile

from PIL import Image, ImageChops, ImageDraw, ImageFilter

REPO = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../..")
sys.path.insert(0, os.path.join(REPO, "uat/tools"))
import uat  # noqa: E402
from intro_shots import SONG, arrow, save  # noqa: E402

RES = os.path.join(REPO, "harmony/entry/src/main/resources")


def bounds(node):
    return tuple(int(v) for v in re.findall(r"-?\d+", node["bounds"]))


def on_ground(im, rows, dark, field=False):
    """the top rows with their text alone, on the keyboard's own ground: the app shows beside and through the code typed.
    field: in a field drawn whole, the shot's being cut by the keyboard"""
    w = im.width
    top = im.crop((0, 0, w, rows))
    r, g, b = top.split()
    lo, hi = ImageChops.darker(ImageChops.darker(r, g), b), ImageChops.lighter(ImageChops.lighter(r, g), b)
    ink = (lo if dark else hi).point(lambda v: min(255, max(0, round(255 * ((v - 80) / 155 if dark else (225 - v) / 200)))))
    # the caret and its handle, the only blue there
    blue = ImageChops.subtract(hi, lo).point(lambda v: 255 if v > 40 else 0).filter(ImageFilter.MaxFilter(7))
    ink = ImageChops.subtract(ink, blue)
    clean = Image.new("RGB", top.size, im.getpixel((w // 2, rows + 4)))
    if field:
        ImageDraw.Draw(clean).rounded_rectangle((w * 0.02, w * 0.01, w * 0.98, w * 0.128), w * 0.03,
                                                fill=(70, 70, 70) if dark else (255, 255, 255))
    clean.paste((235, 235, 235) if dark else (25, 25, 25), (0, 0), ink)
    im.paste(clean, (0, 0))
    return im


def grab(d, pid, dark, swipes=(), field=False):
    with tempfile.TemporaryDirectory() as tmp:
        d.hdc.sh("uitest screenCap -p /data/local/tmp/intro.png")
        d.hdc.recv("/data/local/tmp/intro.png", os.path.join(tmp, "s.png"))
        shot = Image.open(os.path.join(tmp, "s.png")).convert("RGB")
    layout = d.hdc.layout()
    keys = d.board
    for a, z in swipes:
        shot = arrow(shot, a, z, dark)
    # the canvas is the keys alone: the bar is over it, what is typed over the bar
    im = shot.crop((0, keys[1] - round(shot.width * (0.18 if d.preedit() else 0.124)), shot.width, keys[3]))
    if field:
        box = bounds(d._node(d.field, layout))
        above = shot.crop((0, box[1] - 12, shot.width, box[1] + round(shot.width * 0.13)))
        both = Image.new("RGB", (im.width, above.height + im.height))
        both.paste(above, (0, 0))
        both.paste(im, (0, above.height))
        im = on_ground(both, above.height + round(shot.width * 0.024), dark, field=True)
    else:
        im = on_ground(im, round(shot.width * (0.078 if d.preedit() else 0.024)), dark)
    save(im, pid, dark, out=os.path.join(RES, "dark" if dark else "base", "media", f"intro_{pid}.webp"))


def put(d, dark, **settings):
    """the settings, the keyboard's look (the default theme's dark one is what it shows not following the system) and the app's"""
    d.settings(**settings, follow_system_dark_mode=not dark)
    d.look(dark="on" if dark else "off")
    d._come_up()
    # under the expanded page there are no keys to ask
    d.board = bounds(d._node("keyboard"))


def first(d, want):
    c = d.cands(want=want)
    if not any(x.startswith(want) for x in c[:2]):
        raise uat.Blocked(f"{want}: {c[:5]}")


def stroke_filter(d, dark):
    put(d, dark, key_drawing="StrokeFilter")
    d.type("shi", after=0.6)
    a, z = d._place("w", ""), d._place("t", "")
    d.slide("w", 3)
    if not d.preedit().endswith("一"):
        raise uat.Blocked(d.preedit())
    grab(d, "stroke_filter", dark, [(a, (z[0], a[1]))])


def chaizi(d, dark):
    put(d, dark)
    d.type("uniuniuniu", after=0.6)
    first(d, "犇")
    grab(d, "chaizi", dark)


def sp_chaizi(d, dark):
    put(d, dark, input_methods='["engine-shuangpin","keyboard-us"]')
    d.press("shift", after=0.4)
    # 小鹤: niu is nq
    d.type("unqnqnq", after=0.6)
    first(d, "犇")
    grab(d, "sp_chaizi", dark)


def swipe_keys(d, dark):
    put(d, dark)
    h = round(d.key_size()[1] * 0.7)
    q, c = d._place("q", ""), d._place("c", "")
    grab(d, "swipe_keys", dark, [(q, (q[0], q[1] - h)), (c, (c[0], c[1] + h))])


def long_phrase(d, dark):
    d.app_page("words-added")
    d._tap_node("words-add")
    d.fill("word-text", SONG)
    d.fill("word-pinyin", "cang mang de tian ya shi wo de ai")
    d._tap_node("word-ok")
    uat.time.sleep(1)
    put(d, dark)
    d.type("cangmangde", after=0.8)
    c = d.cands(want=SONG[:5])
    if len(c) < 2 or not c[1].startswith(SONG[:5]):
        raise uat.Blocked(f"cangmangde: {c[:4]}")
    grab(d, "long_phrase", dark)


def voice_fun(d, dark):
    put(d, dark)
    d.fill(d.field, "每天吃50mg就够了")
    grab(d, "voice_fun", dark, field=True)


def expanded_zones(d, dark):
    put(d, dark, key_drawing="StrokeFilter")
    d.type("hao", after=0.6)
    d._tap_node("expand")
    x1, y1, x2, y2 = bounds(d._node("page-grid"))
    # what the page says of its two sides goes by itself
    uat.time.sleep(3)
    a = (x1 + (x2 - x1) * 2 // 5, y1 + (y2 - y1) // 3)
    z = (a[0] - (x2 - x1) // 8, a[1] + (y2 - y1) // 4)
    d.hdc.sh(f"uinput -T -m {a[0]} {a[1]} {z[0]} {z[1]} 300")
    uat.time.sleep(1)
    if "丿" not in d.preedit():
        raise uat.Blocked(d.preedit())
    grab(d, "expanded_zones", dark, [(a, z)])


PAGES = {f.__name__: f for f in (stroke_filter, chaizi, sp_chaizi, swipe_keys, long_phrase, voice_fun, expanded_zones)}
failed = {}
serial = os.environ["HDC_SERIAL"]
driver = uat.HarmonyDriver(serial, None, uat.HdcShell(serial))
for pid in (sys.argv[1].split(",") if len(sys.argv) > 1 else PAGES):
    for dark in (False, True):
        # the emulator now and then loses a tap or a setting: once more, then it is said
        for again in (True, False):
            try:
                driver.reach("B0", "text")
                PAGES[pid](driver, dark)
                break
            except (uat.Blocked, uat.Fail) as e:
                print(pid, dark, e, file=sys.stderr, flush=True)
                if not again:
                    failed[f"{pid} {dark}"] = str(e)
driver.look(dark="system")
sys.exit(f"not taken: {failed}" if failed else 0)

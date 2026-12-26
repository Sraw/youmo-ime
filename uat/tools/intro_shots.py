#!/usr/bin/env python3
"""The guide's and the version intros' pictures (app/src/main/res/drawable[-night]-nodpi/intro_<id>.webp) from an
emulator: per page what is set, which keys are pressed, the field row, candidate bar and keyboard cut out, light and
dark (`cmd uimode night`, the built-in theme that follows it), 720 px wide WebP at quality 80, lowered until it fits
60 KB (IntroPagesTest). A swipe the picture shows is drawn over it as a see-through line with an arrow.

    ~/.local/share/youmo-uat-venv/bin/python uat/tools/intro_shots.py [--port 5560] [--only chaizi,swipe_keys]
    ... --placeholder [--only voice_fun]   # a plain picture saying it is not yet taken, for a page that cannot be

Needs the debug APK (app/build/outputs/apk/debug) and the text pack (app/build/packs) as `uat.py packs` does;
voice_fun the enhanced voice pack (`:app:packVoiceFunPack`), an emulator started beforehand with `-memory 6144` (the
pack wants 6 GB; the AVD has 3) and the clips `yao3`, `yao` of uat/tools/voice-clips.py. Brings the emulator up if it is not and,
then, takes it down. The raw PNGs are not kept."""
import argparse
import io
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import uat  # noqa: E402
from uat import REPO, Blocked, choose, home  # noqa: E402

RES = os.path.join(REPO, "app/src/main/res")
WIDTH, LIMIT = 720, 60 * 1024
SONG = "苍茫的天涯是我的爱"


def boxes(d, s):
    """the field's row, and the keyboard from the top of what it shows above the bar (the code bubble) down"""
    kb = s.find(rid="input_window", where="ime")
    if not kb:
        raise Blocked("没有键盘")
    f = d.field(s)
    if not f:
        raise Blocked("没有输入框")
    top = min((n.b[1] for n in s.ime() if n.b[1] > f.b[3] and n.b[3] > n.b[1]), default=None)
    if top is None:
        raise Blocked("输入框下面没有键盘")
    return (kb.b[0], f.b[1] - 12, kb.b[2], f.b[3] + 12), (kb.b[0], top - 8, kb.b[2], kb.b[3])


def arrow(im, a, b, dark):
    """a see-through line from a to b with its head at b"""
    from PIL import Image, ImageDraw
    import math
    over = Image.new("RGBA", im.size, (0, 0, 0, 0))
    g = ImageDraw.Draw(over)
    colour = (130, 177, 255, 190) if dark else (25, 103, 210, 170)
    (ax, ay), (bx, by) = a, b
    g.line([(ax, ay), (bx, by)], fill=colour, width=14)
    g.ellipse([ax - 12, ay - 12, ax + 12, ay + 12], fill=colour)
    t = math.atan2(by - ay, bx - ax)
    head = [(bx + 30 * math.cos(t), by + 30 * math.sin(t)),
            (bx + 26 * math.cos(t + 2.3), by + 26 * math.sin(t + 2.3)),
            (bx + 26 * math.cos(t - 2.3), by + 26 * math.sin(t - 2.3))]
    g.polygon(head, fill=colour)
    return Image.alpha_composite(im.convert("RGBA"), over).convert("RGB")


# carried in a placeholder's file, which IntroPagesTest refuses: one cannot ship by mistake
PLACEHOLDER_MARK = b"youmo-intro-placeholder"


def save(im, pid, dark, mark=False, out=None):
    """720 px wide WebP, its quality lowered from 80 until it fits; out: not Android's (ios/tools/, harmony/tools/)"""
    im = im.resize((WIDTH, max(1, round(im.height * WIDTH / im.width))))
    out = out or os.path.join(RES, "drawable-night-nodpi" if dark else "drawable-nodpi", f"intro_{pid}.webp")
    for q in range(80, 30, -5):
        buf = io.BytesIO()
        im.save(buf, "WEBP", quality=q, method=6, **({"xmp": PLACEHOLDER_MARK} if mark else {}))
        if buf.tell() <= LIMIT:
            break
    else:
        raise Blocked(f"intro_{pid} 压到质量 35 还超过 60 KB")
    with open(out, "wb") as f:
        f.write(buf.getvalue())
    print(f"{out}: {buf.tell() // 1024} KB, quality {q}")


def grab(d, pid, dark, swipes=()):
    """the field's row over the keyboard, the empty page between left out"""
    from PIL import Image
    d.settle()
    png = d.adb("exec-out", "screencap", "-p", binary=True)
    field, keys = boxes(d, d.screen())
    shot = Image.open(io.BytesIO(png)).convert("RGB")
    for a, z in swipes:
        shot = arrow(shot, a, z, dark)
    top, bottom = shot.crop(field), shot.crop(keys)
    im = Image.new("RGB", (bottom.width, top.height + bottom.height))
    im.paste(top, (0, 0))
    im.paste(bottom, (0, top.height))
    save(im, pid, dark)


def text_field(d):
    d.open_page("text")
    d.clear()


def stroke_filter(d, dark):
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    text_field(d)
    d.type("shi", after=0.6)
    k = d.keys(refresh=True)
    a, z = k["w"], k["r"]
    # past three keys, as KB-42 draws its 横
    z = (z[0] + (z[0] - a[0]) // 2, a[1])
    d.swipe(a, z, 300, after=1.0)
    pre = d.preedit()
    if not pre.endswith("一"):
        raise Blocked(f"划了一横，编码行是「{pre}」")
    grab(d, "stroke_filter", dark, [(a, z)])


def chaizi(d, dark):
    text_field(d)
    d.type("uniuniuniu", after=0.6)
    c = d.cands(want="犇")
    if not c or not any(x.startswith("犇") for x in c[:2]):
        raise Blocked(f"uniuniuniu 的候选是 {c[:5]}")
    grab(d, "chaizi", dark)


def sp_chaizi(d, dark):
    uat.add_im(d, "双拼")
    text_field(d)
    for _ in range(4):
        if "双拼" in d.im_label():
            break
        d.press("globe", after=1.0)
    if "双拼" not in d.im_label():
        raise Blocked(f"切不到双拼：空格上是「{d.im_label()}」")
    d.press("shift", after=0.4)
    # 小鹤: niu is nq
    d.type("unqnqnq", after=0.6)
    c = d.cands(want="犇")
    if not c or not any(x.startswith("犇") for x in c[:2]):
        raise Blocked(f"双拼 Unqnqnq 的候选是 {c[:5]}")
    grab(d, "sp_chaizi", dark)


def swipe_keys(d, dark):
    text_field(d)
    k = d.keys(refresh=True)
    h = int(30 * d.dpx())
    q, c = k["q"], k["c"]
    # nothing typed: the corners' labels and two drawn swipes, an up on q and a down on c
    grab(d, "swipe_keys", dark, [(q, (q[0], q[1] - h)), (c, (c[0], c[1] + h))])


def long_phrase(d, dark):
    uat.script("13-words").add_word(d, SONG)
    text_field(d)
    d.type("cangmangde", after=0.6)
    c = d.cands(want=SONG[:5])
    if len(c) < 2 or not c[1].startswith(SONG[:5]):
        raise Blocked(f"cangmangde 的候选是 {c[:4]}")
    grab(d, "long_phrase", dark)


def voice_fun(d, dark):
    v = uat.script("12-voice")
    v.writing_units(d, True)
    # the picture shows what was said written right: the enhanced pack hears yao's 药 as 要
    heard = {}
    for clip, want in (("yao3", "每天吃50mg就够了"), ("yao", "这个药每次吃50mg")):
        _, heard[clip] = v.said(d, clip)
        if heard[clip] == want:
            break
    else:
        raise Blocked(f"语音写法没写对：{heard}")
    if not d.field(d.screen()):
        raise Blocked("说完后找不到输入框")
    grab(d, "voice_fun", dark)


PAGES = {f.__name__: f for f in (stroke_filter, chaizi, sp_chaizi, swipe_keys, long_phrase, voice_fun)}


def placeholder(pid, dark):
    """a plain picture that says the shot is not taken yet, never one that passes for it"""
    from PIL import Image, ImageDraw, ImageFont
    bg, fg = ((38, 38, 42), (200, 200, 205)) if dark else ((240, 240, 245), (60, 60, 66))
    im = Image.new("RGB", (WIDTH, 540), bg)
    font = ImageFont.load_default(size=30)
    ImageDraw.Draw(im).text((24, 24), f"picture not taken yet: {pid}", fill=fg, font=font)
    save(im, pid, dark, mark=True)


def main():
    p = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    p.add_argument("--port", default="5560")
    p.add_argument("--only", help="ids, comma-separated (default: all)")
    p.add_argument("--placeholder", action="store_true")
    a = p.parse_args()
    ids = a.only.split(",") if a.only else list(PAGES)
    unknown = [i for i in ids if i not in PAGES]
    if unknown:
        sys.exit(f"no such page: {unknown}")
    if a.placeholder:
        for pid in ids:
            for dark in (False, True):
                placeholder(pid, dark)
        return
    was_up = uat.Device(uat.emu_port(a.port)).sh("getprop sys.boot_completed").strip() == "1"
    uat.up(a.port)
    # the enhanced voice's page shot with the enhanced pack (an emulator started with -memory 6144)
    d = uat.Device(uat.emu_port(a.port), voice=False, voice_fun="voice_fun" in ids)
    failed = {}
    try:
        uat.install(d, voice=False, voice_fun=d.voice_fun)
        for pid in ids:
            for dark in (False, True):
                try:
                    uat.reset(d, "B0", "text")
                    if dark:
                        d.hide_keyboard()
                        d.sh("cmd uimode night yes")
                        time.sleep(2.0)
                    PAGES[pid](d, dark)
                except (Blocked, uat.Fail) as e:
                    failed[f"{pid}{' (dark)' if dark else ''}"] = str(e)
                    print(f"{pid}: {e}", file=sys.stderr)
    finally:
        d.sh("cmd uimode night no")
        if not was_up:
            uat.down(a.port)
    if failed:
        sys.exit(f"not taken: {failed}")


if __name__ == "__main__":
    main()

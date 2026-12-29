"""uat/14-settings.md. The .md is the source of truth; each function follows its case's
前提/操作/预期."""
import io
import os
import random
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import wave
import zipfile

from uat import (HARMONY_BUNDLE, PKG, Blocked, Fail, _layout_nodes, _layout_text, _layout_texts, _middle, app_prefs, both_builds, case, check, choose, ensure_ime, first, mark_place, gear, grouped_keys, home, in_picker, pinyin_keyboard, script, to_downloads)


def kb_box(d, s=None):
    s = s or d.screen()
    kb = s.find(rid="keyboard_view", where="ime")
    if not kb:
        raise Blocked("键盘没弹出")
    return kb.b


def keys_box(d, s=None):
    """the union of the keys' bounds (what the user sees as the keys)"""
    s = s or d.screen()
    kb = s.find(rid="keyboard_view", where="ime")
    ks = [n.b for n in (kb.walk() if kb else []) if n.clickable]
    if not ks:
        raise Blocked("键盘没弹出")
    return (min(b[0] for b in ks), min(b[1] for b in ks), max(b[2] for b in ks), max(b[3] for b in ks))


def preview_box(d, s=None):
    """the keyboard preview on the 外观 page: the union of its keys (named ones, and the letters)"""
    s = s or d.screen()
    ks = [n.b for n in s.app() if n.rid in ("button_caps", "button_space", "button_return", "button_backspace")]
    ks += [n.row().b for n in s.app() if n.cls == "TextView" and len(n.text) == 1 and n.text in "qp"
           and ks and n.b[1] < min(b[1] for b in ks) and n.row().parent is not None]
    if not ks:
        raise Blocked("外观页没有预览")
    return (min(b[0] for b in ks), min(b[1] for b in ks), max(b[2] for b in ks), max(b[3] for b in ks))


def appearance_tab(d, tab):
    home(d, "外观")
    d.tap_text(tab, scroll=False, after=1.0)




THEME_ZIP = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "web", "theme-maker", "test", "testdata",
                         "from-app.theme")


def picked_file(name, text):
    """the file picker's [text] is [name] (with or without its extension) or the picker's "<name> (n)" copy, not a longer name"""
    stem, ext = os.path.splitext(name) if re.search(r"\.\w+$", name) else (name, "")
    return re.fullmatch(rf"{re.escape(stem)}( \(\d+\))?" + (re.escape(ext) if ext else r"(\.\w+)?"), text) is not None


def push_download(d, local_path, name):
    """[local_path] into 下载 as <name>.theme (older copies of it gone), scanned so the file picker lists it"""
    # its own name and the picker's "<name> (n)" copies only: a prefix glob took the hand pets (uat-pet-*) with uat-pet
    d.sh(f"rm -f '/sdcard/Download/{name}.theme' '/sdcard/Download/{name} ('*').theme'")
    d.adb("push", local_path, f"/sdcard/Download/{name}.theme")
    d.sh(f"touch /sdcard/Download/{name}.theme")
    d.sh(f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{name}.theme")
    time.sleep(1)


def push_theme(d):
    """a theme file (.theme, a zip inside) in 下载: the testdata theme (3.0) with a striped picture,
    drawn sharp and at full brightness so the keyboard shows its orange and blue"""
    import io
    import json
    from PIL import Image, ImageDraw

    def striped(w, h):
        im = Image.new("RGB", (w, h), (250, 120, 30))
        dr = ImageDraw.Draw(im)
        for i in range(0, w, 120):
            dr.rectangle((i, 0, i + 60, h), fill=(30, 90, 220))
        out = io.BytesIO()
        im.save(out, "PNG")
        return out.getvalue()

    p = os.path.join(tempfile.gettempdir(), f"uat-theme-{d.port}.theme")
    with zipfile.ZipFile(THEME_ZIP) as src, zipfile.ZipFile(p, "w") as dst:
        for name in src.namelist():
            data = src.read(name)
            if name.endswith(".json"):
                t = json.loads(data)
                t["picture"]["blurDp"], t["picture"]["brightness"] = 0, 100
                t["bar"] = {"type": "picture", "blurDp": 0, "brightness": 100}
                t["keys"]["letter"]["fill"] = {"type": "picture", "blurDp": 0, "brightness": 100}
                data = json.dumps(t).encode()
            elif name.endswith("-src.png"):   # as tall as the json's crops reach (portrait's to 1800)
                data = striped(1440, 1800)
            elif name.endswith("-portrait.png"):   # its cropRect's size
                data = striped(1440, 1500)
            elif name.endswith("-landscape.png"):
                data = striped(1440, 600)
            dst.writestr(name, data)
    push_download(d, p, "uat-theme")


def import_theme(d, name, confirm=True):
    """新增主题 → 导入主题文件 → the file [name] in the system's picker (it opens at 下载 or the recent ones, 下载 then tried);
    a 4.0 pack then asks 导入主题 <name>？, answered 导入 unless [confirm] is False (the dialog is left open)"""
    appearance_tab(d, "主题")
    d.tap_text("新增主题", after=3.0)
    s = d.screen()
    # 新增主题 asks first: a file to import, or the web page to make one
    if s.find(text="导入主题文件"):
        d.tap(s.find(text="导入主题文件").c, 3.0)
        s = d.screen()

    def listed(s):
        return next((k for k in s.app() if k.text and picked_file(name, k.text)), None)

    n = listed(s)
    if not n:
        # opened on 最近, which a file just pushed joins late: 下载 through the roots drawer has it
        to_downloads(d, s)
        n = listed(d.screen())
    if not n:
        raise Blocked(f"文件选择里没有 {name}：{d.screen().texts()[:8]}")
    d.tap(n.c, 3.0)
    # a 4.0 pack (what 导出 writes) is checked and asked first: 导入主题 <name>？ 导入
    s = d.screen()
    if confirm and any(t.startswith("导入主题") and t.endswith("？") for t in s.texts("all")):
        d.tap_text("导入", where="all", scroll=False, after=3.0)


def theme_items(d, s=None):
    s = s or d.screen()
    return [n for n in s.app() if n.cls == "ViewGroup" and 300 < n.b[2] - n.b[0] < 400
            and 200 < n.b[3] - n.b[1] < 300 and "新增主题" not in n.texts()]


def custom_item(d, s=None):
    """a theme of one's own: listed first, before the Monet ones, which have the icon in their top-left corner"""
    items = theme_items(d, s)
    if not items:
        return None
    first = items[0]
    # the icon, not the thumbnail's picture (an ImageView over the whole item, from the same corner)
    corner = any(k.cls == "ImageView" and abs(k.b[0] - first.b[0]) < 6 and abs(k.b[1] - first.b[1]) < 6
                 and 0 < k.b[2] - k.b[0] < (first.b[2] - first.b[0]) // 2 for k in first.walk())
    return None if corner else first


def theme_action(d, item, label):
    """long-press one's own theme, pick [label] (导出 / 删除) in its menu"""
    d.hold(item.c, 1000)
    time.sleep(1.0)
    s = d.screen()
    if not (s.find(text="导出") and s.find(text="删除")):
        raise Blocked(f"长按自己的主题没出导出、删除：{s.texts()[:8]}")
    d.tap_text(label, scroll=False, after=2.0)


def kb_picture(d, rows=1.0):
    """how much of the keyboard (its top [rows] part) is the picture's orange and blue"""
    x0, y0, x1, y1 = kb_box(d)
    im = d.png().crop((x0, y0, x1, y0 + int((y1 - y0) * rows))).convert("RGB").resize((60, 30))
    px = list(im.getdata())
    return (sum(1 for r, g, b in px if r > g + 40 and r > b + 60), sum(1 for r, g, b in px if b > r + 80 and b > g + 80))


def export_custom(d):
    """long-press one's own theme, 导出, save it in 下载; returns the new files' names"""
    before = set(d.sh("ls /sdcard/Download/ 2>/dev/null").splitlines())   # names with spaces: from-app (1).theme
    appearance_tab(d, "主题")
    item = custom_item(d)
    if not item:
        raise Blocked("列表里没有自己加的主题")
    theme_action(d, item, "导出")
    time.sleep(1.0)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"导出后没出保存界面：{d.top_activity()}")
    s = d.screen()
    if not s.find(text="下载"):
        raise Blocked(f"保存界面不在下载：{s.texts()[:8]}")
    d.tap_text("保存", where="all", scroll=False, after=2.5)
    new = set(d.sh("ls /sdcard/Download/ 2>/dev/null").splitlines()) - before
    return sorted(new)


def delete_custom(d):
    appearance_tab(d, "主题")
    theme_action(d, custom_item(d), "删除")
    d.tap_text("确定", scroll=False, after=2.0)


@case("ST-09", base="B0-设置", mutates=True)
def st09(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    # the default to come back to: with 跟随 off it is the normal-mode theme's dark default, not the light one
    d.open_page("text")
    lum_default = d.lum(kb_box(d))
    push_theme(d)
    d.step("拒绝 .zip")
    # the same file under a zip's name, as older versions or the page exported: only .theme is taken
    d.sh("cp /sdcard/Download/uat-theme.theme /sdcard/Download/uat-zip.zip")
    d.sh("am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/uat-zip.zip")
    import_theme(d, "uat-zip")
    check(d.wait_text("只能导入主题文件", timeout=5, where="all", contains=True), "选 .zip 没有提示只认 .theme")
    d.back(after=1.0)
    d.sh("rm -f /sdcard/Download/uat-zip.zip")
    appearance_tab(d, "主题")
    check(not custom_item(d), "选 .zip 后主题列表里多了主题")
    d.step("导入")
    # the pushed file is a 3.0 theme: it goes straight in, only a 4.0 pack asks first
    import_theme(d, "uat-theme", confirm=False)
    # looked at once after a pause: wait_text would block when the text never comes, which is the pass
    time.sleep(2)
    check(not any(t.startswith("导入主题") and t.endswith("？") for t in d.screen().texts("all")),
          "导入 3.0 主题弹出了确认框")
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")
    o, b = kb_picture(d)
    check(o > 40 and b > 40, f"点了它，键盘背景不是那张图（橙 {o} 蓝 {b} / 1800）")
    d.step("导出")
    files = export_custom(d)
    check(files, "导出后下载里没有新文件")
    check(files and files[0].endswith(".theme"), f"导出的文件名不是 .theme：{files}")
    d.step("删除")
    delete_custom(d)
    appearance_tab(d, "主题")
    check(not custom_item(d), "删除后列表里还有它")
    d.open_page("text")
    # above the bottom row: the release build's default (Pixel) has a blue return key there
    o0, b0 = kb_picture(d, rows=0.75)
    lum = d.lum(kb_box(d))
    check(o0 < 10 and b0 < 10 and abs(lum - lum_default) < 25,
          f"键盘不是默认主题（图的橙 {o0} 蓝 {b0}，亮度 {lum:.0f}，加主题前 {lum_default:.0f}）")
    d.step("取消")
    # the exported file is a 4.0 pack: it asks 导入主题 <name>？ first
    import_theme(d, files[0], confirm=False)
    check(d.wait_text("导入主题", timeout=5, where="all", contains=True), "选导出的 .theme 没有弹出导入确认框")
    d.tap_text("取消", where="all", scroll=False, after=2.0)
    appearance_tab(d, "主题")
    check(not custom_item(d), "确认框点了取消，主题列表里多了主题")
    d.step("再导入")
    import_theme(d, files[0])
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")
    o, b = kb_picture(d)
    check(o > 40 and b > 40, f"选用导入的主题后键盘背景不是那张图（橙 {o} 蓝 {b} / 1800）")
    return f"选 .zip 被拒；确认框取消不留；导入、选用是那张图；导出 {files[0]}；删除后回到默认（亮度 {lum:.0f}）；导入后选用是那张图"


def push_file(d, local_path, filename):
    """[local_path] into 下载 as [filename], scanned so the file picker lists it"""
    d.sh(f"rm -f '/sdcard/Download/{filename}'")
    d.adb("push", local_path, f"/sdcard/Download/{filename}")
    # adb push keeps the file's own mtime: an old one sorts it out of the picker's recent list
    d.sh(f"touch '/sdcard/Download/{filename}'")
    d.sh(f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d 'file:///sdcard/Download/{filename}'")
    time.sleep(1)


def baidu_skin(path, finder=False):
    """a Baidu skin made here (no third party's skin in the repository): a blue panel, letters on an orange
    face with a transparent margin (the gap between keys), named UAT 皮肤 by uat. [finder]: zipped as macOS
    Finder zips a folder (all in one top folder), with a __MACOSX/ copy of every file's ._ resource fork beside it"""
    import io
    from PIL import Image, ImageDraw

    def png(im):
        out = io.BytesIO()
        im.save(out, "PNG")
        return out.getvalue()

    face = Image.new("RGBA", (162, 180), (0, 0, 0, 0))
    ImageDraw.Draw(face).rounded_rectangle((6, 6, 155, 173), 18, fill=(250, 120, 30, 255))
    letters = "".join(f"[KEY{i}]\nVIEW_RECT={(i % 10) * 108},{i // 10 * 150},108,150\nBACK_STYLE=1\nFORE_STYLE=3\nCENTER={c}\n"
                      for i, c in enumerate("qwertyuiopasdfghjklzxcvbnm"))
    files = {
        "Info.txt": "Name=UAT 皮肤\nAuthor=uat\n",
        "demo.png": png(Image.new("RGB", (300, 200), (30, 90, 220))),
        "res/keys.png": png(face),
        "res/keys.til": "[IMG1]\nSOURCE_RECT=0,0,162,180\nINNER_RECT=30,30,102,120\n",
        "res/panel.png": png(Image.new("RGB", (108, 60), (30, 90, 220))),
        "res/panel.til": "[IMG1]\nSOURCE_RECT=0,0,108,60\n",
        "port/res/default.css": "[STYLE1]\nNM_IMG=keys,1\nHL_COLOR=cccccc\n[STYLE2]\nNM_COLOR=aabbcc\n"
                                "[STYLE3]\nNM_COLOR=222222\n[STYLE4]\nNM_IMG=panel,1\n",
        "port/gen.ini": "[PANEL]\nSIZE=1080,600\nBACK_STYLE=4\n[CAND]\nVIEW_RECT=0,0,1080,126\n",
        "port/cand1.cnd": "[CAND]\nFORE_STYLE=3\n",
        "port/py_26.ini": letters + "[KEY90]\nBACK_STYLE=2\nFORE_STYLE=3\nCENTER=F38\n",
    }
    # Finder zips the folder itself: every file under one top folder, its ._ copy under __MACOSX/ the same way
    top = "UAT skin/" if finder else ""
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, data in files.items():
            z.writestr(top + name, data)
            if finder:
                head, _, base = (top + name).rpartition("/")
                z.writestr(f"__MACOSX/{head}/._{base}", b"\x00\x05\x16\x07" + bytes(80))


def spoiled_skin(path, how):
    """[baidu_skin]'s file as a tool against unpacking leaves it, all six at once where [how] is all; `encrypted`: in truth"""
    import io
    import struct
    plain = tempfile.NamedTemporaryFile(suffix=".bds")
    baidu_skin(plain.name)

    class Stream(io.RawIOBase):
        """not to be sought in: zipfile writes each file's sizes after it, as the flags' bit 3 says"""
        def __init__(self):
            self.out = bytearray()

        def writable(self):
            return True

        def write(self, b):
            self.out += b
            return len(b)

    does = {how} if how != "all" else {"marked", "elsewhere", "count", "descriptor", "folder"}
    made = Stream()
    with zipfile.ZipFile(plain.name) as src, zipfile.ZipFile(made, "w", zipfile.ZIP_DEFLATED) as z:
        if "folder" in does:
            z.writestr(zipfile.ZipInfo("Info.txt/"), b"")
        for n in src.namelist():
            z.writestr(n, src.read(n))
    b = made.out
    end = len(b) - 22
    at = struct.unpack_from("<I", b, end + 16)[0]
    while at < end:
        packed, _, name, extra, comment = struct.unpack_from("<IIHHH", b, at + 20)
        local = struct.unpack_from("<I", b, at + 42)[0]
        for flags in (at + 8, local + 6):
            if does & {"marked", "encrypted"}:
                b[flags] |= 1
            if "descriptor" in does:
                b[flags] &= ~8
        if "encrypted" in does:
            data = local + 30 + sum(struct.unpack_from("<HH", b, local + 26))
            for i in range(data, data + min(16, packed)):
                b[i] ^= 0xA5
        if "elsewhere" in does:
            for field in (20, 24, 42):
                struct.pack_into("<I", b, at + field, 0xFFFFFFFF)
        at += 46 + name + extra + comment
    if "count" in does:
        struct.pack_into("<HH", b, end + 8, 1, 1)
    with open(path, "wb") as f:
        f.write(b)


def bad_skins():
    """files no skin's importer may fall over: each name, its extension and bytes"""
    import io
    import random

    def packed(files):
        out = io.BytesIO()
        with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
            for n, data in files.items():
                z.writestr(n, data)
        return out.getvalue()

    with tempfile.NamedTemporaryFile(suffix=".bds") as f:
        baidu_skin(f.name)
        whole = open(f.name, "rb").read()
    yield "cut", "bds", whole[:len(whole) // 2]
    r = random.Random(1)
    for i in range(3):
        b = bytearray(whole)
        for _ in range(40):
            b[r.randrange(len(b))] = r.randrange(256)
        yield f"changed{i}", "bds", bytes(b)
    deep = "[" * 200000 + "]" * 200000
    yield "deep-yaml", "yaml", ("style: " + deep + "\npreset_color_schemes: {}\n").encode()
    yield "deep-json", "flex", packed({"extension.json": deep, "stylesheets/a.json": '{"a":' * 100000 + "1" + "}" * 100000})
    inner = whole
    for _ in range(50):
        inner = packed({"a.bds": inner})
    yield "deep-zip", "zip", inner
    yield "bomb", "bds", packed({"res/a.png": bytes(30 << 20), "port/gen.ini": "[PANEL]"})
    yield "bombs", "bds", packed({f"res/{i}.png": bytes(1 << 20) for i in range(200)})
    yield "sealed", "ssf", b"Skin\x03\0\0\0" + bytes(r.randrange(256) for _ in range(4096))


def skin_colours(d):
    """how much of the keyboard is the skin's orange (the keys) and blue (the panel)"""
    x0, y0, x1, y1 = kb_box(d)
    px = list(d.png().crop((x0, y0, x1, y1)).convert("RGB").resize((60, 30)).getdata())
    return (sum(1 for r, g, b in px if r > 200 and 90 < g < 150 and b < 70),
            sum(1 for r, g, b in px if b > 180 and r < 70 and 60 < g < 120))


def face_seams(d, label):
    """pixels on lines from the key [label]'s centre out to its face's edges (left, right, up, down) that lean from
    the face's colour toward the panel's, in runs of 1-2 px with face on both sides: a seam between two nine-slice
    pieces lets the panel show through as a thin line. Each half-line walks out until the gap round the key (4 or
    more pixels near the panel's colour) or a key and a half's pitch, so it crosses the seams near the face's edges
    whatever the key's width (退格 is one and a half letters wide). The face's colour is the line's middle, so a
    pressed (darker) face is judged alike; the panel's is the gap between g and h. A pixel off the face-panel line
    (a letter, an icon) is not a seam"""
    # standard height only: the walk stops at a 4 px gap, and 紧凑's ~1 dp gap would read as the next key's seam
    k = d.keys(refresh=True)
    missing = [n for n in (label, "h", "g", "t") if n not in k]
    check(not missing, f"量键面拼缝要的键不在屏幕上：{missing}")
    cx, cy = (int(v) for v in k[label])
    px_, py_ = int(abs(k["h"][0] - k["g"][0])), int(abs(k["g"][1] - k["t"][1]))
    im = d.png().convert("RGB")
    w, h = im.size
    mid = [im.getpixel((x, cy)) for x in range(max(0, cx - px_ // 4), min(w, cx + px_ // 4))]
    face = [sorted(p[c] for p in mid)[len(mid) // 2] for c in range(3)]
    panel = im.getpixel((int((k["g"][0] + k["h"][0]) / 2), int(k["g"][1])))
    v = [panel[c] - face[c] for c in range(3)]
    vv = sum(a * a for a in v) or 1

    def toward(p):   # 0 the face, 1 the panel; None off the line between them
        dlt = [p[c] - face[c] for c in range(3)]
        t = sum(dlt[c] * v[c] for c in range(3)) / vv
        off = sum((dlt[c] - t * v[c]) ** 2 for c in range(3)) ** 0.5
        return t if off < 0.08 * vv ** 0.5 + 8 else None

    bad = []
    for dx, dy, reach in ((1, 0, px_), (-1, 0, px_), (0, 1, py_), (0, -1, py_)):
        run, gap = [], 0
        for i in range(1, int(1.5 * reach)):
            x, y = cx + dx * i, cy + dy * i
            if not (0 <= x < w and 0 <= y < h):
                break
            p = im.getpixel((x, y))
            t = toward(p)
            gap = gap + 1 if t is not None and t > 0.6 else 0
            if gap >= 4:   # the gap round the key: the face ends here
                break
            if t is not None and t > 0.12:
                run.append(p)
            else:
                if 0 < len(run) <= 2:
                    bad += run   # a thin line leaning to the panel, face on both sides: a seam
                run = []
    return bad


def real_skins(d, folder):
    """each skin in [folder] imported: one taken is shot on the 26 keys, the nine keys and the symbols, then
    deleted; one refused, its reason shot. The pictures are for a person to look at"""
    seen = []
    for f in sorted(os.listdir(folder)):
        if not f.lower().endswith((".bds", ".bdi", ".ssf", ".flex", ".zip", ".yaml")):
            continue
        d.step(f"真皮肤 {f}")
        ext = f.rsplit(".", 1)[1].lower()
        stem = f"uat-real-{len(seen)}"
        push_file(d, os.path.join(folder, f), f"{stem}.{ext}")
        import_theme(d, stem, confirm=False)
        time.sleep(2)
        s = d.screen()
        if not any(t.startswith("导入主题") and t.endswith("？") for t in s.texts("all")):
            d.shot("full", f"{f}：拒绝")
            seen.append(f"{f} 拒绝")
            d.back(after=1.0)
            d.sh(f"rm -f /sdcard/Download/{stem}.{ext}")
            continue
        d.shot("full", f"{f}：确认框")
        d.tap_text("导入", where="all", scroll=False, after=3.0)
        appearance_tab(d, "主题")
        item = custom_item(d)
        check(item, f"{f} 导入后主题列表里没有它")
        d.tap(item.c, 1.5)
        d.open_page("text")
        d.shot("kb", f"{f}：26 键")
        pinyin_keyboard(d, "九键")
        d.open_page("text")
        d.shot("kb", f"{f}：九键")
        pinyin_keyboard(d, "全键盘")
        d.open_page("text")
        s = d.screen()
        n = s.find(text="符", where="ime") or s.find(desc="符号", where="ime")
        if n:
            d.tap(n.c, 0.8)
            d.shot("kb", f"{f}：符号")
        delete_custom(d)
        d.sh(f"rm -f /sdcard/Download/{stem}.{ext}")
        seen.append(f"{f} 收下")
    return seen


@case("ST-101", base="B0-设置", mutates=True)
def st101(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    p = os.path.join(tempfile.gettempdir(), f"uat-skin-{d.port}.bds")
    baidu_skin(p)
    push_file(d, p, "uat-skin.bds")
    os.remove(p)
    d.step("导入皮肤")
    import_theme(d, "uat-skin", confirm=False)
    check(d.wait_text("导入主题 UAT 皮肤", timeout=8, where="all", contains=True), "选 .bds 没有弹出导入确认框")
    s = d.screen()
    texts = " ".join(s.texts("all"))
    d.shot("full", "皮肤的确认框")
    check("uat" in texts, "确认框里没有作者 uat")
    check("从别的输入法的皮肤转换而来" in texts and "按键的位置和大小" in texts, f"确认框没列出没转过来的：{texts[:200]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")
    d.shot("kb", "选用转换来的皮肤")
    # held for the shot, as a pressed key is darker; the seams are measured on 退格, which has no bubble over its face
    seams = face_seams(d, "g")
    check(not seams, f"g 的键面上有九宫格拼缝（偏蓝的像素 {seams[:5]}）")
    z = d.keys(refresh=True)["z"]
    d.touch(("down", z[0], z[1]))
    try:
        d.shot("kb", "按住 z：变暗（长按气泡可能也弹出）")
    finally:
        d.touch(("up", z[0], z[1]))
    bk = d.keys(refresh=True)["bksp"]
    d.touch(("down", bk[0], bk[1]))
    try:
        pressed = face_seams(d, "bksp")
    finally:
        d.touch(("up", bk[0], bk[1]))
    d.clear()
    check(not pressed, f"按住的退格键面上有九宫格拼缝（偏蓝的像素 {pressed[:5]}）")
    o, b = skin_colours(d)
    check(o > 300 and b > 40, f"键盘不是皮肤的橙键蓝底（橙 {o} 蓝 {b} / 1800）")
    d.step("紧凑高度的键缝")
    v0, h0 = key_gaps(d)
    appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    v1, h1 = key_gaps(d)
    d.shot("kb", "皮肤：紧凑")
    gaps = f"上下/左右缝 dp：标准 {v0}/{h0}，紧凑 {v1}/{h1}"
    # about four tenths (BaiduSkin's 2 dp a side to Gap.compact's 1), a pixel's rounding either way
    check(1 <= v1 <= v0 * 0.6 and abs(h1 - h0) <= 1.6, f"紧凑时皮肤的上下缝没缩到约四成或左右缝变了：{gaps}")
    appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "标准")
    d.step("Finder 打包的 zip")
    mac = os.path.join(tempfile.gettempdir(), f"uat-skin-mac-{d.port}.zip")
    baidu_skin(mac, finder=True)
    push_file(d, mac, "uat-skin-mac.zip")
    os.remove(mac)
    import_theme(d, "uat-skin-mac", confirm=False)
    check(d.wait_text("导入主题 UAT 皮肤", timeout=8, where="all", contains=True), "带 __MACOSX/ 的 zip 没有弹出导入确认框")
    d.shot("full", "Finder 打包的 zip 的确认框")
    d.back(after=1.0)
    d.step("坏的皮肤")
    bad = os.path.join(tempfile.gettempdir(), f"uat-bad-{d.port}.ssf")
    with open(bad, "wb") as out:
        out.write(b"Skin\x03\x00" + os.urandom(2000))
    push_file(d, bad, "uat-bad.ssf")
    os.remove(bad)
    import_theme(d, "uat-bad", confirm=False)
    check(d.wait_text("这个搜狗皮肤读不出来", timeout=8, where="all", contains=True), "选坏的 .ssf 没有说原因")
    d.shot("full", "坏皮肤的提示")
    d.back(after=1.0)
    appearance_tab(d, "主题")
    check(custom_item(d) and custom_item(d).texts()[:1] == item.texts()[:1], "选了坏皮肤后主题列表变了")
    real = os.environ.get("UAT_SKINS")
    extra = real_skins(d, real) if real else []
    d.sh("rm -f /sdcard/Download/uat-skin.bds /sdcard/Download/uat-skin-mac.zip /sdcard/Download/uat-bad.ssf")
    return f"皮肤收下、确认框列出没转过来的、选用是橙键蓝底（橙 {o} 蓝 {b}）、键面没有拼缝；{gaps}；Finder 的 zip 也认；坏皮肤说读不出来" + \
        (f"；真皮肤：{'、'.join(extra)}" if extra else "")


# ICON_COLORS of SkinUatSamples: backspace, pressed backspace, shift, once, locked, enter
SKIN_ICONS = [(0xE5, 0x39, 0x35), (0x8E, 0x24, 0xAA), (0x43, 0xA0, 0x47), (0x1E, 0x88, 0xE5), (0xFD, 0xD8, 0x35), (0x6D, 0x4C, 0x41)]
# the unshifted Shift's pressed picture: never drawn on a Shift shifted or locked
SKIN_SHIFT_PRESSED = (0x00, 0xAC, 0xC1)
SKIN_FACES = {"letter": (0xFF, 0x99, 0x33), "function": (0x88, 0x99, 0xAA), "pressed": (0x44, 0x77, 0xFF)}
SKIN_PANELS = {"": (0x20, 0x50, 0xA0), "light/": (0x20, 0x50, 0xA0), "dark/": (0x10, 0x10, 0x10)}


def baidu_skin_full(path, name, roots=("",), icons=False, press=False):
    """the Baidu skin of SkinUatSamples.baidu, in solid colours a screenshot can measure: letters orange, the
    function keys grey, a pressed key blue, the panel blue (black under dark/). [icons]: backspace (pressed another),
    shift's three states (unshifted pressed another, SKIN_SHIFT_PRESSED) and enter as colour pictures (SKIN_ICONS); [press]: backspace pressed shrinks to 90% in 255 ms
    (backspace: a held letter's bubble would cover its face)"""
    import io
    from PIL import Image, ImageDraw

    def png(im):
        out = io.BytesIO()
        im.save(out, "PNG")
        return out.getvalue()

    def face(colour, w=162, h=180, m=6):
        im = Image.new("RGBA", (w, h), (0, 0, 0, 0))
        ImageDraw.Draw(im).rectangle((m, m, w - m - 1, h - m - 1), fill=colour + (255,))
        return im

    files = {"Info.txt": f"[Info]\nName={name}\nAuthor=uat\nVersion=1\n", "demo.png": png(Image.new("RGB", (400, 300), (0x33, 0x66, 0x99)))}
    for r in roots:
        atlas = Image.new("RGBA", (600, 200), (0, 0, 0, 0))
        atlas.paste(face((0x33, 0x33, 0x33) if "dark" in r else SKIN_FACES["letter"]), (0, 0))
        atlas.paste(face(SKIN_FACES["function"]), (200, 0))
        atlas.paste(face(SKIN_FACES["pressed"]), (400, 0))
        files[r + "res/keys.png"] = png(atlas)
        files[r + "res/keys.til"] = ("[IMG1]\nSOURCE_RECT=0,0,162,180\nINNER_RECT=30,30,102,120\n"
                                     "[IMG2]\nSOURCE_RECT=200,0,162,180\nINNER_RECT=230,30,102,120\n[IMG3]\nSOURCE_RECT=400,0,162,180\n")
        files[r + "res/panel.png"] = png(Image.new("RGB", (1080, 600), SKIN_PANELS[r]))
        files[r + "res/panel.til"] = "[IMG1]\nSOURCE_RECT=0,0,1080,600\n"
        css = ("[STYLE1]\nNM_IMG=keys,1\nHL_IMG=keys,3\n[STYLE2]\nNM_IMG=keys,2\nHL_IMG=keys,3\n[STYLE3]\nNM_COLOR=ffffff\nHL_COLOR=ffff00\n"
               "[STYLE4]\nNM_IMG=panel,1\n[STYLE5]\nNM_COLOR=CC336699\n[STYLE6]\nNM_COLOR=ff6600\n"
               f"[STYLE10]\nNM_COLOR={'eeeeee' if 'dark' in r else '112233'}\nHL_COLOR=ff0000\n[STYLE11]\nNM_COLOR=ff00aa00\n")
        fore = {"F36": "3", "F10": "3", "F39": "3"}
        more = {"F36": "", "F10": "", "F39": ""}
        tips = ""
        if icons:
            pictures = SKIN_ICONS + [SKIN_SHIFT_PRESSED]
            atlas = Image.new("RGBA", (48 * len(pictures), 48), (0, 0, 0, 0))
            for i, c in enumerate(pictures):
                # two colours each, the left half its own: one colour alone would be taken as a tint
                atlas.paste(face((255, 255, 255), 48, 48, 8), (48 * i, 0))
                ImageDraw.Draw(atlas).rectangle((48 * i + 8, 8, 48 * i + 23, 39), fill=c + (255,))
            files[r + "res/icons.png"] = png(atlas)
            files[r + "res/icons.til"] = "".join(f"[IMG{i + 1}]\nSOURCE_RECT={48 * i},0,48,48\n" for i in range(len(pictures)))
            css += "[STYLE20]\nNM_IMG=icons,1\nHL_IMG=icons,2\n[STYLE21]\nNM_IMG=icons,3\nHL_IMG=icons,7\n[STYLE22]\nNM_IMG=icons,4\n" \
                   "[STYLE23]\nNM_IMG=icons,5\n[STYLE24]\nNM_IMG=icons,6\n"
            fore = {"F36": "20", "F10": "21", "F39": "24"}
            more["F10"] = "STAT_STYLE=S1_1|S2_2\n"
            tips = "[TIP1]\nFORE_STYLE=22\n[TIP2]\nFORE_STYLE=23\n"
        if press:
            files[r + "port/res/anim.ini"] = "[ANIM1]\nTYPE=4\nFROM=100,100\nTO=90,90\nDURATION=255\n"
            css += "[STYLE12]\nPRESS_ANIM=1\n"
            more["F36"] += "ANIM_STYLE=12\n"
        files[r + "port/res/default.css"] = css
        files[r + "port/gen.ini"] = "[PANEL]\nSIZE=1080,600\nBACK_STYLE=4,5\n[CAND]\nLAYOUT_NAME=cand1\nVIEW_RECT=0,0,1080,126\n[INPUT]\nFORE_STYLE=6\n"
        files[r + "port/cand1.cnd"] = "[CAND]\nBACK_STYLE=5\nFORE_STYLE=3\nFIRST_FORE=6\n"
        keys = []

        def key(x, y, w, back, f, centre):
            keys.append(f"[KEY{len(keys) + 1}]\nVIEW_RECT={x},{y},{w},150\nBACK_STYLE={back}\nFORE_STYLE={f}\n{more.get(centre, '')}CENTER={centre}\n")
        for i, c in enumerate("qwertyuiop"):
            key(i * 108, 0, 108, 1, "10,11", c)
        for i, c in enumerate("asdfghjkl"):
            key(54 + i * 108, 150, 108, 1, "10,11", c)
        key(0, 300, 162, 2, fore["F10"], "F10")
        for i, c in enumerate("zxcvbnm"):
            key(162 + i * 108, 300, 108, 1, "10,11", c)
        key(918, 300, 162, 2, fore["F36"], "F36")
        x = 0
        for c, w in (("F1", 160), ("F6", 120), ("F38", 520), ("F12", 120), ("F39", 160)):
            key(x, 450, w, 2, fore.get(c, "3"), c)
            x += w
        files[r + "port/py_26.ini"] = "".join(keys) + tips
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        for n, data in files.items():
            z.writestr(n, data)


def use_skin(d, path, filename):
    """[path] pushed as [filename], imported (导入 on its confirm dialog) and picked, the test page's keyboard up"""
    push_file(d, path, filename)
    os.remove(path)
    import_theme(d, filename.rsplit(".", 1)[0])
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, f"导入 {filename} 后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")
    return item


def near(d, label, colour, im=None, half=0.5):
    """pixels within 60 (summed over RGB) of [colour] in a box round the key [label], [half] a letter's pitch each side"""
    k = d.keys(refresh=True)
    check(label in k and "g" in k and "h" in k, f"键盘上找不到 {label}")
    pitch = abs(k["h"][0] - k["g"][0])
    cx, cy = k[label]
    im = (im or d.png()).convert("RGB")
    box = im.crop((int(cx - pitch * half), int(cy - pitch * 0.6), int(cx + pitch * half), int(cy + pitch * 0.6)))
    return sum(1 for p in box.getdata() if sum(abs(a - b) for a, b in zip(p, colour)) < 60)


@case("ST-201", base="B0-设置", mutates=True)
def st201(d):
    """the device's smoke: each icon the skin's colour picture, the first press of backspace its pressed one, the
    version 0.6.3; each icon's file and the export are SkinImportUatTest's"""
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    p = os.path.join(tempfile.gettempdir(), f"uat-skin-icons-{d.port}.bds")
    baidu_skin_full(p, "uat 图标皮肤", icons=True)
    item = use_skin(d, p, "uat-skin-icons.bds")
    red, purple, green, blue, yellow, brown = SKIN_ICONS
    # a textarea: Return is 换行 there, the one action the skin's picture stands for
    d.open_page("sentence")
    d.shot("kb", "皮肤的图标")
    got = {"退格": near(d, "bksp", red), "Shift": near(d, "shift", green), "回车": near(d, "enter", brown)}
    check(all(n > 20 for n in got.values()), f"图标不是皮肤的彩色图：{got}")
    bk = d.keys()["bksp"]
    d.touch(("down", bk[0], bk[1]))
    try:
        im = d.png()
    finally:
        d.touch(("up", bk[0], bk[1]))
    d.clear()
    held = (near(d, "bksp", purple, im), near(d, "bksp", red, im))
    check(held[0] > 20 and held[1] < 5, f"第一次按住退格不是按下的那张图（紫 {held[0]} 红 {held[1]}）")
    sh = d.keys()["shift"]
    d.tap(sh, 0.8)
    once = near(d, "shift", blue)
    d.shot("kb", "Shift 点一下：单次的图")
    time.sleep(1.0)
    d.tap(sh, 0.8)   # back to 未按
    time.sleep(1.0)
    d.touch(("down", sh[0], sh[1]), ("up", sh[0], sh[1]), ("sleep", 0.1), ("down", sh[0], sh[1]), ("up", sh[0], sh[1]))
    time.sleep(0.8)
    locked = near(d, "shift", yellow)
    d.shot("kb", "Shift 点两下：锁定的图")
    # held past the long press it stays locked: the locked picture, not the unshifted one's pressed picture
    d.touch(("down", sh[0], sh[1]))
    try:
        im = d.png()
    finally:
        d.touch(("up", sh[0], sh[1]))
    held = (near(d, "shift", yellow, im), near(d, "shift", SKIN_SHIFT_PRESSED, im))
    check(once > 20 and locked > 20, f"Shift 单次、锁定不是各自的图（蓝 {once} 黄 {locked}）")
    check(held[0] > 20 and held[1] < 5, f"锁定时按住 Shift 不是锁定那张图（黄 {held[0]} 按下图 {held[1]}）")
    d.open_page("search")
    search = near(d, "enter", brown)
    d.shot("kb", "搜索框里的回车：皮肤的「搜索」图不转，是自带的")
    check(search < 5, f"搜索框里的回车用了常态回车的图（{search}）")
    appearance_tab(d, "主题")
    theme_action(d, custom_item(d), "信息")
    texts = " ".join(d.screen().texts("all"))
    d.shot("full", "主题信息")
    check("0.6.3" in texts, f"信息里没写 0.6.3：{texts[:200]}")
    d.back(after=1.0)
    delete_custom(d)
    d.sh("rm -f /sdcard/Download/uat-skin-icons.bds")
    return f"图标都是皮肤的（{got}）；第一次按住退格紫 {held[0]}；Shift 单次蓝 {once}、锁定黄 {locked}；搜索框回车是自带的（棕 {search}）；信息 0.6.3"


@case("ST-203", base="B0-设置", mutates=True)
def st203(d):
    """the device's smoke: the encrypted Sogou skin and its plain copy (make-skin-fixtures.mjs's warm.ssf and
    warm-plain.ssf) ask the same; the files alike are SkinImportUatTest's"""
    if not shutil.which("node"):
        raise Blocked("这台电脑没有 node，做不出加密的搜狗皮肤")
    repo = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    tmp = tempfile.mkdtemp()
    r = subprocess.run(["node", os.path.join(repo, "web", "theme-maker", "tools", "make-skin-fixtures.mjs"), tmp],
                       capture_output=True, text=True, timeout=120)
    if r.returncode:
        raise Blocked(f"node 做不出样本：{r.stderr[-300:]}")
    asked = []
    try:
        for src, name in (("warm.ssf", "uat-sogou-enc.ssf"), ("warm-plain.ssf", "uat-sogou.ssf")):
            push_file(d, os.path.join(tmp, src), name)
            import_theme(d, name.rsplit(".", 1)[0], confirm=False)
            check(d.wait_text("导入主题", timeout=8, where="all", contains=True), f"选 {name} 没有弹出导入确认框")
            texts = d.screen().texts("all")
            # the dialog's own lines: the status bar's clock and notifications around it change
            at = next(i for i, t in enumerate(texts) if t.startswith("导入主题"))
            check("导入" in texts[at:], f"{name} 的确认框里没有「导入」按钮：{texts[at:at + 10]}")
            asked.append(texts[at:texts.index("导入", at) + 1])
            d.shot("full", f"{name} 的确认框")
            # the first left: imported, the second's dialog would say it replaces it
            if len(asked) == 1:
                d.back(after=1.0)
            else:
                d.tap_text("导入", where="all", scroll=False, after=3.0)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    check(asked[0] == asked[1], f"加密的和明文的确认框不一样：{asked[0][:10]} / {asked[1][:10]}")
    check(not any("加密" in t for t in asked[0]), "确认框里出现了「加密」")
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")
    d.shot("kb", "加密的搜狗皮肤选用后")
    delete_custom(d)
    d.sh("rm -f /sdcard/Download/uat-sogou-enc.ssf /sdcard/Download/uat-sogou.ssf")
    return "加密的和明文的确认框一样，没有「加密」两个字，导入后能选用"


@case("ST-209", base="B0-设置", mutates=True)
def st209(d):
    """the device's half: the dark picture drawn in dark mode, the light one in light; the export is SkinImportUatTest's"""
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", True)
    p = os.path.join(tempfile.gettempdir(), f"uat-skin-dark-{d.port}.bds")
    baidu_skin_full(p, "uat 深色皮肤", roots=("light/", "dark/"))
    use_skin(d, p, "uat-skin-dark.bds")

    def panel():
        # between g and h: the panel's picture, no key on it
        k = d.keys(refresh=True)
        x, y = (k["g"][0] + k["h"][0]) / 2, k["g"][1]
        return d.png().convert("RGB").getpixel((int(x), int(y)))
    light = panel()
    d.shot("kb", "浅色：蓝色的背景图")
    d.sh("cmd uimode night yes")
    try:
        time.sleep(1.5)
        d.open_page("text")
        dark = panel()
        d.shot("kb", "深色：黑色的背景图")
    finally:
        d.sh("cmd uimode night no")
    time.sleep(1.5)
    d.open_page("text")
    back = panel()
    delete_custom(d)
    d.sh("rm -f /sdcard/Download/uat-skin-dark.bds")
    check(light[2] > 120 and back[2] > 120, f"浅色时不是浅色版的蓝背景：{light} / 切回后 {back}")
    check(max(dark) < 60, f"深色时不是深色版的黑背景：{dark}")
    return f"背景 浅 {light}、深 {dark}、切回 {back}"


case("ST-402", needs="manual:两条滑块拖着看预览，再换导航方式、横过来看；数由 BottomPaddingPreferenceTest、KeyboardAreaTest、ImeRoomViewTest 查")(lambda d: None)
case("ST-403", needs="manual:要先装 0.7.3 选「多」再覆盖安装；数由 ImeRoomViewTest、BottomPaddingPreferenceTest 查")(lambda d: None)
case("ST-141", needs="manual:横屏的主题预览和键盘比高度（常见手机和折叠屏、三键和手势导航）；预览用的可用高度由 KeyboardAreaTest.theRoomPredictedLeavesTheStatusBarAndTheInputMethodsBarOut 查")(lambda d: None)


@case("ST-39", base="B0-设置", mutates=True)
def st39(d):
    def preview_gap():
        # the blank under the preview's keys: the nav bar's height is left out of it when 贴底
        s = d.screen()
        pv = preview_box(d, s)
        below = [n.b[1] for n in s.app() if n.b[1] >= pv[3] - 1 and n.b[0] < pv[2] and n.b[2] > pv[0]]
        d.shot((pv[0], pv[1], pv[2], min(below, default=pv[3]) + 10), "预览下方")
        return min(below) - pv[3] if below else None

    d.open_page("text")
    k0 = keys_box(d)
    appearance_tab(d, "大小与样式")
    g0 = preview_gap()
    choose(d, "键盘底部边距", "贴底")
    g1 = preview_gap()
    d.open_page("text")
    k1 = keys_box(d)
    appearance_tab(d, "大小与样式")
    choose(d, "键盘底部边距", "跟随主题")
    g2 = preview_gap()
    d.open_page("text")
    k2 = keys_box(d)
    check(k1[3] > k0[3] + 10, f"贴底没下移：键区底 {k0[3]} → {k1[3]}")
    check(abs(k2[3] - k0[3]) <= 2, f"选回跟随主题没回原位：键区底 {k0[3]} → {k2[3]}")
    check(g0 is not None and g1 is not None and g1 < g0 - 10, f"贴底时预览下方的空白没少：{g0} → {g1}")
    check(g2 is not None and abs(g2 - g0) <= 2, f"选回跟随主题预览下方的空白没回来：{g0} → {g2}")
    return f"键区底 跟随主题 {k0[3]} → 贴底 {k1[3]} → 跟随主题 {k2[3]}；预览下空白 {g0} → {g1} → {g2}"




def record_change(d, y0, y1, act):
    """screenrecord the band y0..y1 while act() runs; returns (in-between frames, frames): a change
    drawn at once has none, an animated one several"""
    from PIL import Image, ImageChops
    tmp = tempfile.mkdtemp(prefix="uat-rec-")
    try:
        rec = subprocess.Popen(["adb", "-s", d.serial, "shell", "screenrecord", "--time-limit", "3",
                                "/sdcard/uat-rec.mp4"])
        time.sleep(1.0)
        act()
        rec.wait(timeout=20)
        d.adb("pull", "/sdcard/uat-rec.mp4", os.path.join(tmp, "r.mp4"))
        subprocess.run(["ffmpeg", "-loglevel", "quiet", "-i", os.path.join(tmp, "r.mp4"), "-fps_mode", "passthrough",
                        "-vf", f"crop=1080:{y1 - y0}:0:{y0},scale=216:-1", os.path.join(tmp, "f%04d.png")])
        frames = [Image.open(os.path.join(tmp, f)).convert("L") for f in sorted(os.listdir(tmp)) if f.endswith(".png")]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    if len(frames) < 2:
        raise Blocked(f"录屏只有 {len(frames)} 帧")

    def diff(a, b):
        h = ImageChops.difference(a, b).histogram()
        return sum(i * c for i, c in enumerate(h)) / (a.width * a.height)
    ds = [diff(f, frames[0]) for f in frames]
    top = max(ds)
    if top < 1:
        raise Blocked("录屏里这一块没变")
    # the coming in only, from a tenth, up to the first frame most of the way there
    there = next(i for i, x in enumerate(ds) if x >= 0.85 * top)
    # only the run right before it: noise earlier in the recording is not the coming in
    n = 0
    while n < there and ds[there - 1 - n] > 0.1 * top:
        n += 1
    return n, len(frames)


def record_toolbar(d):
    """the bar while the toolbar opens (then closed again)"""
    b = d.screen().find(desc="展开工具栏", where="ime")
    if not b:
        raise Blocked("没有展开工具栏的按钮")
    r = record_change(d, b.b[1], b.b[3], lambda: d.tap(b.c, 1.0))
    d.tap_text("隐藏工具栏", where="ime", scroll=False, after=0.5)
    return r


def record_panel(d):
    """the keyboard's area while the clipboard panel replaces the keys (then ← back to them)"""
    d.expand_toolbar()
    s = d.screen()
    clip = s.find(desc="剪贴板", where="ime")
    kb = s.find(rid="keyboard_view", where="ime")
    if not clip or not kb:
        raise Blocked(f"工具栏上没有剪贴板图标：{[n.desc for n in s.ime() if n.desc][:10]}")
    r = record_change(d, kb.b[1], kb.b[3], lambda: d.tap(clip.c, 1.0))
    back = d.screen().find(desc="返回键盘", where="ime")
    if back:
        d.tap(back.c, 0.8)
    return r


@case("ST-26", base="B0-设置", mutates=True, visual=True)
def st26(d):
    # the animator scale at 5: at 1 the panel's animation is about two frames, at the edge of what is recorded
    d.sh("settings put global animator_duration_scale 5")
    try:
        d.open_page("text")
        on, n_on = record_toolbar(d)
        pon, _ = record_panel(d)
    finally:
        d.sh("settings put global animator_duration_scale 1")
    appearance_tab(d, "大小与样式")
    d.switch("禁用动画", True)
    d.open_page("text")
    off, n_off = record_toolbar(d)
    poff, _ = record_panel(d)
    if on < 2:
        raise Blocked(f"开着动画时也只录到 {on} 个过渡帧（共 {n_on} 帧），分不出来")
    if pon < 2:
        raise Blocked(f"开着动画时剪贴板面板也只录到 {pon} 个过渡帧，分不出来")
    check(off <= 1, f"禁用动画后工具栏仍有 {off} 个过渡帧（开着时 {on}）")
    check(poff <= 1, f"禁用动画后剪贴板面板仍有 {poff} 个过渡帧（开着时 {pon}）")
    # asserted on the JVM, as a recording cannot tell it; here a look
    d.step("禁用动画时的提示")
    script("05-toolbar").copy_word(d, "公园", at_copy=lambda: d.shot("full", "禁用动画，复制后的提示"))
    # Android's own 移除动画 does the same with the setting off
    d.step("系统移除动画")
    appearance_tab(d, "大小与样式")
    d.switch("禁用动画", False)
    d.sh("settings put global animator_duration_scale 0")
    try:
        d.open_page("text")
        sys0, _ = record_toolbar(d)
        script("05-toolbar").copy_word(d, "公园", at_copy=lambda: d.shot("full", "系统移除动画，复制后的提示"))
    finally:
        d.sh("settings put global animator_duration_scale 1")
    check(sys0 <= 1, f"系统移除动画后工具栏仍有 {sys0} 个过渡帧")
    return (f"过渡帧：工具栏 开着 {on}、禁用后 {off}、系统移除动画 {sys0}；剪贴板面板 开着 {pon}、禁用后 {poff}；"
            "复制的提示看图")


@case("ST-29", base="B0-设置", mutates=True)
def st29(d):
    home(d, "更多选项")
    d.goto("开发者", "实时日志")
    time.sleep(1.5)
    s = d.screen()
    lines = [n.text for n in s.app() if n.text[:2] in ("V/", "D/", "I/", "W/", "E/") or "beginning of" in n.text]
    exp = s.find(desc="导出") or s.find(text="导出")
    check(len(lines) >= 3, f"日志页 {s.texts()[:6]}")
    check(exp, "日志页没有导出")
    d.back()
    # with the inspector on, the keyboard's … area has a button showing the field's EditorInfo
    d.switch("编辑器信息 (EditorInfo) 检查器", True)
    d.open_page("url")
    d.expand_toolbar()
    d.tap_text("状态区域", where="ime", scroll=False)
    d.tap_text("编辑器信息 (EditorInfo) 检查器", where="ime", scroll=False, after=1.0)
    alltext = ""
    for _ in range(8):
        s = d.screen()
        alltext += " " + " ".join(n.text for n in s.ime() if n.text)
        if "TYPE_TEXT_VARIATION_URI" in alltext:
            break
        kb = s.find(rid="input_window", where="ime")
        y0, y1 = (kb.b[1], kb.b[3]) if kb else (1546, 2208)
        d.swipe((540, y1 - 80), (540, y0 + 80), 400)
    i = alltext.find("inputType")
    check("TYPE_TEXT_VARIATION_URI" in alltext, f"检查器里没有 TYPE_TEXT_VARIATION_URI：{alltext[i:i + 120] if i >= 0 else alltext[-160:]}")
    return f"日志 {len(lines)} 行、有导出；检查器显示 TYPE_TEXT_VARIATION_URI（在键盘 … 里，不在设置页）"




@case("ST-48")
def st48(d):
    # the IME window's touchable region holds the strip, not the app's room around it; the rest is the JVM's
    d.type("nihao")
    s = d.screen()
    row = d.code_row(s)
    check(row is not None, "打字时没有编码行")
    x0, y0, x1, y1 = row.b
    region = d.ime_touchable_region()
    gap = int(20 * d.dpx())
    inside = region_has(region, (x0 + x1) // 2, (y0 + y1) // 2)
    above = region_has(region, (x0 + x1) // 2, y0 - gap)
    beside = region_has(region, x1 + gap, (y0 + y1) // 2)
    d.clear()
    after = region_has(d.ime_touchable_region(), (x0 + x1) // 2, (y0 + y1) // 2)
    # outside the keyboard: the band the keyboard takes, its full width, starts at the strip's bottom
    band = [r for r in region if r[0] <= 0 and r[2] >= x1 + gap]
    check(band and abs(min(r[1] for r in band) - y1) <= 2, f"浮条 {row.b} 不在键盘 {band} 上面")
    check(inside and not above and not beside and not after,
          f"浮条上 {inside}，上方 {above}，右边 {beside}，消失后 {after}")
    return f"浮条 {row.b}，触摸区只在浮条和键盘"


def region_has(rects, x, y):
    return any(a <= x < c and b <= y < e for a, b, c, e in rects)


case("ST-56", needs="manual:主题制作网页 0.6.0 起提供；在电脑浏览器上手工跑（改名成内置主题的名字再保存）")(lambda d: None)

case("ST-76", needs="manual:主题制作网页；在电脑浏览器上手工跑（要手改包里的 theme.xml 和特效图片）")(lambda d: None)
case("ST-410", needs="manual:网页的 AI 技能包；在电脑上用一个 AI 工具手工跑，再把做好的文件导入手机")(lambda d: None)
case("ST-25", needs="manual:Android 10–12 的中文手机或 youmo29 上应用选 English 后看语音输入页语音包那一行（其余在 JVM 上断言）")(lambda d: None)
case("ST-252", needs="manual:主题制作网页；要安卓手机的 Chrome 看系统文件选择里 .theme 能不能选，规则由 node --test 查")(lambda d: None)
case("ST-262", needs="manual:主题制作网页；预览上方的键盘一排在浏览器上看，能画哪些板由 node --test 查")(lambda d: None)
case("ST-263", needs="manual:主题制作网页；多选和一组键的写法由 node --test 和 panels-smoke 查，导入 App 后的颜色在设备上看")(lambda d: None)
case("ST-264", needs="release:要 0.7.0 的正式包改滑动列、备份再覆盖安装；发版时手动跑")(lambda d: None)
case("ST-261", needs="manual:要上浅下深的背景图做两个主题，三键导航的模拟器和 One UI 7、ColorOS/OxygenOS 真机上截图量导航栏和两侧边距的颜色、切导航方式看重新上色；规则由 NavbarTintTest、WindowThemeTest 查")(lambda d: None)
@case("ST-351", base="B0-设置", mutates=True, visual=True)
def st350(d):
    fixture = os.path.join(os.path.dirname(__file__), "..", "fixtures", "theme-im-key", "theme.xml")
    with tempfile.TemporaryDirectory() as tmp:
        p = os.path.join(tmp, "uat-im-key.theme")
        with zipfile.ZipFile(p, "w") as z:
            z.write(fixture, "theme.xml")
        push_download(d, p, "uat-im-key")
    import_theme(d, "uat-im-key")
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")

    def faces():
        # a corner of the face, off the letter in its middle
        k = d.keys(refresh=True)
        im = d.png().convert("RGB")
        pitch = abs(k["h"][0] - k["g"][0])
        return {n: im.getpixel((int(k[n][0] - pitch * 0.3), int(k[n][1] + pitch * 0.25))) for n in ("f", "g", "h")}

    def red(p):
        return p[0] > 200 and p[1] < 60 and p[2] < 60

    pinyin = faces()
    check(not red(pinyin["g"]) and pinyin["g"] == pinyin["f"], f"拼音下 g {pinyin['g']}、f {pinyin['f']}")
    d.press("globe", after=1.0)
    check("英文" in d.im_label() or "English" in d.im_label(), f"点地球键后空格键上是「{d.im_label()}」")
    english = faces()
    check(red(english["g"]) and not red(english["f"]) and not red(english["h"]), f"英文下 g {english['g']}、f {english['f']}、h {english['h']}")
    d.shot("kb", "英文：只有 g 是红的")
    return f"拼音 g {pinyin['g']}，英文 g {english['g']}、f {english['f']}"


case("ST-265", needs="manual:uat/fixtures/theme-state-after 打包导入看确认框里的 min-app 提醒和符号面板的颜色，再在主题制作网页存一次；规则由 theme_min_app.rs 和 node --test 查")(lambda d: None)
case("ST-266", needs="manual:uat/fixtures/theme-three-stops 打包导入，截图看渐变的三个色标和导航栏颜色，和制作页预览比；画法由 WindowThemeTest、geometry_guards.rs 查")(lambda d: None)
case("ST-57", needs="manual:分屏下主题页预览和键盘同时要毛玻璃图")(lambda d: None)
case("ST-58", needs="manual:要一个平铺大圆角主题文件（从 from-app.theme 改出来，见用例），键角、边框、间距、候选栏要人眼看")(lambda d: None)


case("ST-68", needs="manual:要另做一个同名、换了字体和背景图的主题文件，看键盘的字体")(lambda d: None)

case("ST-75", needs="manual:要在制作页做同名的单版本和两版本主题包")(lambda d: None)

case("ST-77", needs="manual:要另做一个回车键自带图片、按下纯色的 3.0 主题文件，导入后按住看")(lambda d: None)
case("ST-78", needs="manual:要在 API 31+ 上换壁纸改系统取色，看键色")(lambda d: None)
case("ST-79", needs="manual:要另做一个只给九键回车键换图片的主题包")(lambda d: None)
case("ST-80", needs="manual:主题制作网页；在电脑浏览器上手工跑（看 SVG 图标的位置）")(lambda d: None)
case("ST-81", needs="manual:主题制作网页；在电脑浏览器上手工跑（关页重开、两个标签页的草稿）")(lambda d: None)
case("ST-390", needs="manual:主题制作网页；在电脑浏览器上手工跑（空格上显示什么）")(lambda d: None)
case("ST-69", needs="manual:要真麦克风说话，用过语音后再导入语音包")(lambda d: None)
case("ST-70", needs="manual:按键字符里选中一项左移、删除，看轮廓和删掉的是哪个")(lambda d: None)
case("ST-73", needs="manual:要从制作页导出动效示例主题「薄荷（动效）」，按键的缩放、下沉、渐隐要人眼看")(lambda d: None)
case("ST-74", needs="manual:要导入 0.6.0 的薄荷 17 键旧主题包（mint-k17 测试数据），按它的分组打拼音、看固定的词")(lambda d: None)


case("ST-63", needs="release:多选文字包、语音包和一个非包文件导入，读逐文件的结果框、看下载里的原文件还在；结果框出现时转屏只一个框，点确定后再转屏、切到别的应用再回来不再弹出（手工）；结果的说法在 JVM 上：PacksUatTest.eachFilesOutcomeIsToldAndTheUserMayDeleteTheirFiles")(lambda d: None)


case("ST-67", needs="release:覆盖安装 0.5.x→0.6.0 和恢复 0.5.x 的备份，发版时的升级检查里手工跑；JVM 见 ThemePrefsMigrationTest、ThemePrefsTest、KeyboardAreaTest")(lambda d: None)


case("ST-64", needs="release:要上一版（0.5.2）的包覆盖安装、它导出的备份带学过的词；方法见 dev/design/060-asset-packs.md 的实现记录")(lambda d: None)


case("ST-195", needs="release:发版时手工跑：装 0.6.0 正式版并导入它的文字包 v1、语音包 v2（dev/old-apks/v0.6.0），覆盖安装这一版的发布包，两个包都还在、语音照常")(lambda d: None)


case("ST-226", needs="release:发版时手工跑：0.6.2 正式版里主题 18 键给拼音、uat-qwerty 给英文选着，覆盖安装这一版，看各输入法的 ⋯ → 切键盘 和卡片的「用在：」；"
     "JVM 见 OfferedLayoutsTest.anUpgradeKeepsEachInputMethodsCurrentOneAlone、AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored")(lambda d: None)


case("ST-229", needs="release:发版时手工跑：恢复 0.6.2 做的备份和这一版做的备份，看各输入法的 ⋯ → 切键盘；"
     "JVM 见 AppPrefsTest.theLayoutsOfferedAreEachInputMethodsCurrentOneTillAnyIsStored、LayoutListFragmentTest.aFreshFileUnderAnIdLeftOnIsOnNowhere")(lambda d: None)


def key_gaps(d):
    """(up and down, across) dp between the full keyboard's key faces: w over s, q beside w, read off the
    screen's pixels (a face's colour against the keyboard's between them; a key's 1 dp shadow counts as
    the gap's, within the tolerance)"""
    k = d.keys(refresh=True)
    if not all(c in k for c in "qws"):
        raise Blocked(f"全键盘上找不到 q、w、s：{sorted(k)[:12]}")
    im = d.png()
    (qx, qy), (wx, wy), (sx, sy) = k["q"], k["w"], k["s"]

    def far(a, b):
        return sum(abs(x - y) for x, y in zip(a, b)) > 24

    def gap(points):
        # the longest unbroken run that is not the first face's colour (a stray mark is a run of its own)
        face = im.getpixel(points[0])
        best = run = 0
        for p in points:
            run = run + 1 if far(im.getpixel(p), face) else 0
            best = max(best, run)
        if not best:
            raise Blocked("键面之间读不出缝")
        return best / d.dpx()
    # down a column between w's and s's glyphs and corner marks, from below w's middle to above s's
    x = (wx + sx) // 2
    up_down = gap([(x, y) for y in range(wy + (sy - wy) // 4, sy - (sy - wy) // 4)])
    # across a row below the letters, from q's right part to w's left
    y = qy + (sy - qy) // 4
    across = gap([(x2, y) for x2 in range(qx + (wx - qx) // 4, wx - (wx - qx) // 4)])
    return round(up_down, 1), round(across, 1)


@case("ST-95", base="B0-设置", mutates=True, visual=True)
def st95(d):
    d.open_page("text")
    v0, h0 = key_gaps(d)
    d.shot("kb", "标准高度")
    appearance_tab(d, "大小与样式")
    texts = d.all_texts()
    check("横向间距" in texts and "纵向间距" in texts, "按键样式里没有横向间距、纵向间距")
    check("按键间距" not in texts, "还有一项「按键间距」")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    v1, h1 = key_gaps(d)
    d.shot("kb", "紧凑：全键盘")
    d.step("九键")
    pinyin_keyboard(d, "九键")
    d.open_page("text")
    d.shot("kb", "紧凑：九键")
    pinyin_keyboard(d, "全键盘")
    d.step("纵向间距宽松")
    appearance_tab(d, "大小与样式")
    choose(d, "纵向间距", "宽松")
    d.open_page("text")
    v2, h2 = key_gaps(d)
    d.shot("kb", "紧凑，纵向宽松")
    d.step("横向间距宽松")
    appearance_tab(d, "大小与样式")
    choose(d, "横向间距", "宽松")
    d.open_page("text")
    v3, h3 = key_gaps(d)
    d.shot("kb", "紧凑，纵向、横向都宽松")
    seen = f"上下/左右缝 dp：标准 {v0}/{h0}，紧凑 {v1}/{h1}，纵向宽松 {v2}/{h2}，横向也宽松 {v3}/{h3}"

    def near(got, want):
        return abs(got - want) <= 1.6
    check(near(v0, 14) and near(h0, 6), f"标准高度的缝不是约 14/6：{seen}")
    check(near(v1, 6) and near(h1, 6), f"紧凑时的缝不是约 6/6：{seen}")
    check(near(v2, 8) and near(h2, 6), f"纵向宽松后的缝不是约 8/6：{seen}")
    check(near(v3, 8) and near(h3, 10), f"横向也宽松后的缝不是约 8/10：{seen}")
    return seen


@case("ST-160", base="B0-设置", mutates=True, visual=True)
def st160(d):
    appearance_tab(d, "大小与样式")
    d.tap_text("纵向间距", after=0.2, owe=None)
    box = d.wait(lambda s: s.find(rid="select_dialog_listview"), 10, step=0.15)
    shown = [n.text for n in box.walk() if n.text]
    d.back()
    levels = ["跟随主题", "很紧凑", "紧凑", "标准", "宽松"]
    check(shown == levels, f"纵向间距的档不是{levels}：{shown}")
    choose(d, "纵向间距", "很紧凑")
    choose(d, "横向间距", "紧凑")
    d.open_page("text")
    v0, h0 = key_gaps(d)
    d.shot("kb", "纵向很紧凑、横向紧凑")
    appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    v1, h1 = key_gaps(d)
    d.shot("kb", "键盘高度紧凑")
    seen = f"上下/左右缝 dp：标准高度 {v0}/{h0}，紧凑高度 {v1}/{h1}"

    def near(got, want):
        return abs(got - want) <= 1.6
    check(near(v0, 4) and near(h0, 4), f"很紧凑的缝不是约 4/4：{seen}")
    check(near(v1, 2) and near(h1, 4), f"紧凑高度的缝不是约 2/4：{seen}")
    return seen + "（横屏手工看）"


@case("ST-66", base="B0-设置")
def st66(d):
    out = []
    for tab, last in (("大小与样式", "禁用动画"), ("主题", None)):
        appearance_tab(d, tab)
        for _ in range(12):
            if not d.scroll():
                break
        s = d.screen()
        # the navigation bar's window (its nodes are not in the dump): the accessibility service's list
        nav = re.search(r"title=(?:导航栏|Navigation bar)[^\n]*?bounds=Rect\(\d+, (\d+)", d.sh("dumpsys accessibility"))
        if not nav:
            raise Blocked("没有导航栏")
        top = int(nav.group(1))
        if last:
            r = d.row(last, s)
            check(r is not None, f"滚到底看不到「{last}」")
            bottom = r.b[3]
        else:   # the theme list: its lowest item
            bottom = max((n.b[3] for n in s.app() if n.clickable and n.pkg == PKG), default=None)
            if bottom is None:
                raise Blocked(f"{tab}：主题页上没有可点的项：{s.texts()[:6]}")
        check(bottom <= top + 2, f"{tab}：最后一行底 {bottom} 在导航栏顶 {top} 下面")
        out.append(f"{tab} 最后一行底 {bottom} ≤ 导航栏顶 {top}")
    return "；".join(out)


SCENE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "lib", "keyboard-scene", "src", "commonMain")


def push_layouts_pack(d):
    """uat-layouts.theme in 下载: Nord as a pack of its own with a 26 keys whose q types 你好, an 18 keys of
    another name, a nine keys without 0 and a k14 that does not read"""
    def read(*p):
        with open(os.path.join(SCENE, *p), encoding="utf-8") as f:
            return f.read()
    def edit(text, old, new):
        # a layout that changed under the script fails here, not as a wrong count in the dialog (q lost alt= once)
        assert old in text, f"the app's layout no longer has {old!r}"
        return text.replace(old, new, 1)
    qwerty = edit(edit(read("layouts", "qwerty.xml"), 'name="26 键"', 'name="主题 26 键"'),
                  'id="q" label="{case:q}" send="q"', 'id="q" label="{case:q}" send="commit:你好"')
    k18 = edit(read("layouts", "k18.xml"), 'name="18 键"', 'name="主题 18 键"')
    nine = edit(edit(read("layouts", "nine.xml"), 'name="九键"', 'name="主题九键"'),
                '<key id="0" kind="function" width="18" label="0" send="0" shortcut="zero"/>', '<gap width="18"/>')
    layouts = {"qwerty.xml": qwerty, "k18.xml": k18, "nine.xml": nine, "k14.xml": "<keyboard/>"}
    p = os.path.join(tempfile.gettempdir(), f"uat-layouts-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", edit(read("themes", "nord.xml"), 'name="nord"', 'name="uat-layouts"'))
        for n, t in layouts.items():
            z.writestr("layouts/" + n, t)
    push_download(d, p, "uat-layouts")


def answer_pack(d, with_layouts=True):
    """the open 导入主题 dialog answered 导入, its 一起导入 ticked or not"""
    try:   # the dialog reads the pack first (加载中)
        box = d.wait(lambda x: x.find(text="一起导入", where="all"), 15, what="确认框里的「一起导入」")
    except Blocked:
        box = None
    check(box, f"确认框里没有「一起导入」：{d.screen().texts('all')[:10]}")
    if not with_layouts:
        d.tap(box.c, 0.5)
    d.tap_text("导入", where="all", scroll=False, after=3.0)


def types_q(d):
    """the q key on the test page: what reaches the field"""
    d.open_page("text")
    d.tap(d.keys(refresh=True)["q"], 1.0)
    text = d.field_text() or ""
    d.clear()
    return text


def use_theme(d):
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)


@case("ST-72", base="B0-设置", mutates=True)
def st72(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    push_layouts_pack(d)
    d.step("导入")
    import_theme(d, "uat-layouts", confirm=False)
    # its 26, 18 and nine keys made layouts of the user's, the nine keys' lacking 0 told; k14 does not read; no keyboard stood for
    for told in ("这个主题带 3 个布局：uat-layouts · 主题 26 键、uat-layouts · 主题 18 键、uat-layouts · 主题九键，导入后在 外观 → 布局 里，要用时点它 → 用在…。",
                 "uat-layouts · 主题九键 缺键（在 外观 → 布局 里照样能用）：", "· 没有数字键 0",
                 "缺键盘必需的键，或不是已有的键盘）：k14"):
        check(d.wait_text(told, timeout=8, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:10]}")
    check(not d.screen().find(contains="此主题包含自定义布局", where="all"), "确认框仍说这个主题顶替键盘")
    answer_pack(d)
    use_theme(d)
    d.step("不再顶替")
    check("你好" not in types_q(d), "用这个主题时 q 仍打出主题 26 键的「你好」")
    d.step("没打开前不在键盘选项里")
    gear(d, "拼音")
    d.tap_text("键盘", after=1.0)
    d.wait_text("注音全键盘", timeout=10, where="all")
    before = d.screen().texts("all")
    d.back(after=0.5)
    check(not any("uat-layouts" in t for t in before), f"没用在… 打开，拼音的键盘选项里已有主题的布局：{before[:12]}")
    d.step("布局页")
    check(layout_card(d, "uat-layouts · 主题 18 键"), "布局页没有「uat-layouts · 主题 18 键」")
    check(layout_card(d, "uat-layouts · 主题九键"), "布局页没有缺 0 的「uat-layouts · 主题九键」")
    card = layout_card(d, "uat-layouts · 主题 26 键")
    check(card, "布局页没有「uat-layouts · 主题 26 键」")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    check(d.wait_text("「uat-layouts · 主题 26 键」用在", timeout=5, where="all"), f"没出「用在」勾选：{d.screen().texts('all')[:10]}")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    got = types_q(d)
    check("你好" in got, f"拼音用 uat-layouts · 主题 26 键 时 q 没打出「你好」：{got!r}")
    gear(d, "拼音")
    d.tap_text("键盘", after=1.0)
    d.wait_text("注音全键盘", timeout=10, where="all")
    opts = d.screen().texts("all")
    d.back(after=0.5)
    check(not any("（主题：" in t for t in opts), f"键盘选项里还有「（主题：…）」：{opts[:12]}")
    check("uat-layouts · 主题 26 键（自定义）" in opts, f"键盘选项里没有「uat-layouts · 主题 26 键（自定义）」：{opts[:12]}")
    return "确认框列出 3 个布局、九键缺 0 照样列并写出、k14 不用、勾着一起导入；主题不顶替；打开前不在键盘选项里；布局页三张卡片；用在拼音后 q 打出你好"

SOUNDS_ICONS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "theme-sounds-icons")


def push_icons_pack(d, sounds=False):
    """uat-sounds-icons.theme in 下载, made of uat/fixtures/theme-sounds-icons: Nord with its own backspace, enter,
    shift and a star on the space key ([sounds]: its five key sounds too; without, its <sounds> left out)"""
    with open(os.path.join(SOUNDS_ICONS, "theme.xml"), encoding="utf-8") as f:
        xml = f.read()
    names = [n for n in os.listdir(SOUNDS_ICONS) if n.endswith(".svg")]
    if sounds:
        names += [n for n in os.listdir(SOUNDS_ICONS) if n.rsplit(".", 1)[-1] in ("wav", "ogg", "mp3") and n != "short.mp3"]
    else:
        xml = re.sub(r"(?m)^[ \t]*<sounds>.*?</sounds>\n", "", xml, flags=re.S)   # the element, not the comment that names it
    p = os.path.join(tempfile.gettempdir(), f"uat-sounds-icons-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml)
        for n in names:
            z.write(os.path.join(SOUNDS_ICONS, n), n)
    push_download(d, p, "uat-sounds-icons")


def reds(d, c, r=60):
    """the star's half-see-through red circle: pixels within [r] of [c] far redder than they are green or blue"""
    im = d.png().crop((c[0] - r, c[1] - r // 2, c[0] + r, c[1] + r // 2)).convert("RGB")
    return sum(1 for R, G, B in im.getdata() if R > G + 50 and R > B + 50)


@case("ST-90", base="B0-设置", mutates=True, visual=True)
def st90(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    push_icons_pack(d)
    d.step("导入")
    import_theme(d, "uat-sounds-icons")
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.step("看键")
    d.open_page("text")   # no auto capitals: Shift unpressed
    space = d.keys(refresh=True).get("space")
    check(space, "键盘上找不到空格键（空格上画着星、没有字，靠 rid 或「空格」描述找）")
    n = reds(d, space)
    d.shot("full", "主题的退格、未按的 Shift，空格上的星")
    check(n > 30, f"空格键上没有星的红色圆（{n} 个红点）")
    d.open_page("long")   # a textarea: Return is 换行, the theme's enter
    d.shot("full", "多行框：回车是主题的宽箭头，等比缩小居中")
    d.open_page("text")
    k = d.keys(refresh=True)
    for name, note in (("bksp", "按住退格"), ("enter", "按住回车"), ("shift", "按住 Shift")):
        if name not in k:
            continue
        x, y = k[name]
        # the finger down while the screen is taken: a pressed key's look and its bubble, if the theme gives it one
        d.sh(f"input motionevent DOWN {x} {y}; sleep 0.15; screencap -p /sdcard/uat-p.png; input motionevent UP {x} {y}")
        d.shot("kb", note + "：按下的样子（有气泡时气泡上也是主题的图标）",
               png=d.adb("exec-out", "cat", "/sdcard/uat-p.png", binary=True))
        if name == "enter":
            # screencap outlasts the 300 ms long-press: Return's menu opened and the lift chose its 换行
            d.to_letters()
    if "shift" in k:
        x, y = k["shift"]
        # the release after a held Shift leaves it 单次, not 锁定; each tap waits out the double-tap window, else it locks
        d.shot("kb", "按住 Shift 松开后：单次，自带图标（主题没换 shift-once）")
        time.sleep(1.0)
        d.tap((x, y), 0.6)
        d.shot("kb", "再点一次：未按，主题的箭头")
        time.sleep(1.0)
        d.tap((x, y), 0.6)
        d.shot("kb", "再点一次：单次，自带图标")
        time.sleep(1.0)
        d.tap((x, y), 0.6)   # back to 未按 for what follows
    if "enter" in k:
        x, y = k["enter"]
        # Return's in-keyboard menu (Emoji and 换行): the theme replaces enter, not emoji
        d.touch(("down", x, y), ("sleep", 0.9))
        d.shot("full", "长按回车：键盘里画的菜单，Emoji 是自带图标（主题没换 emoji），换行是主题的宽箭头，菜单用主题的颜色")
        d.touch(("up", x, y))
        time.sleep(0.5)   # the menu left open: the next page's keyboard comes up afresh
    d.open_page("search")   # Return's action is search: the theme replaced enter only
    d.shot("full", "搜索框：回车是自带的搜索图标；工具栏是自带图标")
    d.step("深色")

    def face(want, note):
        # g's face off its letter; theme.xml's key colour in the version asked for
        k = d.keys(refresh=True)
        pitch = abs(k["h"][0] - k["g"][0])
        d.shot("full", note)
        got = d.png().convert("RGB").getpixel((int(k["g"][0] - pitch * 0.3), int(k["g"][1] + pitch * 0.25)))
        check(max(abs(a - b) for a, b in zip(got, want)) <= 8, f"{note}：键面是 {got}，不是主题的 {want}")
        return k

    # the theme stays in the version chosen while 跟随 is off (ST-83)
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", True)
    appearance_tab(d, "主题")
    d.tap(custom_item(d).c, 1.5)
    d.open_page("long")
    face((0xec, 0xef, 0xf4), "跟随开着、系统浅色：主题的浅色版")
    d.sh("cmd uimode night yes")
    try:
        time.sleep(1.5)
        d.open_page("long")
        k = face((0x4c, 0x56, 0x6a), "跟随开着、系统深色：主题的深色版，退格、回车、Shift、星仍是主题的")
        dark = reds(d, k["space"])
        check(dark > 30, f"深色版的空格上没有星的红色圆（{dark} 个红点）")
    finally:
        # back to light even when a step above fails: the next case expects it
        d.sh("cmd uimode night no")
    time.sleep(1.5)
    d.step("换回内置")
    delete_custom(d)
    d.open_page("text")
    space = d.keys(refresh=True).get("space")
    check(space, "换回内置主题后键盘上找不到空格键")
    m = reds(d, space)
    d.shot("full", "内置主题，自带图标")
    check(m < 5, f"删掉主题后空格键上还有红色（{m} 个红点）")
    return f"空格上星的红点 {n}，深色版 {dark}，换回内置后 {m}；系统浅色、深色时键面是主题那一版的颜色"


case("ST-82", needs="release:发版时手工跑：A、B 在 debug 包上（测试密钥签的语音包 v1，用不上，直接说；比手机上旧、用得上的文字包 v1，问框、保留、替换、转屏；只有 debug 包认测试密钥），C 在发布包上（装着 0.6.1 测试版语音包 v3 时导入 0.6.0 的语音包 v2，先问、替换）")(lambda d: None)
case("ST-83", needs="manual:要切系统深色模式并点主题卡；规则由 ThemePackListingTest 查，在模拟器或真机上手工跑")(lambda d: None)
case("ST-84", needs="manual:要从 from-app.theme 改出 monokai.theme；规则由 ThemePackImportTest 查，提示在设备上手工看")(lambda d: None)
case("ST-85", needs="release:要打 v0.6.0-beta1 标签构建的包；发测试版时跑，规则由 ThemePackMinAppTest 查")(lambda d: None)
case("ST-86", needs="manual:要听各类键的声音、看 logcat 的 theme sound；包用 push_icons_pack(d, sounds=True)")(lambda d: None)
case("ST-87", needs="manual:要听系统按键音和主题声音的区别；规则由 youmo-board 的 key_sound 测试查")(lambda d: None)
case("ST-88", needs="manual:要逐个打 bad/ 里坏声音的主题包导入；规则由 sound_file.rs 查")(lambda d: None)
case("ST-94", needs="manual:要自己打一个 height=\"15%\" 的主题包导入；规则由 keyboard-scene 的主题读取查")(lambda d: None)
case("ST-89", needs="manual:要在 youmo29（API 29）和 API 34+ 上各走一遍，看 logcat 的 theme sound … status=0、真机上听")(lambda d: None)
case("ST-91", needs="manual:要逐个打 bad/ 里坏文件的主题包导入；规则由 sound_file.rs、svg_subset.rs、ThemePackImportTest 查")(lambda d: None)
case("ST-92", needs="manual:主题制作网页；在电脑浏览器上手工跑（图标预览、按键音试听）")(lambda d: None)
case("ST-93", needs="manual:主题制作网页；在电脑浏览器上手工跑（选动画 WebP 做背景，导入 App 看）")(lambda d: None)


CORRECTIONS = {
    "错拼和按偏的键": "按在键的边上、靠着旁边哪个键，也按那个键读；全拼还认 gn 当成 ng 这类错拼",
    "连按了两下的键": "多出来的一下当没按：nnihao → 你好",
    "漏按的键": "少按了一个键也猜得出：zhogguo → 中国",
    "按反的键": "挨着的两个键按反了也读得出：zhidoa → 知道",
}


def corrections_dialog(d):
    """纠错's dialog, each name with what is under it"""
    d.goto("通用输入")
    d.tap_text("纠错")
    said = "\n".join(d.screen().texts())
    for name, note in CORRECTIONS.items():
        check(f"{name}\n{note}" in said, f"勾选框里没有「{name}」和它的说明：{said}")
    check("不适用" not in said, f"勾选框里写了不适用：{said}")
    return said


@case("ST-96", base="B0-设置", mutates=True)
def st96(d):
    corrections_dialog(d)
    d.shot("full", "纠错的四个开关")
    for name in ("漏按的键", "按反的键"):
        d.tap_text(name, scroll=False)
    d.tap_text("确定", scroll=False)
    d.shot("full", "纠错下面列出开着的")
    said = "\n".join(d.screen().texts())
    check("错拼和按偏的键  漏按的键  按反的键" in said, f"纠错下面写的不对：{said}")
    return "四个开关和说明对，没有不适用，纠错下面列出开着的三个"


@case("ST-599", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def st599(d):
    keys = [f"settings-engine/Fuzzy/{k}" for k in ("NG_GN", "KEY_TWICE", "KEY_MISSED", "KEYS_SWAPPED")]

    def ticked():
        return [(d._node(k) or {}).get("checked") for k in keys]

    def rows():
        return [[(d._node(k) or {}).get(a) for a in ("bounds", "accessibilityId")] for k in keys]
    d._back_home()
    d._open_settings("corrections")
    d._scroll_to("settings-corrections")
    d._tap_node("settings-corrections")
    d._scroll_to(keys[-1])
    time.sleep(0.8)
    check(ticked() == ["true", "false", "false", "false"], f"默认不对：{ticked()}")
    said = _layout_texts(d.hdc.layout())
    for name, note in CORRECTIONS.items():
        check(name in said and note in said, f"没有「{name}」和它的说明")
    before = rows()
    for k in keys[2:]:
        d._tap_node(k)
        time.sleep(0.8)
    d.shot("full", "纠错的四个开关")
    # a row built anew loses a screen reader's place
    check(rows() == before, f"开关一拨，那几行就换了：{before} → {rows()}")
    check(ticked() == ["true", "false", "true", "true"], f"勾上两个后不对：{ticked()}")
    check("错拼和按偏的键，漏按的键，按反的键" in _layout_texts(d.hdc.layout()), "纠错下面没列出开着的三个")
    for k in keys[2:]:
        d._tap_node(k)
        time.sleep(0.8)
    check(ticked() == ["true", "false", "false", "false"], f"取消勾选后不对：{ticked()}")
    d.back_to_field()
    return "四个开关各开各的，纠错下面列出开着的"



def slots_page(d):
    home(d, "按键", "按键字符和快捷键")
    d.wait(lambda s: s.find(text="翻转上下滑"), 10)


def page_key(d, label):
    """a key on the page by what a screen reader calls it first (its label)"""
    s = d.screen()
    n = next((n for n in s.app() if n.clickable and re.split("[,，]", n.desc)[0] == label), None)
    if not n:
        raise Blocked(f"页上没有 {label} 键：{s.texts()[:12]}")
    return n


def slots_tab(d, tab):
    """the 按键字符和快捷键 page on the keyboard [tab] (全键盘 … 功能键): its card tapped, all eight on the first screen"""
    slots_page(d)
    s = d.screen()
    n = next((n for n in s.app() if n.cls.endswith("RadioButton") and n.text == tab), None)
    if not n:
        raise Blocked(f"按键字符和快捷键页上没有「{tab}」卡片：{[n.text for n in s.app() if n.cls.endswith('RadioButton')]}")
    d.tap(n.c, 1.5)


def key_dialog(d, label):
    """a key of the page tapped (found by the first part of what a screen reader says of it): its dialog up"""
    s = d.screen()
    # by prefix, not page_key's split at commas: the comma key reads 「，键, .」
    n = next((n for n in s.app() if n.clickable and (n.desc == label or n.desc.startswith(label + ","))), None)
    if not n:
        raise Blocked(f"页上没有 {label} 键：{[n.desc for n in s.app() if n.clickable and n.desc][:12]}")
    d.tap(n.c, 0.5)
    # 下滑's title row: the last of every key dialog's cards, said 下滑（已关闭） where that way is off
    return d.wait(lambda s: next((h for h in dialog_heads(s) if head_name(h) == "下滑"), None), 5, what=f"{label} 的对话框")


CARDS = ("长按菜单", "上滑", "下滑")
# a slot's 显示为 fields, not the ones its characters are typed in
LABEL_RIDS = ("swipe_slot_label", "swipe_slot_text_label")


def head_name(n):
    """which of the key dialog's cards a title row is (its node says the title, then what is set)"""
    return next((c for c in CARDS if (n.desc or n.text).startswith(c)), None)


def dialog_heads(s):
    """the key dialog's cards' title rows on screen, top to bottom: the clickable rows said 长按菜单…, 上滑…, 下滑…"""
    return sorted((n for n in s.app() if n.clickable and head_name(n)), key=lambda n: n.b[1])


def dialog_card(d, title):
    """the key dialog's card [title] (长按菜单, 上滑, 下滑) open: one is where something to tap lies between its title
    row and the next one's (the last card's: 确定), only one open at a time"""
    def opened(s, head):
        heads = dialog_heads(s)
        nxt = next((h for h in heads if h.b[1] > head.b[1]), None)
        ok = s.find(text="确定")
        end = nxt.b[1] if nxt else (ok.b[1] if ok else 10 ** 6)
        return any(n.clickable and head.b[3] <= n.b[1] < end for n in s.app() if n is not head and not head_name(n))
    for _ in range(3):
        s = d.screen()
        head = next((h for h in dialog_heads(s) if head_name(h) == title), None)
        if not head:
            dialog_scroll(d)
            continue
        if opened(s, head):
            return
        d.tap(head.c, 0.8)
        s = d.screen()
        head = next((h for h in dialog_heads(s) if head_name(h) == title), None)
        if head and opened(s, head):
            return
    raise Blocked(f"对话框里打不开「{title}」：{[h.desc or h.text for h in dialog_heads(d.screen())]}")


def dialog_add_digits(d, text):
    """添加 [text] (digits, typed on the keyboard's 123 page: adb's input text is a hardware keyboard's keys,
    which turn the soft keyboard into its small 实体键盘 bar) to the open key dialog's list"""
    dialog_card(d, "长按菜单")
    s = d.screen()
    e = next((n for n in s.app() if n.cls.endswith("EditText") and n.rid not in LABEL_RIDS and n.text in ("", "添加字符，空格分隔")), None)
    if not e:
        raise Blocked("对话框里没有添加字符的框")
    d.tap(e.c, 0.8)
    k = d.keys(refresh=True)
    if "123" not in k:
        raise Blocked(f"键盘上没有 123：{sorted(k)[:20]}")
    d.tap(k["123"], 0.8)
    d.type(text)
    add = d.screen().find(text="添加")
    if not add:
        raise Blocked("对话框里没有「添加」")
    d.tap(add.c, 0.6)
    d.sh("input keyevent 4")   # the keyboard down: 确定 under it
    time.sleep(0.8)


def menu_items(s):
    """the open dialog's long press by character, its rows from the top: each is read with its row and place"""
    said = ((re.match(r"(.*?)(?:, [^,]+)?, 第 \d+ 行，左起第 \d+ 个", n.desc or ""), n) for n in s.app())
    return {m.group(1): n for m, n in said if m}


def dialog_pick(d, item):
    """an item of the open dialog's list selected (by what it reads out)"""
    dialog_card(d, "长按菜单")
    n = menu_items(d.screen()).get(item)
    if not n:
        raise Blocked(f"对话框的长按菜单里没有 {item}")
    # just added, it is selected already: a tap would let it go
    if not any(t.startswith("选中了「" + item[:6]) for t in d.screen().texts()):
        d.tap(n.c, 0.4)


def dialog_way(d, way, option):
    """上滑 or 下滑's [option] (长按首选, 命令, 空, 文字) in the open dialog: its card opened, the only one whose
    choices are on screen"""
    dialog_card(d, way)
    s = d.screen()
    opts = [n for n in s.app() if n.cls.endswith("RadioButton") and n.text.startswith(option)]
    if not opts:
        raise Blocked(f"对话框里找不到{way}的「{option}」：{[n.text for n in s.app() if n.cls.endswith('RadioButton')]}")
    d.tap(opts[0].c, 0.4)


def command_change(d, way):
    """the open card [way]'s 换 beside 命令 tapped (按键 has a 换 of its own): the commands' list, a dialog over the key's"""
    s = d.screen()
    row = next((n for n in s.app() if n.cls.endswith("RadioButton") and n.text.startswith("命令")), None)
    change = next((n for n in s.app() if n.text == "换" and row and row.b[1] <= n.c[1] <= row.b[3]), None)
    if not change:
        raise Blocked(f"{way}卡片里命令那一行没有「换」：{s.texts()[-16:]}")
    d.tap(change.c, 0.8)


def dialog_text(d, way, pinyin, word):
    """上滑 or 下滑 set to the text [word], typed as [pinyin] and picked from the candidates"""
    ed = dialog_text_field(d, way)
    # at its right end and backspaced first: the box opens with the text stored
    d.tap((ed.b[2] - 12, ed.c[1]), 0.8)
    if ed.text:
        bksp = d.keys(refresh=True).get("bksp")
        if not bksp:
            raise Blocked("键盘上没有退格")
        for _ in range(len(ed.text) + 2):
            d.tap(bksp, 0.15)
    # a letter was once lost here: each touch sent to the keyboard's window logged, for Device.evidence
    d.sh("setprop log.tag.InputTransportPublisher DEBUG")
    d.type(pinyin)
    c = d.cands(want=word)
    d.sh("setprop log.tag.InputTransportPublisher ''")
    if word not in c:
        raise Blocked(f"打 {pinyin} 候选里没有 {word}：{c[:5]}")
    d.pick(word)
    d.sh("input keyevent 4")
    time.sleep(0.8)


def dialog_text_field(d, way):
    """上滑 or 下滑 set to 文字: its field, the one on screen (the other cards folded)"""
    dialog_way(d, way, "文字")
    # the dialog centres itself again a moment after a card opens: a field read before that would be tapped wrong
    eds, last = [], None
    for _ in range(10):
        eds = [n for n in d.screen().app() if n.cls.endswith("EditText") and n.rid not in LABEL_RIDS]
        at = [n.b for n in eds]
        if at == last:
            break
        last = at
        time.sleep(0.3)
    if len(eds) != 1:
        raise Blocked(f"{way}的文字框不是屏上唯一的输入框：{[n.text for n in eds]}")
    return eds[0]


def dialog_note(d, way, test):
    """the texts of [way]'s card that pass [test] (its notes are at its end): the card opened, scrolled where none shows"""
    dialog_card(d, way)
    for _ in range(3):
        got = [t for t in d.screen().texts("all") if test(t)]
        if got:
            return got
        dialog_scroll(d)
    return []


def dialog_scroll(d):
    """the open dialog's content moved up a third of the screen (its buttons stay)"""
    s = d.screen()
    ok = s.find(text="确定")
    x = (ok.c[0] if ok else 540) - 300
    y = (ok.b[1] if ok else 1900) - 200
    d.swipe((x, y), (x, y - 600), 400, after=0.8)


def dialog_ok(d):
    d.tap(d.wait(lambda s: s.find(text="确定"), 5, what="确定").c, 1.5)


def as_text_box(d, key):
    """[key]'s dialog opened on its 下滑 card, scrolled to its 显示成文字 box if need be: (the screen, the box);
    KB-119, KB-141 (02-keyboard.py) and ST-243 find it so"""
    key_dialog(d, key)
    dialog_card(d, "下滑")
    s = d.screen()
    box = s.find(text="显示成文字")
    if not box:
        dialog_scroll(d)
        s = d.screen()
        box = s.find(text="显示成文字")
    if not box:
        raise Blocked(f"{key} 的下滑卡片里没有「显示成文字」")
    return s, box


@case("ST-243", base="B0-设置", mutates=True, visual=True)
def st243(d):
    slots_page(d)
    s, box = as_text_box(d, "c")
    field = s.find(rid="swipe_slot_label")
    check(field is not None, "显示成文字下面没有显示为")
    check(not field.enabled, "没勾显示成文字，显示为却能写")
    empty = s.find(text="空")
    d.shot("app", "下滑卡片：显示成文字下面一行「显示为」，灰的，提示「复制」")
    d.tap(box.c, 0.6)
    s = d.screen()
    field = s.find(rid="swipe_slot_label")
    check(field.enabled, "勾上显示成文字后显示为还是灰的")
    moved = s.find(text="空")
    check(empty is not None and moved is not None and moved.b == empty.b, "勾上后「空」挪了位置")
    d.tap(field.c, 0.8)
    d.type("kao")
    d.cands(want="拷")
    d.pick("拷")
    d.hide_keyboard()
    d.shot("app", "勾上、写了「拷」：这一行亮了，「空」「文字」没挪")
    dialog_ok(d)
    d.shot("app", "页面上 c 的下滑画「拷」")
    s, box = as_text_box(d, "c")
    check(box.checked and s.find(rid="swipe_slot_label").text == "拷", "再打开时没勾着或字不是「拷」")
    d.tap(box.c, 0.6)
    dialog_ok(d)
    d.shot("app", "去勾确定后：页面上 c 的下滑回到复制的图标，c 没有框（不算改过）")
    s, box = as_text_box(d, "c")
    check(not box.checked, "去勾确定后再打开还勾着")
    d.tap(box.c, 0.6)
    field = d.screen().find(rid="swipe_slot_label")
    check(field.enabled and field.text == "", f"再勾上时显示为不是空的：「{field.text}」")
    d.tap(d.screen().find(text="取消").c, 1)
    return "卡片两张、页面两张，看图；英文界面那半只在 JVM 上"


@case("ST-245", base="B0-设置", mutates=True, visual=True)
def st245(d):
    kb = script("02-keyboard")
    slots_page(d)
    key_dialog(d, "m")
    ed = dialog_text_field(d, "下滑")
    s = d.screen()
    # apart, not each where it is: the dialog itself moves as the keyboard comes and goes
    gap = s.find(text="文字").b[1] - s.find(text="空").b[1]
    d.tap((ed.b[2] - 12, ed.c[1]), 0.8)
    d.type("dianziyoujian")
    d.cands(want="电子邮件")
    d.pick("电子邮件")
    d.hide_keyboard()
    s = d.screen()
    field = s.find(rid="swipe_slot_text_label")
    check(field is not None and field.text == "", "文字框下面没有空的显示为")
    check(s.find(text="文字").b[1] - s.find(text="空").b[1] == gap, "写字后「空」「文字」挪了位置")
    d.shot("app", "文字框下面一行「显示为」，提示「电子…」")
    kb.alias(d, field, [("youxiang", "邮箱")])
    d.shot("app", "写了「邮箱」：卡片标题写「文字：电子邮件（显示为「邮箱」）」")
    dialog_ok(d)
    d.shot("app", "页面上 m 的下滑画「邮箱」")
    key_dialog(d, "m")
    dialog_way(d, "下滑", "命令")
    # the dialog centres itself again as the text's rows fold away: the box read after that
    time.sleep(0.8)
    box = d.wait(lambda s: next((n for n in [s.find(text="显示成文字")] if n and n.enabled), None), 5, what="显示成文字")
    d.tap(box.c, 0.6)
    s = d.screen()
    check(s.find(rid="swipe_slot_text_label") is None, "改选命令后文字的显示为还在")
    field = s.find(rid="swipe_slot_label")
    check(field is not None and field.enabled and field.text == "", f"命令的显示为不是空的：「{field.text if field else None}」")
    dialog_ok(d)
    d.shot("app", "改成命令后：m 的下滑画命令的短名，不是「邮箱」")
    return "卡片两张、页面两张，看图"


@case("ST-97", base="B0-设置", mutates=True, visual=True)
def st97(d):
    slots_page(d)
    key_dialog(d, "q")
    dialog_way(d, "上滑", "空")
    ed = dialog_text_field(d, "下滑")
    d.tap(ed.c, 0.8)
    d.type("okay")
    d.enter()
    d.hide_keyboard()
    d.tap_text("确定", scroll=False, after=1.0)
    d.open_page("text")
    d.clear()
    q = d.keys(refresh=True)["q"]
    d.shot("kb", "q 左上画 okay（放得下整段画出），没有右上的 1")
    d.swipe(q, (q[0], q[1] + 130), 150, after=0.8)
    down = d.field_text()
    check(down == "okay", f"q 下滑打出的不是 okay：「{down}」")
    d.clear()
    d.swipe(q, (q[0], q[1] - 130), 150, after=0.8)
    up = d.field_text()
    check("1" not in up, f"q 上滑是空槽，却打出了「{up}」")
    d.clear()
    slots_page(d)
    # the title bar's ↶: no text, said 撤销
    d.tap(d.wait(lambda s: next((n for n in s.app() if n.desc == "撤销" and n.clickable), None), 5, what="标题栏的 ↶").c, 1.0)
    d.open_page("text")
    d.clear()
    q = d.keys(refresh=True)["q"]
    d.swipe(q, (q[0], q[1] - 130), 150, after=0.8)
    back = d.field_text()
    check(back == "1", f"撤销后 q 上滑不是 1：「{back}」")
    return f"q 下滑「{down}」，上滑空槽「{up}」，撤销后上滑「{back}」"


@case("ST-98", base="B0-设置", mutates=True, visual=True)
def st98(d):
    slots_page(d)
    d.tap_text("翻转上下滑", scroll=False, after=1.0)
    d.open_page("text")
    d.clear()
    a = d.keys(refresh=True)["a"]
    d.shot("kb", "翻转后 a：全选仍在左上，@ 仍在右上（位置跟着换了）")
    d.swipe(a, (a[0], a[1] + 130), 150, after=0.8)
    flipped = d.field_text()
    check(flipped == "@", f"翻转后 a 下滑不是 @：「{flipped}」")
    d.clear()
    slots_page(d)
    d.tap_text("预设", scroll=False, after=1.0)
    d.tap_text("上滑长按首选，下滑快捷键", scroll=False, after=1.0)
    # asked first: every key on every keyboard goes back
    d.tap_text("确定", where="all", scroll=False, after=1.0)
    d.open_page("text")
    d.clear()
    a = d.keys(refresh=True)["a"]
    d.shot("kb", "预设后 a：@ 在右上，全选在左上")
    d.swipe(a, (a[0], a[1] - 130), 150, after=0.8)
    preset = d.field_text()
    check(preset == "@", f"预设后 a 上滑不是 @：「{preset}」")
    d.clear()
    d.step("离开页面后撤销")
    slots_page(d)
    d.tap_text("翻转上下滑", scroll=False, after=0.3)
    # left while the snackbar shows: its 撤销 still puts the step back, no crash
    d.back(after=0.5)
    check(d.wait_text("撤销", timeout=3, where="all"), "离开页面后底部提示不见了，没有撤销可点")
    d.tap_text("撤销", where="all", scroll=False, after=1.0)
    d.open_page("text")
    d.clear()
    a = d.keys(refresh=True)["a"]
    d.swipe(a, (a[0], a[1] - 130), 150, after=0.8)
    undone = d.field_text()
    check(undone == "@", f"离开页面后撤销，a 上滑不是 @：「{undone}」")
    d.clear()
    slots_page(d)
    d.shot("full", "撤销后再打开：预设（@ 在右上）")
    return f"翻转后 a 下滑「{flipped}」，预设后上滑「{preset}」，离开页面后撤销上滑「{undone}」"


case("ST-103", needs="manual:逐个点新内置主题看键盘、动态背景、按键音，重启后解锁前看简蓝；列表与不能删由 BuiltinPacksTest 查")(lambda d: None)
case("ST-102", needs="manual:要先装 0.6.0 测试版选 Nord/Deep Blue/Monokai 再覆盖安装；迁移由 ThemePrefsMigrationTest 查")(lambda d: None)




case("ST-111", needs="manual:松手的按键音和音量差要耳朵听；滑块、摘要和旧档位由 AppPrefsTest.theKeySoundVolumeIsASliderThatKeepsAnOlderLevel 查")(lambda d: None)


@case("ST-107", base="B0-设置", mutates=True)
def st107(d):
    pinyin_keyboard(d, "九键")
    rows = d.pref_rows()
    titles = [t for t, _, _ in rows]
    d.shot("full", "拼音的设置页：九键一栏只有连按选字母、按键字母")
    check("连按选字母" in titles, f"拼音页没有连按选字母：{titles}")
    held = [t for t, sm, _ in rows if "长按" in (t or "")]
    check(not held, f"拼音页有改长按的入口：{held}")
    slots_tab(d, "九键")
    key_dialog(d, "5")
    s = d.screen()
    d.shot("full", "按键字符和快捷键的九键页：5 的对话框")
    items = list(menu_items(s))
    check("#" in items, f"九键 5 的对话框里没有 #：{items}")
    return f"拼音页 {len(titles)} 行无长按入口；九键页 5：{items[:10]}"


THEME_NAMES = ("动态取色", "Material", "Pixel", "AMOLED 黑", "简蓝", "橙风", "素雅", "清心", "墨灰", "液态玻璃",
               "霓虹赛博", "国风·天青", "机械键帽", "奶油", "护眼·纸色", "多巴胺")


def theme_names(d, shots=None):
    """the theme list's names top to bottom (the page scrolled through); a shot a screen with [shots]"""
    seen = []
    for i in range(14):
        s = d.screen()
        seen += [n.text for n in s.app() if n.text in THEME_NAMES + ("新增主题",) and n.text not in seen]
        if shots:
            d.shot("full", f"{shots} {i + 1}")
        if not d.scroll(s):
            break
    return seen


@case("ST-105", base="B0-设置", visual=True)
def st105(d):
    appearance_tab(d, "主题")
    names = theme_names(d, "主题列表（竖屏）")
    missing = [n for n in THEME_NAMES if n not in names]
    check(not missing, f"列表里没有 {missing}：{names}")
    d.rotate(1)
    try:
        appearance_tab(d, "主题")
        land = theme_names(d, "主题列表（横屏）")
    finally:
        d.rotate(0)
    check(not [n for n in THEME_NAMES if n not in land], f"横屏列表里少了：{[n for n in THEME_NAMES if n not in land]}")
    return f"{len(names)} 个名字；横屏 {len(land)} 个；未跑（手工）：长名字导入、增删后的编号、TalkBack、最大字号"


def pick_theme(d, name):
    appearance_tab(d, "主题")
    for _ in range(14):
        s = d.screen()
        n = s.find(text=name)
        if n:
            d.tap((n.c[0], n.b[1] - 120), 1.5)   # the card above its name
            return
        if not d.scroll(s):
            break
    raise Blocked(f"主题列表里没有 {name}")


def key_style(d, title, option):
    appearance_tab(d, "大小与样式")
    choose(d, title, option)


@case("ST-104", base="B0-设置", mutates=True, visual=True)
def st104(d):
    def gaps(note):
        d.open_page("text")
        v, h = key_gaps(d)
        d.shot("kb", f"{note}：上下 {v:.0f} dp、左右 {h:.0f} dp")
        return round(v), round(h)
    pick_theme(d, "国风·天青")
    own = gaps("天青，跟随主题")
    key_style(d, "横向间距", "宽松")
    key_style(d, "纵向间距", "紧凑")
    set_ = gaps("天青，横向宽松、纵向紧凑")
    key_style(d, "按键圆角", "直角")
    d.open_page("text")
    d.shot("kb", "天青，直角：所有键都是直角")
    key_style(d, "按键圆角", "跟随主题")
    key_style(d, "按键边框", "无边框")
    d.open_page("text")
    d.shot("kb", "天青，无边框：所有键（空格、回车在内）没有键面、描边、阴影")
    key_style(d, "按键边框", "跟随主题")
    pick_theme(d, "Material")
    material = gaps("Material，横向宽松、纵向紧凑")
    key_style(d, "横向间距", "跟随主题")
    key_style(d, "纵向间距", "跟随主题")
    pick_theme(d, "国风·天青")
    back = gaps("天青，改回跟随主题")
    pick_theme(d, "多巴胺")
    key_style(d, "按键边框", "无边框")
    d.open_page("text")
    d.shot("kb", "多巴胺，无边框：上了色的那排字母键也没有键面")
    # no machine check: 天青's pale keys over a picture mislead key_gaps; compared by eye
    return (f"读到的键缝（上下, 左右 dp；天青背景是图，只作参考）：天青跟随 {own}，选档 {set_}，Material 同档 {material}，改回 {back}；"
            "未跑（手工）：横屏、紧凑、霓虹赛博、机械键帽、导入的 .theme 包")


@case("ST-106", base="B0-设置", mutates=True, visual=True)
def st106(d):
    d.sh("wm density 480")
    time.sleep(1.5)
    home(d, "按键")
    mark_place(d, "下滑", "底部")
    appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    tb = script("05-toolbar")
    tb.status_panel(d)
    tb.ime(d, text="单手", contains=True, after=1.2)
    slots_tab(d, "全键盘")
    key_dialog(d, "j")
    dialog_text(d, "下滑", "xianzaizenmeyangle", "现在怎么样了")
    time.sleep(1.5)
    note = dialog_note(d, "下滑", lambda t: ("画不下" in t or "显示为" in t) and t != "显示为")
    d.shot("full", "j 的对话框：下滑段下说键上画成什么")
    dialog_ok(d)
    s = d.screen()
    page = [t for t in s.texts("all") if t.startswith("j 下滑")]
    d.shot("full", "页面键下面：j 下滑：……")
    d.open_page("text")
    d.shot("kb", "测试页 j 键上画的和说的一样")
    d.rotate(1)
    try:
        d.open_page("text")
        d.shot("kb", "横屏 j 键")
    finally:
        d.rotate(0)
    slots_tab(d, "全键盘")
    key_dialog(d, "j")
    dialog_text(d, "下滑", "hao", "好")
    time.sleep(1.5)
    gone = dialog_note(d, "下滑", lambda t: ("画不下" in t or "显示为" in t) and t != "显示为")
    dialog_ok(d)
    check(note, "下滑段下没有说键上画成什么")
    check(page and page[0].split("：", 1)[-1] == note[0], f"页面键下面的说明 {page} 和对话框的 {note} 不同")
    check(not gone, f"改成「好」后仍说 {gone}")
    return f"对话框「{note[0]}」；页面「{page[0] if page else ''}」；改成好后不说"


@case("ST-112", base="B0-设置", mutates=True)
def st112(d):
    slots_tab(d, "全键盘")
    key_dialog(d, "q")
    s = d.screen()
    e = next((n for n in s.app() if n.cls.endswith("EditText") and n.rid not in LABEL_RIDS and n.text in ("", "添加字符，空格分隔")), None)
    if not e:
        raise Blocked("对话框里没有添加字符的框")
    d.tap(e.c, 0.8)
    kb = d.need_keyboard()
    s = d.screen()
    ok = s.find(text="确定")
    cancel = s.find(text="取消")
    d.shot("full", "键盘弹出时对话框在键盘上面，确定、取消看得到")
    check(ok and cancel, f"键盘弹出时对话框里找不到确定、取消：{s.texts()[-12:]}")
    check(ok.b[3] <= kb.b[1] and cancel.b[3] <= kb.b[1], f"确定 {ok.b}、取消 {cancel.b} 被键盘（顶 {kb.b[1]}）挡住")
    k = d.keys(refresh=True)
    if "123" not in k:
        raise Blocked(f"键盘上没有 123：{sorted(k)[:20]}")
    d.tap(k["123"], 0.8)
    d.type("7")
    d.press("enter", after=1.0)
    s = d.screen()
    field = next((n for n in s.app() if n.cls.endswith("EditText") and n.rid not in LABEL_RIDS and n.text in ("", "添加字符，空格分隔")), None)
    check(s.find(rid="keyboard_view", where="ime") is None, "点完成后键盘没收起")
    check(any(head_name(h) == "下滑" for h in dialog_heads(s)), "点完成后对话框关了")
    check("7" in menu_items(s), "点完成后列表里没有 7")
    check(field is not None, f"点完成后添加框没清空：{[n.text for n in s.app() if n.cls.endswith('EditText')]}")
    dialog_ok(d)
    d.open_page("text")
    d.clear()
    shown = d.held(d.face("q", "Q"))
    d.clear()
    check("7" in shown, f"长按 q 弹出 {shown}，没有 7")
    return f"确定在键盘上面；完成添加了 7 并收起键盘；长按 q 弹出 {shown[:12]}"


@case("ST-114", base="B0-设置", mutates=True)
def st114(d):
    from uat import grouped_keys
    pinyin_keyboard(d, "14 键")
    slots_tab(d, "14 键")
    key_dialog(d, "QW")
    for item in ("Q", "W", "1", "q", "w"):
        dialog_pick(d, item)
        # a delete leaves the next item selected: tapping it then unselects it, 删除 greyed
        if not any(n.text == "删除" and n.enabled for n in d.screen().app()):
            dialog_pick(d, item)
        d.tap_text("删除", scroll=False, after=0.4)
    d.shot("app", "QW 只剩符号")
    dialog_ok(d)
    d.open_page("text")
    d.clear()
    qw = d.keys(refresh=True)["qw"]
    kb = d.need_keyboard()
    on_keys = {t for n in kb.walk() if n.clickable for t in n.texts()}
    d.touch(("down", *qw), ("sleep", 0.9))
    shown = [n.text for n in d.screen().nodes if n.text and not n.clickable and n.text not in on_keys]
    d.shot("full", "长按 QW 只弹符号，没有手指下那一行")
    d.touch(("up", *qw))
    time.sleep(0.5)
    d.clear()
    check(shown and not {"Q", "W", "1", "q", "w"} & set(shown), f"长按 QW 弹出 {shown}")
    grouped_keys(d, "qw op")
    c = d.cands()
    check("我" in c[:5], f"打 wo 的候选 {c[:8]}，没有「我」")
    return f"长按 QW 弹出 {shown[:10]}；wo 候选 {c[:5]}"


case("ST-115", needs="jvm:PackLayoutRefusedTest.aLayoutTheEngineRefusesDrawsTheAppsOwnOfItsId、"
     "PackLayoutRefusedTest.theAppsOwnLayoutDrawnInsteadIsTypedAsTheBuiltInGroups、"
     "PackLayoutRefusedTest.aLayoutRefusedIsNotMadeAgainAsWhatTheKeysShowChanges、"
     "PackLayoutRefusedTest.aRefusalInUseIsKeptThroughManyOthersAndLoggedOnce、"
     "PackLayoutRefusedTest.aLayoutRefusedInOneStateIsDrawnInAnotherAtTheSameSize、"
     "PackLayoutRefusedTest.theKeysTypedOnBeforeTheLayoutDrawnChangedSendTheDrawnLayoutsCodes、"
     "PackLayoutRefusedTest.aZhuyinKeyWhoseFaceChangedSendsTheSymbolItShows")(lambda d: None)
case("ST-116", needs="manual:主题制作网页；在电脑浏览器上手工跑（只有深色版的主题从背景图取色、勾「这个主题有浅色版」）")(lambda d: None)


def command_tab(d, command):
    """the commands' picker turned to the tab [command] is on, scrolled to it: opened on the chosen one's, else the first"""
    for tab in (None, "编辑", "光标", "面板", "键盘", "开关", "笔画声调"):
        if tab and not d.screen().find(text=tab, where="all"):
            continue
        if tab:
            d.tap_text(tab, where="all", scroll=False, after=0.6)
        for scrolls in range(3):
            if scrolls:
                dialog_scroll(d)
            if d.screen().find(text=command, where="all"):
                return
    raise Blocked(f"命令的标签页里没有「{command}」")


@case("ST-120", base="B0-设置", mutates=True, visual=True)
def st120(d):
    pinyin_keyboard(d, "九键")
    slots_tab(d, "九键")
    key_dialog(d, "3")
    dialog_way(d, "上滑", "命令")
    command_change(d, "上滑")
    command_tab(d, "笔画：折")
    s = d.wait(lambda s: s if any(n.text == "笔画：折" for n in s.app()) else None, 5, what="命令列表里的笔画")
    strokes = [t for t in ("笔画：横", "笔画：竖", "笔画：撇", "笔画：点", "笔画：折") if any(n.text == t for n in s.app())]
    d.shot("app", "命令列表：五种笔画")
    check(len(strokes) == 5, f"命令列表里的笔画只有 {strokes}")
    d.tap_text("笔画：撇", scroll=False, after=0.6)
    dialog_ok(d)
    d.open_page("text")
    d.clear()
    d.shot("kb", "九键 3 键角上画着撇")
    k = d.keys(refresh=True)
    three = k["3"]
    d.taps([k[c] for c in "9264"], gap=0.35, after=0.6)
    before = d.preedit()
    d.swipe(three, (three[0], three[1] - 130), 150, after=0.8)
    typed = d.preedit()
    d.shot("kb", "打着 wang 上滑 3：编码行多一个丿")
    check("丿" in typed and "丿" not in before, f"打着拼音上滑 3，编码行由「{before}」变成「{typed}」，没多一个丿")
    check("d" not in typed.replace(before, ""), f"上滑 3 打了 DEF：「{typed}」")
    d.clear()
    d.swipe(three, (three[0], three[1] - 130), 150, after=0.8)
    empty = d.preedit() + d.field_text()
    check(empty == "", f"什么都没打时上滑 3，打出了「{empty}」")
    d.step("在键上划选笔画筛选")
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    d.open_page("text")
    d.clear()
    three = d.keys(refresh=True)["3"]
    d.swipe(three, (three[0], three[1] - 130), 150, after=0.8)
    filtered = d.preedit() + d.field_text()
    check(filtered == "", f"笔画筛选、什么都没打时上滑 3，打出了「{filtered}」")
    # the key's own up wins over the stroke drawn (KB-144)
    k = d.keys(refresh=True)
    d.taps([k[c] for c in "9264"], gap=0.35, after=0.6)
    drawn_before = d.preedit()
    d.swipe(k["3"], (k["3"][0], k["3"][1] - 130), 150, after=0.8)
    drawn = d.preedit()
    d.shot("kb", "笔画筛选、打着 wang 上滑 3：编码行照样多一个丿")
    check("丿" in drawn and "丿" not in drawn_before, f"笔画筛选、打着拼音上滑 3，编码行由「{drawn_before}」变成「{drawn}」，没多一个丿")
    d.clear()
    d.step("笔画筛选时 3 的对话框")
    slots_tab(d, "九键")
    key_dialog(d, "3")
    dialog_card(d, "上滑")
    note = [t for t in d.screen().texts() if "笔画/声调筛选" in t]
    d.back(0.8)
    check(not note, f"笔画筛选时 3 的对话框里还写着笔画筛选：{note}")
    return f"命令里有 {len(strokes)} 种笔画；wang 上滑 3：「{before}」→「{typed}」；没打字上滑：「{empty}」；笔画筛选没打字上滑：「{filtered}」；笔画筛选 wang 上滑 3：「{drawn_before}」→「{drawn}」"


case("ST-126", needs="manual:导出备份、恢复，覆盖装 0.6.0 再装回；JVM 见 DowngradeTo060Test")(lambda d: None)


case("ST-130", needs="jvm:BarIconsThemeTest.menuIconsNoneDrawnTurnTheAppsAsEver、BarIconsThemeTest.aThemeOfOneMenuStateDrawsThatOneTheOtherTheAppsTurnedNeitherTurned、"
               "BarIconsThemeTest.hideKeyboardsImagesAreEachPlacesOwnTillAThemeWritesIt")(lambda d: None)

case("ST-131", needs="manual:主题制作网页；在电脑浏览器上手工看候选栏预览（分组由 panels-smoke.mjs 查）")(lambda d: None)

case("ST-132", needs="jvm:BarIconsThemeTest.theStatusPanelsCellsAndGearAreTheThemes、BarIconsThemeTest.thePanelsButtonsDoingACommandsJobAreTheThemes、"
               "BarIconsThemeTest.theButtonsBesideTheKeysAreTheThemes、BarIconsThemeTest.theFloatingCandidateWindowsKeyboardButtonIsTheThemes")(lambda d: None)

case("ST-121", needs="jvm:SettingsUatTest.keyDrawingIsOneListOfItsChoices、InputMethodSettingsScreenTest.keyDrawingIsOneChoiceSummarizedByItself、"
               "InputMethodSettingsScreenTest.thePauseOnTheSharedPageIsTheAppsPreference、HandwritingUatTest.aShortAndALongPause")(lambda d: None)


def push_zhuyin_held_pack(d):
    """uat-zhuyin-held.theme in 下载: Nord as a pack of its own with the app's 注音全键盘, its ㄅ (zyfull/1) writing a
    corner ! and a swipe up typing ㄅㄅ of its own, as a 0.6.0 pack could"""
    def read(*p):
        with open(os.path.join(SCENE, *p), encoding="utf-8") as f:
            return f.read()
    zhuyin = read("layouts", "zhuyin.xml")
    assert 'shortcut="zyfull/1"' in zhuyin, "the app's 注音 no longer names ㄅ zyfull/1"
    zhuyin = zhuyin.replace('shortcut="zyfull/1"', 'shortcut="zyfull/1" alt="!" swipe-up="commit:ㄅㄅ"', 1)
    p = os.path.join(tempfile.gettempdir(), f"uat-zhuyin-held-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", read("themes", "nord.xml").replace('name="nord"', 'name="uat-zhuyin-held"', 1))
        z.writestr("layouts/zhuyin.xml", zhuyin)
    push_download(d, p, "uat-zhuyin-held")


@case("ST-133", base="B0-注音全键盘", mutates=True, visual=True)
def st133(d):
    def bo():
        d.open_page("text")
        d.clear()
        b = d.face("ㄅ")
        corner = b.desc
        d.swipe(b.c, (b.c[0], b.c[1] - 130), 150, after=0.8)
        up = d.field_text()
        d.clear()
        return corner, up
    before = bo()
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    push_zhuyin_held_pack(d)
    d.step("导入")
    import_theme(d, "uat-zhuyin-held", confirm=False)
    for told in ("此主题包含自定义布局：zhuyin", "主题自带的布局里有 2 处长按、角标、滑动的写法不起作用"):
        check(d.wait_text(told, timeout=8, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:10]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.step("看 ㄅ")
    after = bo()
    d.open_page("text")
    d.face("ㄅ")
    d.shot("kb", "主题自带注音全键盘：ㄅ 的键角是内置的，不是 !")
    check(after[0] == before[0] and "!" not in after[0], f"ㄅ 的键角读作「{after[0]}」，内置的是「{before[0]}」")
    check(after[1] == before[1] and "ㄅㄅ" not in after[1], f"ㄅ 上滑打出「{after[1]}」，内置的是「{before[1]}」")
    return f"确认框提示 2 处不起作用；ㄅ 键角「{after[0]}」、上滑「{after[1]}」，和内置的一样"




SHIFT060 = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "theme-shift060")


def push_shift060_pack(d, name):
    """<name>.theme in 下载: Nord as a pack of its own with 0.6.0's 26 keys (uat/fixtures/theme-shift060), its Shift
    `when="!table"` and no 分词"""
    with open(os.path.join(SCENE, "themes", "nord.xml"), encoding="utf-8") as f:
        xml = f.read()
    assert 'name="nord"' in xml
    p = os.path.join(tempfile.gettempdir(), f"{name}-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml.replace('name="nord"', f'name="{name}"', 1))
        z.write(os.path.join(SHIFT060, "qwerty.xml"), "layouts/qwerty.xml")
    push_download(d, p, name)


def typing_xi(d):
    """the keys' ids while xi is typed on the full keyboard, the field cleared after"""
    d.open_page("text")
    d.type("xi")
    ids = set(d.keys(refresh=True))
    d.clear()
    return ids


@case("ST-143", base="B0-设置", mutates=True)
def st143(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    push_shift060_pack(d, "uat-shift060")
    d.step("导入旧包")
    import_theme(d, "uat-shift060", confirm=False)
    answer_pack(d, with_layouts=False)
    use_theme(d)
    ids = typing_xi(d)
    # the pack's 26 keys no longer stand for the app's: the app's, 分词 its own
    check("apostrophe" in ids and "shift" not in ids, f"导入后画的应是自带的 26 键，打 xi 时那格是分词：{sorted(ids)[:40]}")
    d.step("当作升级后第一次启动")
    out = d.sh(f"run-as {PKG} rm no_backup/theme-separator-added no_backup/theme-layouts-listed; am force-stop {PKG}")
    check("No such file" not in out, f"标记文件不在（第一次启动没写？）：{out.strip()[:120]}")
    # a force-stop drops the current keyboard to the system's, and then the launcher opens the guide's two steps
    ensure_ime(d)
    # 外观 → 布局 waits for the start's off-thread work, the input method's page does not, so it is opened after
    check(layout_card(d, "uat-shift060 · 旧 26 键"), "布局页没有「uat-shift060 · 旧 26 键」")
    gear(d, "拼音")
    check(d.wait_text("uat-shift060 · 旧 26 键（自定义）", timeout=5, contains=True), f"重启后拼音没换成转出来的 26 键：{d.screen().texts()[:16]}")
    keyboard_back(d)
    ids = typing_xi(d)
    # a layout of the user's is found by its labels (分词), the app's by its scene ids too (apostrophe)
    sep = "apostrophe" if "apostrophe" in ids else "分词"
    check(sep in ids and "shift" not in ids, f"重启后打 xi 时那格不是分词：{sorted(ids)[:40]}")
    d.open_page("text")
    d.type("xi")
    d.tap(d.keys(refresh=True)[sep], 0.6)
    d.type("an")
    code = d.preedit()
    d.clear()
    check("xi'an" in code.replace(" ", ""), f"分词后编码不是 xi'an：{code!r}")
    d.step("之后导入的不改")
    push_shift060_pack(d, "uat-shift060b")
    import_theme(d, "uat-shift060b", confirm=False)
    answer_pack(d)
    # a pack's boards are on for no input method till 用在… turns one on, which also switches to it
    card = layout_card(d, "uat-shift060b · 旧 26 键")
    check(card, "布局页没有「uat-shift060b · 旧 26 键」")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    d.wait_text("「uat-shift060b · 旧 26 键」用在", timeout=5, where="all")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    ids = typing_xi(d)
    check("shift" in ids and not {"apostrophe", "分词"} & ids, f"之后导入的包的 26 键打 xi 时那格应是 ⇧：{sorted(ids)[:40]}")
    return "导入后是自带的分词；重启后拼音换成转出来的 26 键，打字时是分词（xi'an）；之后导入的那块仍是 ⇧"


# the theme maker's example 薄荷 17 键 (a pack with its own layouts/k18.xml), also keyboard-scene's test data
MINT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "lib", "keyboard-scene", "src", "commonTest", "data", "mint-k17")


def push_mint_pack(d, name="uat-mint"):
    """<name>.theme in 下载: 0.6.0's 薄荷 17 键 example pack (its theme.xml and layouts/k18.xml) renamed"""
    with open(os.path.join(MINT, "theme.xml"), encoding="utf-8") as f:
        xml = f.read()
    assert 'name="薄荷 17 键"' in xml
    p = os.path.join(tempfile.gettempdir(), f"{name}-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml.replace('name="薄荷 17 键"', f'name="{name}"', 1))
        z.write(os.path.join(MINT, "layouts", "k18.xml"), "layouts/k18.xml")
    push_download(d, p, name)


def keyboard_back(d, tries=3):
    """the test page's keyboard after a force-stop: the system starts the input method again late (another one meanwhile)"""
    for i in range(tries):
        try:
            d.open_page("text")
            return d.keys(refresh=True)
        except Blocked:
            if i == tries - 1:
                raise
            time.sleep(5.0)


def unseen_notice(d):
    """the theme layouts' notice waiting to be said on the keyboard (KotlinHost.tellUnseen), "" none"""
    out = d.sh(f"run-as {PKG} cat shared_prefs/{PKG}_preferences.xml")
    m = re.search(r'<string name="theme_layouts_unseen">([^<]*)</string>', out)
    return m.group(1) if m else ""


@case("ST-175", base="B0-设置", mutates=True)
def st175(d):
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    pinyin_keyboard(d, "18 键")
    push_mint_pack(d)
    import_theme(d, "uat-mint", confirm=False)
    answer_pack(d, with_layouts=False)
    use_theme(d)
    d.step("当作升级后第一次启动")
    # the test page's browser stopped, and first: left on top, its field brings the app's keyboard back as it starts and the
    # notice is said there
    out = d.sh(f"am force-stop org.chromium.webview_shell; run-as {PKG} rm no_backup/theme-layouts-listed; am force-stop {PKG}")
    check("No such file" not in out, f"标记文件不在（第一次启动没写？）：{out.strip()[:120]}")
    # a force-stop drops the current keyboard to the system's, and then the launcher opens the guide's two steps
    ensure_ime(d)
    told = "主题「uat-mint」带的17 键已放进 外观 → 布局，拼音正在用"
    # the settings first: 外观 → 布局 waits for the start's off-thread work; a keyboard asked for at once waits on a restart
    d.step("布局页、拼音的键盘")
    check(layout_card(d, "uat-mint · 17 键"), "布局页没有「uat-mint · 17 键」")
    check(d.wait_text("用在：拼音", timeout=5, where="all"), f"卡片下没写「用在：拼音」：{d.screen().texts()[:20]}")
    gear(d, "拼音")
    check(d.wait_text("uat-mint · 17 键（自定义）", timeout=5, contains=True), f"拼音的「键盘」不是 uat-mint · 17 键：{d.screen().texts()[:16]}")
    d.step("键盘上的提示")
    # a dump as the keyboard comes up may miss the notice: what waits to be said is read off the settings
    check(told in unseen_notice(d), f"等着说的提示不是「{told}」：{unseen_notice(d)!r}")
    keyboard_back(d)
    d.wait(lambda x: not unseen_notice(d), 15, what="提示说过")
    d.step("再启动不再提示")
    d.sh(f"am force-stop {PKG}")
    ensure_ime(d)
    keyboard_back(d)
    time.sleep(2.0)
    check(not d.screen().find(contains=told, where="ime") and not unseen_notice(d), "再启动又提示了一次")
    return "重启后提示一次；布局页 uat-mint · 17 键 用在：拼音；拼音的键盘是它；再启动不提示"


case("ST-152", needs="jvm:PopupOverridesFragmentTest$Cards.aKeyboardsCardSaysHowManyOfItsKeysAreChanged、PopupOverridesFragmentTest$Cards.theFunctionKeysAreTwelveCellsFourAcross、"
               "PopupOverridesFragmentTest$Cards.undoIsTheTitleBarsAndResetAllInItsMenu")(lambda d: None)


def settings_search(d, code, word=None):
    """the settings search (🔍 on the home page) with what code types: the candidate word picked, or the letters as typed"""
    home(d)
    d.tap(d.wait(lambda s: s.find(desc="搜索设置"), 8, what="首页的 🔍").c, 1.0)
    field = d.wait(lambda s: next((n for n in s.app() if n.cls.endswith("EditText")), None), 8, what="搜索框")
    if not d.screen().find(rid="candidate_view", where="ime") and not d.keys(refresh=True):
        d.tap(field.c, 1.0)
    d.type(code)
    if word:
        d.pick(word)
    else:
        d.enter()
    d.hide_keyboard()


def open_result(d, title, under):
    """the result titled title whose line under it has under, tapped (the log emptied first: flash_shot reads it)"""
    def row(s):
        for t in s.app():
            # not the search field, which reads the same when the word typed is the title
            if t.text == title and not t.cls.endswith("EditText") and any(under in n.text and t.b[1] < n.c[1] < t.b[1] + 260 for n in s.app()):
                return t
    n = d.wait(row, 10, step=0.3, what=f"「{title}」（{under}）那条结果")
    d.sh("logcat -c")
    d.tap(n.c, 0)


def result_rows(s):
    """the search results on screen top to bottom: (title, the line under it) of each row"""
    rows = {}
    for n in s.app():
        r = n.row()
        if n.cls.endswith("TextView") and r is not n and r.kids and r.kids[0] is n:
            rows[id(r)] = (r.b[1], n.text, r.kids[1].text if len(r.kids) > 1 else "")
    return [(t, under) for _, t, under in sorted(rows.values())]


def flash_shot(d, id, note):
    """the screen ~300 ms into the page's flash of id (SearchHighlight logs 「search: flashed <id>」 as it presses, for
    600 ms): frames taken on the device from just after the tap, as one PNG screencap after the line (~600 ms) came
    too late; a page that never flashes it fails here"""
    import io, struct
    from PIL import Image
    tmp = "/data/local/tmp/uat-flash"
    # a raw screencap takes ~70 ms; the last 30 kept, the cap ending a loop left behind
    rec = subprocess.Popen(["adb", "-s", d.serial, "shell",
                            f"rm -rf {tmp}; mkdir -p {tmp}; i=0; while [ ! -e {tmp}/stop ] && [ $i -lt 400 ]; do "
                            f"t=$(date +%s.%N); screencap {tmp}/$i.raw; echo $i $t >> {tmp}/at; rm -f {tmp}/$((i-30)).raw; i=$((i+1)); done"],
                           stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        end = time.time() + 15
        while not (line := d.sh(f"logcat -d -v epoch | grep -F 'search: flashed {id}'").strip()):
            if time.time() > end:
                raise Fail(f"没有闪 {id}")
            time.sleep(0.05)
        at = float(line.splitlines()[0].split()[0]) + 0.3
        time.sleep(0.8)
    finally:
        d.sh(f"touch {tmp}/stop")
        rec.wait(20)
    frames = [(abs(float(t) - at), i) for i, t in (ln.split() for ln in d.sh(f"cat {tmp}/at").splitlines())]
    gap, i = min(frames)
    raw = d.adb("exec-out", "cat", f"{tmp}/{i}.raw", binary=True)
    d.sh(f"rm -rf {tmp}")
    if gap > 0.15 or len(raw) < 16:
        raise Blocked(f"没拍到闪 {id} 的那一下（最近的一帧差 {gap:.2f} 秒）")
    w, h, _, _ = struct.unpack("<4I", raw[:16])
    out = io.BytesIO()
    Image.frombuffer("RGBA", (w, h), raw[16:16 + w * h * 4], "raw", "RGBA", 0, 1).convert("RGB").save(out, "PNG")
    d.shot("app", note, png=out.getvalue())


@case("ST-165", base="B0-设置", visual=True)
def st165(d):
    settings_search(d, "zhuyin", "注音")
    open_result(d, "注音九键", "按键字符和快捷键")
    flash_shot(d, "view:keys/board/zy9", "搜注音点注音九键：按键字符和快捷键，注音九键的卡片按下的样子")
    s = d.wait(lambda s: sum(n.text == "注音九键" for n in s.app()) >= 2 and s, 8, step=0.3, what="选中注音九键（卡片和下面的标题）")
    check(s.find(text="翻转上下滑"), f"不在按键字符和快捷键：{s.texts()[:10]}")
    d.back(1.0)
    field = d.wait(lambda s: next((n for n in s.app() if n.cls.endswith("EditText")), None), 8, what="回到搜索页")
    d.tap(field.c, 1.0)
    d.press("bksp", 4, after=0.3)
    d.type("fanzhuan")
    d.pick("翻转")
    d.hide_keyboard()
    open_result(d, "翻转上下滑", "按键字符和快捷键")
    flash_shot(d, "view:keys/flip", "搜翻转点翻转上下滑：翻转上下滑按钮按下的样子")
    return "注音九键选中，两张注音九键的字；翻转上下滑的页"


@case("ST-223", base="B0-设置", visual=True)
def st223(d):
    def card(what):
        # the 滑动列 card is taller than the screen: 翻转上下滑 under it is out of view
        s = d.wait(lambda s: s.find(text="按键字符和快捷键") and s, 8, step=0.3, what=f"{what}：按键字符和快捷键")
        n = next((n for n in s.app() if n.cls.endswith("RadioButton") and n.text == "滑动列"), None)
        check(n and n.checked, f"{what}：选中的不是滑动列卡片")
        check(s.find(text="网址") and not s.find(text="确定", where="all"), f"{what}：没有网址那一行，或打开了编辑框")
    settings_search(d, "wangzhi", "网址")
    open_result(d, "滑动列 · 网址", "按键字符和快捷键")
    flash_shot(d, "view:keys/scroll/url", "搜网址点滑动列 · 网址：滑动列卡片选中，网址那一行按下的样子")
    card("网址")
    settings_search(d, "huadonglie", "滑动列")
    open_result(d, "滑动列", "按键字符和快捷键")
    flash_shot(d, "view:keys/board/scroll", "搜滑动列点滑动列：滑动列卡片按下的样子")
    card("滑动列")
    return "网址那一行闪、滑动列卡片闪，都停在按键字符和快捷键的滑动列，没打开编辑框"


@case("ST-166", base="B0-设置", visual=True)
def st166(d):
    groups = ("三级字", "繁体字", "其它表外字", "扩展区")
    settings_search(d, "fanti", "繁体")
    open_result(d, "繁体字", "生僻字屏蔽")
    flash_shot(d, "view:rare/group/TRAD", "搜繁体点繁体字：生僻字屏蔽的四张卡片，繁体字那张按下的样子")
    s = d.wait(lambda s: all(next((n for n in s.app() if n.desc.startswith(g + "，") or n.text == g), None) for g in groups) and s,
               30, step=0.1, what="四张组卡片")
    check(not s.find(text="全部屏蔽") or s.find(text="三级字"), "打开了繁体字的网格")
    return "四张组卡片都在"


@case("ST-169", base="B0-设置", visual=True)
def st169(d):
    settings_search(d, "pixel")
    open_result(d, "Pixel", "外观")
    flash_shot(d, "view:theme/pixel", "搜 Pixel：外观的主题页，Pixel 那张按下的样子")
    s = d.wait(lambda s: s.find(text="Pixel") and s.find(text="大小与样式") and s, 10, step=0.1, what="外观的主题页上的 Pixel")
    return "外观的主题页，Pixel 看得见"


KEYS_PAGE = [("按键字符和快捷键", False), ("工具栏按钮", False), ("手势", False),
             ("键面", True), ("按键时弹出显示字符", False), ("中文键盘字母大小写", False),
             ("长按和滑动", True), ("长按延迟", False), ("滑动方向", False), ("滑动图标位置", False), ("打字时不触发编辑类滑动", False),
             ("空格和语言键", True), ("长按空格", False), ("滑动空格移动光标", False), ("显示语言切换键", False)]


@case("ST-248", base="B0-设置", visual=True)
def st248(d):
    home(d, "按键")
    d.shot("app", "按键页：三条链接在最上面，下面键面一组")
    rows = [(t, cat) for t, _, cat in d.pref_rows()]
    d.shot("app", "按键页翻到底：长按和滑动、空格和语言键")
    check(rows == KEYS_PAGE, f"按键页从上往下是 {rows}")
    return "三条链接、三组，各行的顺序对，没有语音的行"


def lit_rows(d, titles):
    """{title: whether its row can be tapped} of a preference page, scrolled through from the top"""
    d.scroll_top()
    out = {}
    for _ in range(8):
        s = d.screen()
        for n in s.app():
            if n.rid == "title" and n.text in titles:
                out[n.text] = n.enabled
        if len(out) == len(titles) or not d.scroll(s):
            break
    d.scroll_top()
    return out


VOICE_GREYED = ("说话时暂停播放", "句末句号", "语音写法", "改错后问要不要记住")


@case("ST-250", base="B0-设置", mutates=True, visual=True, needs="novoice:没有语音包时的语音输入页，中途导入基础语音包（uat.py run --no-voice）")
def st250(d):
    import uat
    uat.without_voice(d)
    try:
        said = voice_page_lit_by_import(d)
    except BaseException:
        uat.voice_dropped(d, failed=True)
        raise
    uat.voice_dropped(d, failed=False)
    return said


def voice_page_lit_by_import(d):
    """ST-250 from no voice pack to the base one imported: what it saw"""
    import uat
    home(d)
    row = d.summary("语音输入") or ""
    check(row == "没有语音包：导入后才能用", f"首页语音输入那一行是「{row}」")
    d.shot("app", "首页：没有语音包时语音输入那一行")
    d.goto("语音输入")
    s = d.wait(lambda s: s.find(text="导入语音包后才能使用语音输入") and s, 8, step=0.3, what="语音输入页顶上的卡片")
    check(s.find(text="导入语音包"), f"卡片上没有「导入语音包」：{s.texts()[:8]}")
    d.shot("app", "没有语音包的语音输入页：卡片，几行设置灰掉")
    lit = lit_rows(d, VOICE_GREYED + ("语音包", "怎么开始说话"))
    check(not any(lit.get(t, True) for t in VOICE_GREYED), f"该灰掉的几行：{lit}")
    check(lit.get("语音包") and lit.get("怎么开始说话"), f"语音包、怎么开始说话该能点：{lit}")

    # its greyed row aside, the 语音写法 page opened from the search edits as usual
    words = script("13-words")
    settings_search(d, "xiefa", "写法")
    open_result(d, "语音写法", "语音输入")
    d.wait(lambda s: any(n.cls.endswith("ActionButton") for n in s.app()) or None, 15, step=0.3, what="语音写法页读完（+）")
    sw = d.wait(lambda s: next((n for n in s.app() if n.text == "单位写成符号"), None), 5, step=0.3, what="单位写成符号")
    check(sw.enabled, "没有语音包时从搜索打开的语音写法页上，单位写成符号是灰的")
    words.fab(d)
    words.focus(d, words.edits(d)[0])
    d.type("weixin")
    d.cands()
    d.pick("微信")
    words.focus(d, words.edits(d)[1])
    words.type_letters(d, "wx")
    d.hide_keyboard()
    words.ok(d)
    d.wait(lambda s: any(t.startswith("微信 → wx") for t in s.texts()) or None, 8, step=0.3, what="加的「微信 → wx」")
    d.shot("app", "没有语音包时从搜索打开语音写法页：加了一条「微信 → wx」")

    # a greyed row found: the page opens on it and it flashes under a veil
    settings_search(d, "jumo", "句末")
    open_result(d, "句末句号", "语音输入")
    flash_shot(d, "pref:voice_end_mark", "搜句末点句末句号：语音输入页，灰着的句末句号闪一下（盖一层浅色）")

    # imported while the page is open: lit at once
    uat.import_packs(d, voice=True)
    s = d.wait(lambda s: not s.find(text="导入语音包后才能使用语音输入") and s, 10, step=0.3, what="导入后卡片不见")
    lit = lit_rows(d, VOICE_GREYED)
    check(all(lit.get(t) for t in VOICE_GREYED), f"导入后几行该能点：{lit}")
    line = d.wait(lambda s: (d.summary("语音包", s) or "").startswith("当前：基础") and d.summary("语音包", s), 10, step=0.3,
                  what="语音包那一行写当前：基础语音")
    d.shot("app", "导入基础语音包后的语音输入页（没重开）")
    home(d)
    row = d.wait(lambda s: (d.summary("语音输入", s) or "").startswith("基础语音") and d.summary("语音输入", s), 8, step=0.3,
                 what="首页语音输入那一行写基础语音")
    d.shot("app", "首页：导入基础语音包后语音输入那一行")
    home(d, "语音输入", "语音写法")
    d.wait(lambda s: any(t.startswith("微信 → wx") for t in s.texts()) or None, 15, step=0.3, what="导入后语音写法里还有「微信 → wx」")

    # an old name finds the row by its new one
    settings_search(d, "yuyinshibie", "语音识别")
    open_result(d, "语音包", "语音输入")
    flash_shot(d, "pref:voice_engine", "搜旧名语音识别：语音输入页，语音包那一行闪一下")

    settings_search(d, "yuyin", "语音")
    rows = d.wait(lambda s: (r := result_rows(s)) and [t for t, _ in r].count("语音输入") >= 2 and r, 10, step=0.3,
                  what="搜语音的结果")
    titles = [t for t, _ in rows]
    same = [i for i, t in enumerate(titles) if t == "语音输入"]
    # one tier, shorter names first (docs/settings.md): 语音包 may stand above, nothing as long or longer
    check(same == list(range(same[0], same[0] + len(same))), f"搜语音：同名的语音输入没挨在一起：{rows}")
    check(all(len(t) < len("语音输入") for t in titles[:same[0]]), f"搜语音：语音输入前面有不比它短的名字：{rows}")
    check(not any(w in rows[same[0]][1] for w in ("长按空格", "按键字符")), f"搜语音：同名的语音输入里第一条不是语音输入页本身：{rows}")
    others = [i for i, t in enumerate(titles) if t == "语音写法"]
    check(all(i > same[-1] for i in others), f"搜语音：语音写法排到了同名的语音输入前面：{rows}")
    d.shot("app", "搜语音：短的语音包在前；语音输入页排在同名的语音输入（长按空格、按键字符和快捷键）最前，它们挨在一起，语音写法在后")

    home(d, "语音输入")
    how = d.summary("怎么开始说话") or ""
    check(how == "按住空格说话，或点工具栏的麦克风", f"怎么开始说话写「{how}」")
    d.sh("logcat -c")
    d.tap_text("怎么开始说话", owe=None)
    flash_shot(d, "pref:space_long_press_behavior", "点怎么开始说话：按键页，长按空格那一行闪一下")
    return f"首页「{row}」；没有包时从搜索加了「微信 → wx」，导入后还在；导入后语音包「{line}」；旧名找到语音包；怎么开始说话「{how}」跳到长按空格"




LAYOUTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "layouts")


def push_layout(d, name):
    """uat/fixtures/layouts/<name>.layout into 下载, scanned so the file picker lists it"""
    d.sh(f"rm -f /sdcard/Download/{name}*.layout")
    d.adb("push", os.path.join(LAYOUTS, f"{name}.layout"), f"/sdcard/Download/{name}.layout")
    d.sh(f"touch /sdcard/Download/{name}.layout")   # adb push keeps the old mtime: sorted out of the picker's first screen
    d.sh(f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{name}.layout")
    time.sleep(1)


def preview_png(d):
    """the 外观 page's upper part, the preview, above the tabs"""
    tab = d.screen().find(text="主题")
    if not tab:
        raise Blocked("外观页没有页签")
    im = d.png().convert("L")
    return im.crop((0, tab.b[1] // 3, im.size[0], tab.b[1] - 4)).resize((80, 40))


def differs(a, b):
    return sum(abs(x - y) for x, y in zip(a.getdata(), b.getdata())) / (80 * 40) > 0.8


def import_layout(d, name):
    """布局's + → 导入布局文件 → [name] in the picker; the dialog that follows left open"""
    appearance_tab(d, "布局")
    # the + a moment after the tab (seen missing on the first case after a boot)
    plus = d.wait(lambda s: s.find(desc="新增布局"), 8, what="布局页的 +")
    d.tap(plus.c, 1.5)
    d.tap_text("导入布局文件", scroll=False, after=0.5)
    # cold-started after a boot, the picker takes seconds; until then only the launcher's taskbar shows, so only DocumentsUI's nodes are read
    in_picker(d, timeout=15)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")

    def picker(s):
        return [k for k in s.nodes if k.pkg.endswith("documentsui")]

    def file(s):
        return next((k for k in picker(s) if k.text and k.text.startswith(name)), None)

    def titled(s, *texts):
        return next((k for k in picker(s) if k.text in texts), None)

    s = d.screen()
    n = file(s)
    if not n and titled(s, "下载", "Downloads"):
        d.tap(titled(s, "下载", "Downloads").c, 2.0)
        s = d.screen()
        n = file(s)
    # opened on DocumentsUI's 最近用过, 下载 not on screen: the drawer's ☰, as 15-privacy-backup has it
    if not n and titled(s, "最近用过", "近期的文件", "最近", "Recent"):
        to_downloads(d, s)
        s = d.screen()
        n = file(s)
    if not n:
        raise Blocked(f"文件选择里没有 {name}：{[k.text for k in picker(s) if k.text][:8]}")
    d.tap(n.c, 3.0)
    # a tap while 下载's list is still settling is lost and the picker stays: tap the file again
    if "documentsui" in d.top_activity():
        n = file(d.screen())
        if n:
            d.tap(n.c, 3.0)


def skip_use(d):
    """after 导入: 现在就用在…？ answered 先不用"""
    try:
        d.wait_text("现在就用在", timeout=6, where="all", contains=True)
    except Blocked:
        raise Blocked(f"导入后没问现在就用在哪：{d.screen().texts('all')[:10]}")
    d.tap_text("先不用", where="all", scroll=False, after=1.5)


def layout_card(d, name):
    appearance_tab(d, "布局")
    n = d.screen().find(text=name)
    # down the list, then back up: the tab comes back where it was left, possibly past the card; up from inside
    # the list, as the page's keyboard preview over it (to y 982) does not scroll it; slow drags, as a fling went
    # past a card between two looks
    for frm, to in [((540, 1800), (540, 1200))] * 3 + [((540, 1300), (540, 1900))] * 6:
        if n:
            break
        d.swipe(frm, to, 1000, after=1.0)
        n = d.screen().find(text=name)
    # the line under it (用在：…) on screen too
    if n and n.c[1] > 1700:
        d.swipe((540, 1800), (540, 1200), 1000, after=1.0)
        n = d.screen().find(text=name)
    return n


@case("ST-147", base="B0-设置", visual=True)
def st147(d):
    appearance_tab(d, "主题")
    s = d.screen()
    check(all(s.find(text=t) for t in ("主题", "大小与样式", "布局")), f"外观页签不是三页：{s.texts()[:10]}")
    original = preview_png(d)
    appearance_tab(d, "布局")
    s = d.screen()
    for t in ("字母键盘", "26 键", "18 键", "14 键", "九键"):
        check(s.find(text=t), f"布局页没有「{t}」：{s.texts()[:16]}")
    check(s.find(desc="新增布局"), "布局页右下角没有 +")
    d.shot("app", "外观 → 布局：字母键盘段的自带键盘")
    d.tap(s.find(text="14 键").c, 1.5)
    fourteen = preview_png(d)
    check(differs(original, fourteen), "点 14 键后预览没变")
    d.shot("app", "点 14 键：上方预览换成 14 键")
    d.hold(s.find(text="26 键").c, 1000)
    time.sleep(1.0)
    check(not d.screen().find(text="删除"), "长按自带的布局出了菜单")
    # the two 注音 cards end the letters' section, below the first screen
    zhuyin = layout_card(d, "注音九键")
    check(zhuyin, f"布局页没有「注音九键」：{d.screen().texts()[:16]}")
    s = d.screen()
    check(s.find(text="注音大千"), f"布局页没有「注音大千」：{s.texts()[:16]}")
    numbers = [n for n in s.app() if n.text == "数字键盘"]
    check(all(n.c[1] > zhuyin.c[1] for n in numbers), "注音九键不在数字键盘段之前")
    d.shot("app", "外观 → 布局：字母键盘段最后是注音大千、注音九键")
    check(layout_card(d, "乱序17"), f"布局页没有「乱序17」：{d.screen().texts()[:16]}")
    check(layout_card(d, "数字键盘"), f"布局页没有「数字键盘」：{d.screen().texts()[:16]}")
    appearance_tab(d, "主题")
    check(not differs(original, preview_png(d)), "切到主题页后预览没回到原来的键盘")
    return "三页签；布局页六块字母键盘（含注音大千、注音九键）和数字键盘；点 14 键预览换了，回主题页换回"


@case("ST-148", base="B0-设置", mutates=True, visual=True)
def st148(d):
    for n in ("uat-qwerty-1.0", "uat-qwerty-1.1"):
        push_layout(d, n)
    appearance_tab(d, "布局")
    d.tap(d.screen().find(desc="新增布局").c, 1.5)
    s = d.screen()
    check(s.find(text="导入布局文件") and s.find(contains="在网页上做布局"), f"+ 的菜单不对：{s.texts()[:6]}")
    d.back(after=1.0)
    import_layout(d, "uat-qwerty-1.0")
    for told in ("导入布局 UAT 26 键？", "UAT", "1.0", "CC0", "验收测试用", "拼音", "哈哈"):
        check(d.wait_text(told, timeout=8, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:12]}")
    d.shot("app", "导入确认框：预览、作者、版本、能用在哪、直接打出的文字")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    skip_use(d)
    check(layout_card(d, "UAT 26 键"), "导入后列表里没有 UAT 26 键")
    import_layout(d, "uat-qwerty-1.1")
    check(d.wait_text("替换已有的『UAT 26 键』1.0 → 1.1", timeout=8, where="all", contains=True),
          f"1.1 的确认框没写替换：{d.screen().texts('all')[:12]}")
    d.tap_text("取消", where="all", scroll=False, after=2.0)
    import_layout(d, "uat-qwerty-1.1")
    d.wait_text("替换已有的", timeout=8, where="all", contains=True)
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    skip_use(d)
    # scrolled to it first: the built-in cards can put it below the fold
    check(layout_card(d, "UAT 26 键"), "替换后列表里没有 UAT 26 键")
    check(len([n for n in d.screen().app() if n.text == "UAT 26 键"]) == 1, "替换后不止一张 UAT 26 键")
    card = layout_card(d, "UAT 26 键")
    d.hold(card.c, 1000)
    time.sleep(1.0)
    d.tap_text("信息", scroll=False, after=2.0)
    check(d.wait_text("1.1", timeout=5, where="all", contains=True), f"替换后信息里不是 1.1：{d.screen().texts('all')[:12]}")
    d.back(after=1.0)
    return "确认框写全；1.1 写「替换已有的『UAT 26 键』1.0 → 1.1」，取消不换，导入后只有一张、信息是 1.1"


@case("ST-149", base="B0-设置", mutates=True)
@both_builds
def st149(d):
    push_layout(d, "uat-qwerty-bad")
    import_layout(d, "uat-qwerty-bad")
    check(d.wait_text("这个布局导入不了", timeout=8, where="all"), f"没说导入不了：{d.screen().texts('all')[:10]}")
    check(d.wait_text("显示的字太长：最多 16 个字符", timeout=3, where="all", contains=True), f"没列出问题：{d.screen().texts('all')[:10]}")
    d.shot("app", "不合格的布局：列出第几行什么问题")
    d.tap_text("确定", where="all", scroll=False, after=1.5)
    # a picture: not text
    d.sh("cp /system/media/bootanimation.zip /sdcard/Download/uat-not-text.layout 2>/dev/null || "
         "head -c 2048 /dev/urandom > /sdcard/Download/uat-not-text.layout")
    d.sh("am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/uat-not-text.layout")
    time.sleep(1)
    import_layout(d, "uat-not-text")
    check(d.wait_text("这个文件不是布局", timeout=8, where="all", contains=True), f"没说不是布局：{d.screen().texts('all')[:10]}")
    d.tap_text("确定", where="all", scroll=False, after=1.5)
    said = "不合格的列出「显示的字太长」；不是文字的说不是布局"
    # the files only: a release build has no run-as, and what is seen above stands on it
    import uat
    if uat.BUILD == "release":
        return said + "；正式包不能 run-as，没查 files/layouts（JVM 的 CustomLayoutsTest 查不留文件）"
    check(d.sh(f"run-as {PKG} ls files/layouts 2>/dev/null").strip() == "", "拒绝后留下了文件")
    return said + "；什么都没留下"


@case("ST-150", base="B0-设置", mutates=True)
def st150(d):
    push_layout(d, "uat-qwerty-1.1")
    import_layout(d, "uat-qwerty-1.1")
    d.wait_text("导入布局 UAT 26 键？", timeout=8, where="all")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    skip_use(d)
    card = layout_card(d, "UAT 26 键")
    check(card, "列表里没有 UAT 26 键")
    d.hold(card.c, 1000)
    time.sleep(1.0)
    s = d.screen()
    check(all(s.find(text=t) for t in ("信息", "导出", "删除")), f"长按菜单不对：{s.texts()[:6]}")
    d.tap_text("信息", scroll=False, after=2.0)
    for told in ("UAT", "1.1", "CC0", "哈哈"):
        check(d.wait_text(told, timeout=5, where="all", contains=True), f"信息里没有「{told}」")
    d.back(after=1.0)
    before = set(d.sh("ls /sdcard/Download/ 2>/dev/null").splitlines())
    d.hold(layout_card(d, "UAT 26 键").c, 1000)
    time.sleep(1.0)
    d.tap_text("导出", scroll=False, after=2.0)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"导出后没出保存界面：{d.top_activity()}")
    d.tap_text("保存", where="all", scroll=False, after=2.5)
    new = sorted(set(d.sh("ls /sdcard/Download/ 2>/dev/null").splitlines()) - before)
    check(new == ["UAT 26 键.layout"], f"导出的文件是 {new}")
    out = os.path.join(tempfile.gettempdir(), f"uat-layout-{d.port}.layout")
    d.adb("pull", "/sdcard/Download/UAT 26 键.layout", out)
    with open(out, "rb") as a, open(os.path.join(LAYOUTS, "uat-qwerty-1.1.layout"), "rb") as b:
        check(a.read() == b.read(), "导出的文件和导入的不一样")
    d.hold(layout_card(d, "UAT 26 键").c, 1000)
    time.sleep(1.0)
    d.tap_text("删除", scroll=False, after=1.5)
    check(d.wait_text("删除「UAT 26 键」吗", timeout=5, where="all", contains=True), "删除前没问")
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(not d.screen().find(text="UAT 26 键"), "删除后卡片还在")
    d.sh("rm -f '/sdcard/Download/UAT 26 键.layout'")
    return "菜单 信息/导出/删除；信息写全；导出 UAT 26 键.layout 和导入的一样；问一次后删掉"




def import_uat_qwerty(d, use=None):
    """uat-qwerty-1.0 imported; 现在就用在 answered with the input methods of use ticked (None: 先不用)"""
    push_layout(d, "uat-qwerty-1.0")
    import_layout(d, "uat-qwerty-1.0")
    d.wait_text("导入布局 UAT 26 键？", timeout=8, where="all")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    if not use:
        skip_use(d)
        return
    d.wait_text("现在就用在", timeout=6, where="all", contains=True)
    for im in use:
        d.tap_text(im, where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)


def types_haha(d):
    """the a key on the test page: what reaches the field (the layout's a commits 哈哈, the app's types a)"""
    d.open_page("text")
    d.tap(d.keys(refresh=True)["a"], 1.0)
    text = d.field_text() or ""
    d.clear()
    return text


@case("ST-161", base="B0-设置", mutates=True, visual=True)
def st161(d):
    d.step("导入时用在拼音上")
    import_uat_qwerty(d, use=["拼音"])
    card = layout_card(d, "UAT 26 键")
    check(card, "导入后列表里没有 UAT 26 键")
    check(d.wait_text("用在：拼音", timeout=5, where="all"), f"卡片下没写「用在：拼音」：{d.screen().texts()[:20]}")
    d.shot("app", "导入后用在拼音上：卡片下写「用在：拼音」")
    check("哈哈" in types_haha(d), "拼音用 UAT 26 键时 a 键没打出「哈哈」")
    d.shot("ime", "拼音的键盘是导入的 UAT 26 键")
    gear(d, "拼音")
    check(d.wait_text("UAT 26 键（自定义）", timeout=5, contains=True), f"拼音的「键盘」没写 UAT 26 键（自定义）：{d.screen().texts()[:16]}")
    d.step("英文没选它")
    d.open_page("text")
    d.switch_im("英文")
    d.tap(d.keys(refresh=True)["a"], 1.0)
    text = d.field_text() or ""
    d.clear()
    d.switch_im("拼音")
    check("哈哈" not in text, f"英文没选它，a 键却打出了「哈哈」：{text!r}")
    return "导入时勾拼音：卡片写用在：拼音，拼音的 a 打出哈哈，拼音的键盘写 UAT 26 键（自定义）；英文不受影响"


@case("ST-350", base="B0-设置", mutates=True, visual=True)
def st351(d):
    d.step("导入注音布局，用在拼音上")
    push_layout(d, "uat-zhuyin-1.0")
    import_layout(d, "uat-zhuyin-1.0")
    for told in ("导入布局 UAT 注音？", "能用在：拼音的键盘"):
        check(d.wait_text(told, timeout=8, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:12]}")
    d.shot("app", "导入注音布局的确认框：能用在拼音的键盘")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用在 拼音 上吗？", timeout=6, where="all"), f"导入后没只问拼音：{d.screen().texts('all')[:10]}")
    d.tap_text("用", where="all", scroll=False, after=2.0)
    card = layout_card(d, "UAT 注音")
    check(card, "导入后列表里没有 UAT 注音")
    check(d.wait_text("用在：拼音", timeout=5, where="all"), f"卡片下没写「用在：拼音」：{d.screen().texts()[:20]}")
    # the 数字键盘 header and the app's number card follow the letter keyboards' section
    numbers = [n for n in d.screen().app() if n.text == "数字键盘"]
    check(all(n.c[1] > card.c[1] for n in numbers), "UAT 注音的卡片不在字母键盘段")
    d.shot("app", "UAT 注音在字母键盘段，用在：拼音")
    d.step("拼音按它打注音")
    d.open_page("text")
    kb = d.need_keyboard()
    clickable = [n for n in kb.walk() if n.clickable and n.texts()]
    top = min(n.c[1] for n in clickable)
    first_key = min((n for n in clickable if n.c[1] < top + 20), key=lambda n: n.c[0])
    check(first_key.texts()[0] == "ㄆ", f"第一行最左边是「{first_key.texts()[0]}」，不是导入布局的 ㄆ")
    d.shot("ime", "拼音的键盘是导入的注音布局：第一行最左边是 ㄆ")
    d.tap(first_key.c, 0.6)
    code = d.preedit()
    check(code == "ㄆ", f"点 ㄆ 后码行是「{code}」")
    d.enter()
    got = d.expect_field("ㄆ")
    gear(d, "拼音")
    check(d.wait_text("UAT 注音（自定义）", timeout=5, contains=True), f"拼音的「键盘」没写 UAT 注音（自定义）：{d.screen().texts()[:16]}")
    return f"确认框只给拼音；卡片在字母键盘段写用在：拼音；第一行最左边 ㄆ，码行「{code}」，框里「{got}」；拼音的键盘写 UAT 注音（自定义）"


@case("ST-360", base="B0-双拼", mutates=True, visual=True)
def st360(d):
    def first_row():
        k = d.keys(refresh=True)
        return k["s"][0] < k["h"][0], k
    d.step("方案乱序17，导入从乱序17 改的布局，用在双拼上")
    gear(d, "双拼")
    choose(d, "双拼方案", "乱序17")
    push_layout(d, "uat-luan17-1.0")
    import_layout(d, "uat-luan17-1.0")
    for told in ("导入布局 UAT 乱序17？", "能用在：双拼的键盘"):
        check(d.wait_text(told, timeout=8, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:12]}")
    d.shot("app", "导入乱序17 布局的确认框：能用在双拼的键盘")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用在 双拼 上吗？", timeout=6, where="all"), f"导入后没问双拼：{d.screen().texts('all')[:10]}")
    d.tap_text("用", where="all", scroll=False, after=2.0)
    card = layout_card(d, "UAT 乱序17")
    check(card, "导入后列表里没有 UAT 乱序17")
    check(d.wait_text("用在：双拼", timeout=5, where="all"), f"卡片下没写「用在：双拼」：{d.screen().texts()[:20]}")
    numbers = [n for n in d.screen().app() if n.text == "数字键盘"]
    check(all(n.c[1] > card.c[1] for n in numbers), "UAT 乱序17 的卡片不在字母键盘段")
    d.step("双拼按它打")
    d.open_page("text")
    d.switch_im("双拼")
    swapped, k = first_row()
    d.shot("ime", "双拼的键盘是导入的乱序17：第一行 Sh 在 HP 左边")
    check(swapped, f"第一行 s 在 {k['s']}、h 在 {k['h']}：不是导入布局的 Sh、HP")
    d.type("njhb")
    c = d.cands()
    d.clear()
    check(first(c) == "你好", f"njhb 的候选 {c[:6]}")
    gear(d, "双拼")
    check(d.wait_text("UAT 乱序17（自定义）", timeout=5, contains=True), f"双拼的「键盘」没写 UAT 乱序17（自定义）：{d.screen().texts()[:16]}")
    d.step("换成小鹤是 26 键，换回乱序17 又是它")
    choose(d, "双拼方案", "小鹤")
    d.open_page("text")
    d.switch_im("双拼")
    k = d.keys(refresh=True)
    check(all(ch in k for ch in "aeiou"), f"小鹤下键盘 {sorted(k)[:30]}")
    gear(d, "双拼")
    choose(d, "双拼方案", "乱序17")
    d.open_page("text")
    d.switch_im("双拼")
    back, k = first_row()
    d.shot("ime", "换回乱序17：又是导入的布局")
    check(back, f"换回乱序17 后 s 在 {k['s']}、h 在 {k['h']}")
    return f"确认框给双拼；卡片在字母键盘段写用在：双拼；Sh 在 HP 左边，njhb {c[:3]}；小鹤下 26 键，换回乱序17 又是它"


def pinyin_keyboards(d):
    """the options of 输入法 → 拼音's 键盘, the list ⋯ → 切键盘 shows too"""
    gear(d, "拼音")
    d.tap_text("键盘", after=1.0)
    d.wait_text("注音全键盘", timeout=10, where="all")
    opts = d.screen().texts("all")
    d.back(after=0.5)
    return opts


@case("ST-162", base="B0-设置", mutates=True)
def st162(d):
    import_uat_qwerty(d)
    opts = pinyin_keyboards(d)
    check("UAT 26 键（自定义）" not in opts, f"导入时点了先不用，拼音的键盘选项里却有 UAT 26 键：{opts[:12]}")
    card = layout_card(d, "UAT 26 键")
    check(card, "导入后列表里没有 UAT 26 键")
    # its own card's line only: the app's 数字 and 符号 cards say 用在：数字键盘 / 符号面板 and may be on screen
    s = d.screen()
    under = [n.text for n in s.app() if n.text.startswith("用在：") and abs(n.c[0] - card.c[0]) < 200 and 0 < n.c[1] - card.c[1] < 150]
    check(not under, f"没用在输入法上，卡片下却写了「用在：」：{under}")
    d.step("点卡片 → 用在… 勾拼音、英文")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    check(d.wait_text("「UAT 26 键」用在", timeout=5, where="all"), f"没出「用在」勾选：{d.screen().texts('all')[:10]}")
    for im in ("拼音", "双拼", "英文"):
        check(d.screen().find(text=im, where="all"), f"用在… 里没有{im}")
    for im in ("拼音", "英文"):
        d.tap_text(im, where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(d.wait_text("用在：拼音、英文", timeout=5, where="all"), f"卡片下没写「用在：拼音、英文」：{d.screen().texts()[:20]}")
    check("哈哈" in types_haha(d), "拼音的 a 键没打出「哈哈」")
    opts = pinyin_keyboards(d)
    check("UAT 26 键（自定义）" in opts, f"用在拼音后拼音的键盘选项里没有 UAT 26 键：{opts[:12]}")
    d.step("再去掉拼音")
    card = layout_card(d, "UAT 26 键")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    d.wait_text("「UAT 26 键」用在", timeout=5, where="all")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(d.wait_text("用在：英文", timeout=5, where="all"), f"去掉拼音后卡片下不是「用在：英文」：{d.screen().texts()[:20]}")
    check("哈哈" not in types_haha(d), "去掉拼音后拼音的 a 键仍打出「哈哈」")
    return "点卡片 用在… 勾拼音、英文后卡片写用在：拼音、英文、拼音 a 打出哈哈；去掉拼音后换回全键盘"


@case("ST-163", base="B0-设置", mutates=True)
def st163(d):
    import_uat_qwerty(d, use=["拼音"])
    card = layout_card(d, "UAT 26 键")
    check(card, "导入后列表里没有 UAT 26 键")
    d.hold(card.c, 1000)
    time.sleep(1.0)
    d.tap_text("删除", scroll=False, after=1.5)
    check(d.wait_text("拼音正在用它，删掉后拼音换回 全键盘", timeout=5, where="all", contains=True),
          f"删除确认没说拼音正在用：{d.screen().texts('all')[:10]}")
    d.shot("app", "删正在用的布局：写清拼音换回全键盘")
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(not d.screen().find(text="UAT 26 键"), "删除后卡片还在")
    check("哈哈" not in types_haha(d), "删掉后拼音的 a 键仍打出「哈哈」")
    gear(d, "拼音")
    check(d.wait_text("全键盘\n屏幕上打拼音", timeout=5, contains=True), f"删掉后拼音的「键盘」不是全键盘：{d.screen().texts()[:16]}")
    return "确认框写「拼音正在用它，删掉后拼音换回 全键盘」；删后拼音是全键盘，a 打 a"


@case("ST-164", base="B0-设置", mutates=True)
def st164(d):
    import_uat_qwerty(d, use=["拼音"])
    check("哈哈" in types_haha(d), "拼音的 a 键没打出「哈哈」")
    d.step("布局文件不见了")
    out = d.sh(f"run-as {PKG} rm files/layouts/uat-qwerty.xml")
    check("No such file" not in out, f"布局文件不在：{out.strip()[:120]}")
    check("哈哈" not in types_haha(d), "文件删了，拼音的 a 键仍打出「哈哈」")
    gear(d, "拼音")
    check(d.wait_text("（读不出，暂用 全键盘）", timeout=5, contains=True), f"拼音的「键盘」没说读不出：{d.screen().texts()[:16]}")
    d.shot("app", "布局文件不见：键盘一项写「读不出，暂用 全键盘」")
    return "文件不见后拼音画全键盘（a 打 a），设置写「uat-qwerty（读不出，暂用 全键盘）」，选择不改"


case("ST-192", needs="jvm:CustomKeyboardTest.oneBasedOnABoardOfAnotherFamilyFallsBackToItsOwnFamilys、"
                     "LayoutListFragmentTest.aCardBasedOnAnotherFamilysBoardIsPreviewedAsTheKeyboardDrawsIt、"
                     "youmo-scene 的 a_grouped_layout_on_the_twenty_six_keys_is_held_to_the_eighteen_but_told_of_its_own_base")(lambda d: None)




def import_panel_layout(d, name, shown, use):
    """uat/fixtures/layouts/<name>.layout imported; 现在就用作数字键盘/符号面板吗？ answered 用 or 先不用"""
    push_layout(d, name)
    import_layout(d, name)
    d.wait_text(f"导入布局 {shown}？", timeout=8, where="all")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    try:
        d.wait_text("现在就用作", timeout=6, where="all", contains=True)
    except Blocked:
        raise Blocked(f"导入后没问现在就用作：{d.screen().texts('all')[:10]}")
    d.tap_text("用" if use else "先不用", where="all", scroll=False, after=2.0)


def number_ones(d, page="text", testbed=False):
    """on the test page [page] (the testbed's types page's field of that name with [testbed]): the number keyboard's 1 key
    as it is labelled (壹: uat-number's), 123 tapped on a text field"""
    if testbed:
        script("02-keyboard").testbed_field(d, page)
    else:
        d.open_page(page)
    keys = d.keys(refresh=True)
    if page == "text":
        if "123" not in keys and "返回" in keys:
            # the keyboard came up still on the number board an earlier case left: letters first, then 123
            d.tap(keys["返回"], 1.0)
            keys = d.keys(refresh=True)
        if "123" not in keys:
            raise Blocked(f"键盘上没有 123：{sorted(keys)[:30]}")
        d.tap(keys["123"], 1.0)
        d.keys(refresh=True)
    # by the faces: keys() also knows a key by its scene id, and the 壹 key's id is 1
    faces = {n.texts()[0] for n in d.need_keyboard().walk() if n.clickable and n.texts()}
    return [k for k in ("1", "壹") if k in faces]


@case("ST-170", base="B0-设置", mutates=True, visual=True)
def st170(d):
    push_layout(d, "uat-number-1.0")
    import_layout(d, "uat-number-1.0")
    d.wait_text("导入布局 UAT 数字？", timeout=8, where="all")
    check(d.screen().find(contains="能用在：数字键盘", where="all"), f"确认框没写能用在：数字键盘：{d.screen().texts('all')[:16]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用作数字键盘吗？", timeout=6, where="all"), f"导入后没问现在就用作数字键盘：{d.screen().texts('all')[:10]}")
    check(not d.screen().find(contains="现在就用在", where="all"), "数字键盘布局还问了用在哪些输入法")
    d.tap_text("用", where="all", scroll=False, after=2.0)
    check(layout_card(d, "UAT 数字"), "导入后列表里没有 UAT 数字")
    check(d.wait_text("用在：数字键盘", timeout=5, where="all"), f"卡片下没写「用在：数字键盘」：{d.screen().texts()[:20]}")
    d.shot("app", "导入数字键盘布局后用上：卡片下写「用在：数字键盘」")
    d.step("123、数字框、电话框、日期框都用它")
    # the browser left on the last run's number page opened the text page on the number board, every other run
    d.sh("am force-stop org.chromium.webview_shell")
    check(number_ones(d) == ["壹"], f"123 的数字键盘不是导入的：{number_ones(d)}")
    d.shot("ime", "123 的数字键盘：1 键写「壹」")
    d.tap(d.keys(refresh=True)["壹"], 1.0)
    typed = d.field_text() or ""
    d.clear()
    check("1" in typed, f"点「壹」打出的不是 1：{typed!r}")
    check(number_ones(d, "tel") == ["壹"], "电话框的数字键盘不是导入的")
    check(number_ones(d, "number") == ["壹"], "数字框的数字键盘不是导入的")
    check(number_ones(d, "date", testbed=True) == ["壹"], "日期框的数字键盘不是导入的")
    return "确认框写能用在：数字键盘；问现在就用作数字键盘；卡片写用在：数字键盘；123、数字框、电话框和日期框 1 键写壹（打出 1）"


@case("ST-171", base="B0-设置", mutates=True)
def st171(d):
    import_panel_layout(d, "uat-number-1.0", "UAT 数字", use=False)
    card = layout_card(d, "UAT 数字")
    check(card, "导入后列表里没有 UAT 数字")
    d.step("点卡片 → 数字键盘用这个")
    d.tap(card.c, 1.0)
    d.tap_text("数字键盘用这个", where="all", scroll=False, after=2.0)
    check(d.wait_text("用在：数字键盘", timeout=5, where="all"), f"用上后卡片下没写「用在：数字键盘」：{d.screen().texts()[:20]}")
    check(number_ones(d) == ["壹"], "用上后 123 的数字键盘不是导入的")
    d.step("点自带的「数字」→ 换回")
    builtin = layout_card(d, "数字")
    check(builtin, "数字键盘段没有自带的「数字」")
    d.tap(builtin.c, 1.0)
    d.tap_text("数字键盘用这个", where="all", scroll=False, after=2.0)
    # 用在：数字键盘 back under the app's card, in its column, and none under UAT 数字's
    builtin = layout_card(d, "数字")
    s = d.screen()
    mine = s.find(text="UAT 数字")
    under = lambda card: [n for n in s.app() if n.text == "用在：数字键盘" and card.b[0] <= n.c[0] <= card.b[2] and n.c[1] > card.c[1]]
    check(builtin and mine and under(builtin) and not under(mine),
          f"换回后「用在：数字键盘」不在自带的卡片下：{[(n.text, n.b) for n in s.app() if len(n.text) > 1][-8:]}")
    check(number_ones(d) == ["1"], "换回后 123 的数字键盘不是自带的")
    return "点 UAT 数字 → 数字键盘用这个：卡片写用在、123 1 键写壹；点自带的数字换回，用在回到自带的卡片下，1 键写 1"


@case("ST-172", base="B0-设置", mutates=True, visual=True)
def st172(d):
    def panel():
        """the symbol panel opened on the test page: its nodes (no keyboard_view: read off the input method's window),
        the categories' x against the panel's middle"""
        d.open_page("text")
        d.tap(d.keys(refresh=True)["符"], 1.5)
        s = d.screen()
        nodes = list(s.ime())
        shown = [n.text or n.desc for n in nodes if n.text or n.desc]
        cats = [n for n in nodes if n.text in ("常用", "最近")]
        check(cats, f"符号面板没有分类：{shown[:24]}")
        middle = (min(n.b[0] for n in nodes) + max(n.b[2] for n in nodes)) / 2
        return s, shown, cats[0].c[0] > middle
    d.step("先用自带的打开一次符号面板")
    s, shown, right = panel()
    check("返回" in shown and not right, f"自带的符号面板不是分类在左、返回键写返回：{shown[:24]}")
    d.tap(s.find(text="返回", where="ime").c, 1.0)
    d.step("导入、用上 UAT 符号（分类栏在右边）")
    import_panel_layout(d, "uat-symbols-1.0", "UAT 符号", use=True)
    check(layout_card(d, "UAT 符号"), "导入后列表里没有 UAT 符号")
    check(d.wait_text("用在：符号面板", timeout=5, where="all"), f"卡片下没写「用在：符号面板」：{d.screen().texts()[:20]}")
    s, shown, right = panel()
    check("回去" in shown and "返回" not in shown, f"符号面板的返回键不是「回去」：{shown[:24]}")
    check(right, f"换板后分类栏没到右边的槽：{shown[:24]}")
    d.shot("ime", "符号面板用导入的布局：返回键写「回去」，分类在右、格子在左")
    d.tap(s.find(text="回去", where="ime").c, 1.0)
    check("q" in d.keys(refresh=True), "点「回去」没回到字母键盘")
    return "先开过自带的面板；导入后卡片写用在：符号面板；面板返回键写回去，分类栏换到右边的槽，回去回到字母键盘"


def import_told(d, name, title, use):
    """uat/fixtures/layouts/<name>.layout imported, used on [use] (an input method; None: a panel's 用); the confirm dialog's
    lines under 注意："""
    push_layout(d, name)
    import_layout(d, name)
    check(d.wait_text(f"导入布局 {title}？", timeout=8, where="all"), f"没出导入确认框：{d.screen().texts('all')[:10]}")
    # under 注意： one line a finding, each after a ·
    told = [ln[2:] for t in d.screen().texts("all") for ln in t.split("\n") if ln.startswith("· ")]
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    if use:
        d.wait_text("现在就用在", timeout=6, where="all", contains=True)
        # one input method it can be used on: asked as a yes or no
        if d.screen().find(text=f"现在就用在 {use} 上吗？", where="all"):
            d.tap_text("用", where="all", scroll=False, after=2.0)
        else:
            d.tap_text(use, where="all", scroll=False, after=0.5)
            d.tap_text("确定", where="all", scroll=False, after=2.0)
    else:
        d.wait_text("现在就用作", timeout=6, where="all", contains=True)
        d.tap_text("用", where="all", scroll=False, after=2.0)
    return told


@case("ST-197", base="B0-设置", mutates=True, visual=True)
def st197(d):
    d.step("九键大回车：没有 0")
    told = import_told(d, "uat-nine-big-enter", "UAT 九键大回车", "拼音")
    check(told == ["没有数字键 0", "缺 ;、,、. 键，二笔不能用"], f"确认框的提醒不是「没有数字键 0」和二笔不能用：{told}")
    d.open_page("sentence")   # an empty textarea: Return is 换行
    k = d.keys(refresh=True)
    check("0" not in k and all(c in k for c in "123456789"), f"键盘不是九键大回车（1–9 有、0 没有）：{sorted(k)}")
    enter = next((n for n in d.need_keyboard().walk() if n.key == "enter"), None)
    bksp = next((n for n in d.need_keyboard().walk() if n.key == "backspace"), None)
    check(enter and bksp and enter.b[3] - enter.b[1] > 1.5 * (bksp.b[3] - bksp.b[1]), "回车不是占两行")
    d.shot("ime", "拼音用导入的九键大回车：右列没有 0，回车占两行")
    script("03-t9").t9(d, "64426")
    c = d.cands()
    check(c[:1] == ["你好"], f"64426 的候选 {c[:6]}")
    d.pick("你好")
    d.tap((enter.c[0], enter.b[1] + (enter.b[3] - enter.b[1]) * 3 // 4), 1.0)
    text = d.field_text() or ""
    check(text == "你好\n", f"框里是 {text!r}，预编辑 {d.preedit()!r}（点回车下半没换行？）")
    d.clear()
    d.open_page("text")
    d.tap(d.keys(refresh=True)["123"], 1.0)
    d.tap(d.keys(refresh=True)["0"], 1.0)
    zero = d.field_text() or ""
    d.clear()
    check(zero == "0", f"123 里点 0 打出 {zero!r}")
    d.step("17 键缺 M")
    told = import_told(d, "uat-k17-no-m", "UAT 17 键缺 M", "拼音")
    check(told == ["没有字母 m（密码框里也用这块键盘）", "缺 M 键，码表不能用"], f"确认框的提醒不是缺 m 和码表不能用：{told}")
    d.open_page("text")
    k = d.keys(refresh=True)
    check("hjk" in k and "m" not in k, f"键盘不是缺 M 的 17 键（有 HJK，没有 M）：{sorted(k)}")
    d.shot("ime", "拼音用缺 M 的 17 键：照它画，第 3 行 M 的地方空着")
    grouped_keys(d, "bn io hjk a io", at=[0.75, 0.25, 1 / 6, 0.5, 0.75])
    c = d.cands()
    check("你好" in c[:3], f"BN IO HJK A IO 的候选 {c[:6]}")
    d.pick("你好")
    d.step("符号面板没有格子")
    told = import_told(d, "uat-symbols-no-grid", "UAT 符号无格子", None)
    check(told == ["没有符号格子的位置：没有符号可选"], f"确认框的提醒不是只有没有格子：{told}")
    d.open_page("text")
    grouped_keys(d, "bn io hjk a io", at=[0.75, 0.25, 1 / 6, 0.5, 0.75])
    d.pick("你好")
    d.tap(d.keys(refresh=True)["符"], 1.5)
    s = d.screen()
    check(s.find(text="常用", where="ime"), f"符号面板没有分类：{s.texts('ime')[:20]}")
    d.shot("ime", "符号面板没有格子：格子那块空着，回去和 ⌫ 露在外面")
    bk = s.find(desc="退格", where="ime")
    check(bk, "符号面板上没有 ⌫")
    d.tap(bk.c, 1.0)
    left = d.field_text() or ""
    check(left == "你", f"点 ⌫ 后框里是 {left!r}")
    d.tap(d.screen().find(text="回去", where="ime").c, 1.0)
    check("hjk" in d.keys(refresh=True), "点「回去」没回到字母键盘")
    d.clear()
    return f"九键大回车只提醒没有 0、64426 → 你好、回车下半换行、123 打 0；缺 M 的 17 键照画、候选 {c[:3]}；没格子的面板 ⌫ 和回去都点得到"


@case("ST-173", base="B0-设置", mutates=True)
def st173(d):
    import_panel_layout(d, "uat-number-1.0", "UAT 数字", use=True)
    card = layout_card(d, "UAT 数字")
    check(card, "导入后列表里没有 UAT 数字")
    d.hold(card.c, 1000)
    time.sleep(1.0)
    d.tap_text("删除", scroll=False, after=1.5)
    check(d.wait_text("数字键盘正在用它，删掉后换回内置的", timeout=5, where="all", contains=True),
          f"删除确认没说数字键盘正在用：{d.screen().texts('all')[:10]}")
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(not d.screen().find(text="UAT 数字"), "删除后卡片还在")
    check(number_ones(d) == ["1"], "删掉后 123 的数字键盘不是自带的")
    return "确认框写数字键盘正在用它、换回内置的；删后 123 是自带的"




EXAMPLES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "web", "theme-maker", "examples", "layouts")


def push_example(d, name):
    """the layout maker's example web/theme-maker/examples/layouts/<name>.layout into 下载, as the page has it"""
    d.sh(f"rm -f /sdcard/Download/{name}*.layout")
    d.adb("push", os.path.join(EXAMPLES, f"{name}.layout"), f"/sdcard/Download/{name}.layout")
    d.sh(f"touch /sdcard/Download/{name}.layout")   # adb push keeps the old mtime: sorted out of the picker's first screen
    d.sh(f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{name}.layout")
    time.sleep(1)


def scene_keys(d):
    """the keyboard on screen: each key's scene id and its bounds"""
    return {n.key: n.b for n in d.need_keyboard().walk() if n.clickable and n.key}


def han(text):
    return any("一" <= c <= "鿿" for c in text or "")


def types_a_word(d, keys):
    """[keys] (centres) tapped on the test page under pinyin, then space: a candidate offered, the field's text"""
    for xy in keys:
        d.tap(xy, 0.8)
    offered = [c for c in d.candidates() if han(c)]
    check(offered, f"没有中文候选：{d.candidates()[:6]}")
    d.tap(d.keys(refresh=True)["space"], 1.0)
    text = d.field_text() or ""
    d.clear()
    return text


@case("ST-177", base="B0-设置", mutates=True, visual=True)
def st177(d):
    push_example(d, "k17")
    import_layout(d, "k17")
    check(d.wait_text("导入布局 17 键？", timeout=8, where="all"), f"没出导入确认：{d.screen().texts('all')[:10]}")
    check(d.screen().find(contains="拼音", where="all"), f"确认框没写能用在拼音：{d.screen().texts('all')[:16]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用在", timeout=6, where="all", contains=True), f"没问用在哪：{d.screen().texts('all')[:10]}")
    check(d.screen().find(text="双拼", where="all"), "「现在就用在」里没有双拼")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(layout_card(d, "17 键"), "导入后列表里没有 17 键")
    check(d.wait_text("用在：拼音", timeout=5, where="all"), f"卡片下没写「用在：拼音」：{d.screen().texts()[:20]}")
    d.step("拼音用 17 键：第二行 A SD FG HJK L")
    d.open_page("text")
    keys = scene_keys(d)
    check("hjk" in keys and "r2c4" not in keys and "r2c5" not in keys, f"键盘不是 17 键：{sorted(keys)[:30]}")
    y = (keys["hjk"][1] + keys["hjk"][3]) / 2
    row = sorted(k for k, b in keys.items() if b[1] < y < b[3])
    check(row == ["hjk", "r2c1", "r2c2", "r2c3", "r2c6"], f"第二行不是 A SD FG HJK L：{row}")
    d.shot("ime", "拼音用网页示例 17 键：H 和 JK 并成 HJK")
    centre = lambda b: ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)
    text = types_a_word(d, [centre(keys["hjk"]), centre(keys["r2c1"])])
    check(han(text), f"HJK A 空格没上屏汉字：{text!r}")
    return f"确认框能用在拼音、双拼；用在拼音；第二行 A SD FG HJK L；HJK A 空格上屏「{text}」"


@case("ST-178", base="B0-设置", mutates=True, visual=True)
def st178(d):
    push_example(d, "azerty")
    import_layout(d, "azerty")
    check(d.wait_text("导入布局 AZERTY？", timeout=8, where="all"), f"没出导入确认：{d.screen().texts('all')[:10]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用在", timeout=6, where="all", contains=True), f"导入后没问现在就用在哪：{d.screen().texts('all')[:10]}")
    for im in ("拼音", "双拼", "英文", "五笔", "仓颉", "自然码", "二笔", "五笔拼音"):
        check(d.screen().find(text=im, where="all"), f"现在就用在 里没有{im}")
    for im in ("拼音", "英文"):
        d.tap_text(im, where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    check(layout_card(d, "AZERTY"), "导入后列表里没有 AZERTY")
    check(d.wait_text("用在：拼音、英文", timeout=5, where="all"), f"卡片下没写「用在：拼音、英文」：{d.screen().texts()[:20]}")
    d.step("拼音：AZERTY 的三行")
    d.open_page("text")
    keys = scene_keys(d)
    def row_of(k):
        y = (keys[k][1] + keys[k][3]) / 2
        return [i for i, b in sorted(keys.items(), key=lambda kv: kv[1][0]) if b[1] < y < b[3]]
    check(row_of("a")[:10] == list("azertyuiop"), f"第一行不是 AZERTYUIOP：{row_of('a')}")
    check(row_of("q")[:10] == list("qsdfghjklm"), f"第二行不是 QSDFGHJKLM：{row_of('q')}")
    third = row_of("w")
    check(third[third.index("w"):third.index("w") + 7] == ["w", "x", "c", "v", "b", "n", "quote"], f"第三行不是 W X C V B N '：{third}")
    d.shot("ime", "拼音用网页示例 AZERTY")
    centre = lambda b: ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)
    text = types_a_word(d, [centre(keys["n"]), centre(keys["i"])])
    check(han(text), f"N I 空格没上屏汉字：{text!r}")
    d.step("英文：a z '")
    d.switch_im("英文")
    keys = scene_keys(d)
    for k in ("a", "z", "quote"):
        d.tap(centre(keys[k]), 0.8)
    typed = d.field_text() or ""
    d.clear()
    d.switch_im("拼音")
    check(typed.startswith("az'"), f"英文打出的不是 az'：{typed!r}")
    return f"能用在拼音、双拼、英文；三行是 AZERTYUIOP / QSDFGHJKLM / WXCVBN'；拼音 N I 上屏「{text}」；英文打出 {typed!r}"


@case("ST-179", base="B0-设置", mutates=True, visual=True)
def st179(d):
    push_example(d, "big-number")
    import_layout(d, "big-number")
    check(d.wait_text("导入布局 大按键数字键盘？", timeout=8, where="all"), f"没出导入确认：{d.screen().texts('all')[:10]}")
    s = d.screen()
    check(s.find(contains="能用在：数字键盘", where="all"), f"确认框没写能用在：数字键盘：{s.texts('all')[:16]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    check(d.wait_text("现在就用作数字键盘吗？", timeout=6, where="all"), f"没问现在就用作数字键盘：{d.screen().texts('all')[:10]}")
    d.tap_text("用", where="all", scroll=False, after=2.0)
    check(layout_card(d, "大按键数字键盘"), "导入后列表里没有 大按键数字键盘")
    check(d.wait_text("用在：数字键盘", timeout=5, where="all"), f"卡片下没写「用在：数字键盘」：{d.screen().texts()[:20]}")
    d.step("123：一行四个键，回车跨两行")
    d.open_page("text")
    d.tap(d.keys(refresh=True)["123"], 1.0)
    keys = scene_keys(d)
    check("=" not in keys and "," not in keys and "space" in keys, f"123 的数字键盘不是大按键的：{sorted(keys)}")
    y = (keys["1"][1] + keys["1"][3]) / 2
    first = [k for k, b in sorted(keys.items(), key=lambda kv: kv[1][0]) if b[1] < y < b[3]]
    check(first == ["1", "2", "3", "backspace"], f"第一行不是 1 2 3 ⌫：{first}")
    tall, one = keys["enter"][3] - keys["enter"][1], keys["1"][3] - keys["1"][1]
    check(tall > 1.8 * one, f"回车没跨两行：高 {tall}，1 键高 {one}")
    d.shot("ime", "123 用网页示例大按键数字键盘：一行四个，回车跨两行")
    centre = lambda b: ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)
    for k in ("1", "2", "backspace", "5"):
        d.tap(centre(keys[k]), 0.6)
    typed = d.field_text() or ""
    d.clear()
    check(typed == "15", f"1 2 ⌫ 5 打出的不是 15：{typed!r}")
    d.step("小数框、电话框都用它")
    d.open_page("decimal")
    keys = scene_keys(d)
    check("." in keys and "-" in keys and "=" not in keys and "space" in keys, f"小数框的数字键盘不是大按键的：{sorted(keys)}")
    d.open_page("tel")
    keys = scene_keys(d)
    # the big one: enter two rows tall
    check("enter" in keys and "1" in keys and keys["enter"][3] - keys["enter"][1] > 1.8 * (keys["1"][3] - keys["1"][1]),
          f"电话框的数字键盘不是大按键的：{sorted(keys)}")
    return "确认框写能用在：数字键盘；卡片写用在：数字键盘；123 一行四个、回车跨两行、1 2 ⌫ 5 打出 15；小数框、电话框都是它"


@case("ST-180", base="B0-设置", mutates=True)
def st180(d):
    push_layout(d, "uat-split-1.0")
    import_layout(d, "uat-split-1.0")
    check(d.wait_text("导入布局 UAT 分体？", timeout=8, where="all", contains=True), f"没出导入确认：{d.screen().texts('all')[:10]}")
    for told in ("注意：", "有 8 个键，不是 9 或 10 个，分不成左右两半，只能整行缩小"):
        check(d.wait_text(told, timeout=5, where="all", contains=True), f"确认框没写「{told}」：{d.screen().texts('all')[:16]}")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    skip_use(d)
    check(layout_card(d, "UAT 分体"), "导入后列表里没有 UAT 分体")
    return "确认框能导入，警告第一行分体时 8 个键整行缩小；导入后列表里有 UAT 分体"




def import_uat_names(d, use=True):
    """uat-names imported; 现在就用在 answered with 拼音 alone (or 先不用); the confirm dialog's texts returned"""
    push_layout(d, "uat-names")
    import_layout(d, "uat-names")
    d.wait_text("导入布局 UAT 键名？", timeout=8, where="all")
    told = d.screen().texts("all")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    if not use:
        skip_use(d)
        return told
    d.wait_text("现在就用在", timeout=6, where="all")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    return told


def slots_tabs(d):
    """the 按键字符和快捷键 page's keyboard cards, as they read"""
    slots_page(d)
    return [n.text for n in d.screen().app() if n.cls.endswith("RadioButton")]


@case("ST-185", base="B0-设置", mutates=True, visual=True)
def st185(d):
    import_uat_names(d)
    tabs = slots_tabs(d)
    check("UAT 键名" in tabs, f"按键字符和快捷键里没有「UAT 键名」：{tabs}")
    check(tabs.index("UAT 键名") < tabs.index("功能键"), f"「UAT 键名」不在功能键前面：{tabs}")
    slots_tab(d, "UAT 键名")
    d.shot("full", "按键字符和快捷键的 UAT 键名：WE 下写共用，HJK、哈 没有")
    we, hjk, ha = page_key(d, "WE"), page_key(d, "HJK"), page_key(d, "哈")
    check(we.desc.endswith("共用"), f"WE 没写共用：{we.desc!r}")
    check(not hjk.desc.endswith("共用") and not ha.desc.endswith("共用"), f"HJK、哈 写了共用：{hjk.desc!r} {ha.desc!r}")
    key_dialog(d, "WE")
    check(d.wait_text("和「18 键」共用：这里改了，那边的同名键也跟着变", timeout=5, where="all", contains=True), f"WE 的对话框没说和 18 键共用：{d.screen().texts('all')[:8]}")
    d.tap_text("取消", where="all", scroll=False, after=1.0)
    key_dialog(d, "哈")
    dialog_card(d, "长按菜单")
    s = d.screen()
    items = sorted(menu_items(s))
    check("哈哈" not in items and "嘿" not in items, f"哈 的长按菜单里有文件写的 哈哈、嘿：{items}")
    up = next((h.desc or h.text for h in dialog_heads(s) if head_name(h) == "上滑"), "")
    check("哈哈" not in up, f"哈 的上滑是文件写的 哈哈：{up!r}")
    d.shot("full", "哈 的对话框：没有文件里写的 哈哈、嘿")
    d.tap_text("取消", where="all", scroll=False, after=1.0)
    return f"卡片 {tabs}；WE 共用、对话框说和 18 键共用；哈 的长按 {items}，上滑「{up}」"


@case("ST-186", base="B0-设置", mutates=True)
def st186(d):
    import_uat_names(d, use=False)
    tabs = slots_tabs(d)
    check(len(tabs) == 10 and "UAT 键名" not in tabs, f"没用的布局却有卡片：{tabs}")
    card = layout_card(d, "UAT 键名")
    check(card, f"列表里没有 UAT 键名：{d.screen().texts()[:30]}")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    d.wait_text("「UAT 键名」用在", timeout=5, where="all")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    used = slots_tabs(d)
    check("UAT 键名" in used, f"用在拼音上后没有卡片：{used}")
    card = layout_card(d, "UAT 键名")
    d.tap(card.c, 1.0)
    d.tap_text("用在…", where="all", scroll=False, after=1.5)
    d.wait_text("「UAT 键名」用在", timeout=5, where="all")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    gone = slots_tabs(d)
    check("UAT 键名" not in gone, f"去掉拼音后卡片还在：{gone}")
    return f"没用 {len(tabs)} 张；用在拼音上多出 UAT 键名；去掉后 {len(gone)} 张"


@case("ST-188", base="B0-设置", mutates=True)
def st188(d):
    told = import_uat_names(d)
    warn = "长按和滑动请在 App 里设：2 个键上写的不起作用"
    check(any(warn in t for t in told), f"确认框没提醒写的长按、滑动不起作用：{told[:12]}")
    check(any("哈" in t and "直接打出" in t for t in told) or any(t == "哈" for t in told), f"确认框没列出直接打出的「哈」：{told[:12]}")
    d.open_page("text")
    d.clear()
    k = d.keys(refresh=True)
    we = k.get("we") or k.get("WE")
    if not we:
        raise Blocked(f"拼音的键盘上没有 WE：{sorted(k)[:24]}")
    d.swipe(we, (we[0], we[1] + 130), 150, after=0.8)
    text = d.field_text() or ""
    d.clear()
    check("我们" not in text, f"WE 下滑打出了布局里写的「我们」：{text!r}")
    return f"确认框提醒「{warn}」；WE 下滑没打出我们（{text!r}）"


case("ST-189", needs="manual:键盘布局网页新建、合并、保存，再导入 App 打字：电脑浏览器加设备，手工跑；"
     "网页一侧 web/theme-maker 的 layout-maker.test.mjs、layout-smoke.mjs 查")(lambda d: None)


case("ST-224", needs="manual:键盘布局网页加滑动列、保存，再导入 App 看列：电脑浏览器加设备，手工跑；"
     "网页一侧 web/theme-maker 的 layout-maker.test.mjs 查")(lambda d: None)


case("ST-190", needs="manual:键盘布局网页的保存检查、草稿找回、打开 .theme，主题制作网页打开 .layout：电脑浏览器上手工跑；"
     "web/theme-maker 的 layout-maker.test.mjs、layout-smoke.mjs、maker.test.mjs、panels-smoke.mjs 查")(lambda d: None)


case("ST-212", needs="manual:主题制作网页导入皮肤，存下的包导入手机：电脑浏览器加设备，手工跑；"
     "网页一侧 web/theme-maker 的 skin-import.test.mjs、maker.test.mjs、panels-smoke.mjs（headless Chrome）查")(lambda d: None)


case("ST-213", needs="manual:皮肤转出的包在 0.6.2 上导入：要装旧版（降级），设备上手工跑；"
     "网页转出的 min-app 由 web/theme-maker 的 skin-import.test.mjs 查")(lambda d: None)


# the page's own code, run by node as the pet panel would: idle and typing added, the pack saved as 导出 saves it
WEB_PET = r"""
const [repo, out, idle, typing] = process.argv.slice(1);
const fs = require('fs'), path = require('path'), vm = require('vm');
const src = path.join(repo, 'web', 'theme-maker', 'src');
for (const f of ['lib.js', 'form.js', 'maker.js']) vm.runInThisContext(fs.readFileSync(path.join(src, f), 'utf8'));
globalThis.YoumoPanels = [];
for (const f of fs.readdirSync(path.join(src, 'panels')).sort()) vm.runInThisContext(fs.readFileSync(path.join(src, 'panels', f), 'utf8'));
const E = require(path.join(repo, 'lib', 'keyboard-scene', 'build', 'youmo-engine', 'youmo-engine.js')).YoumoEngine;
const lim = JSON.parse(fs.readFileSync(path.join(repo, 'web', 'theme-maker', 'generated', 'youmo-format.json'), 'utf8')).limits.pet;
const L = globalThis.YoumoLib, M = globalThis.YoumoMaker, F = globalThis.YoumoForm;
const pet = globalThis.YoumoPanels.find((p) => p.id === 'pet').ops;
let d = M.fromBuiltin(E, 'nord');
d = { ...d, xml: M.withName(d.xml, 'uat-web-pet') };
d = pet.setSheet(d, E, L, lim, 'idle', 'idle.png', new Uint8Array(fs.readFileSync(idle)));
d = pet.setSheet(d, E, L, lim, 'typing', 'typing.png', new Uint8Array(fs.readFileSync(typing)));
d = pet.setState(d, 'typing', 'fps', '2');
const m = M.withMinApp(E, d);
fs.writeFileSync(out, M.save(L, m.doc).bytes);
console.log(m.version);
"""


@case("ST-215", base="B0-设置", mutates=True)
def st215(d):
    """the device's half: the page's pack imported, the pet moves; the panel's preview is pet.test.mjs's"""
    mn = script("19-motion-notices")
    repo = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
    if not os.path.exists(os.path.join(repo, "lib", "keyboard-scene", "build", "youmo-engine", "youmo-engine.js")):
        raise Blocked("网页的引擎没构建：./gradlew :lib:keyboard-scene:youmoEngine")
    tmp = tempfile.mkdtemp()
    try:
        sheets = []
        for state, (frames, _) in (("idle", (4, 4)), ("typing", (6, 2))):
            p = os.path.join(tmp, f"{state}.png")
            with open(p, "wb") as f:
                f.write(mn.pet_sheet(state, frames))
            sheets.append(p)
        out = os.path.join(tmp, "uat-web-pet.theme")
        r = subprocess.run(["node", "-e", WEB_PET, repo, out, *sheets], capture_output=True, text=True, timeout=120)
        if r.returncode:
            raise Blocked(f"node 做不出主题：{r.stderr[-300:]}")
        check(r.stdout.strip() == "0.6.3", f"网页存下的宠物主题 min-app 是 {r.stdout.strip()}，不是 0.6.3")
        mn.delete_themes(d)
        push_download(d, out, "uat-web-pet")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    mn.use_theme(d, "uat-web-pet")
    check(mn.pet_state(d) == "idle", f"网页做的宠物没出现：{mn.pet_state(d)}")
    d.type("q")
    check(mn.pet_state(d) == "typing", f"按字母宠物没动：{mn.pet_state(d)}")
    mn.delete_themes(d)


@case("ST-216", base="B0-设置", mutates=True)
def st216(d):
    import io
    from PIL import Image
    appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    mn = script("19-motion-notices")
    red, blue = (230, 0, 0), (0, 0, 230)
    apng = io.BytesIO()
    Image.new("RGB", (48, 48), red).save(apng, "PNG", save_all=True, append_images=[Image.new("RGB", (48, 48), blue)],
                                         duration=500, loop=0)
    with zipfile.ZipFile(mn.THEME_XML) as z:
        xml = z.read("theme.xml").decode()
    xml = re.sub(r'(<theme [^>]*name=")[^"]*"', r'\g<1>uat-apng"', xml, count=1)
    xml = re.sub(r"(<theme [^>]*>)", r'\1\n  <meta min-app="0.6.3"/>', xml, count=1)
    xml = xml.replace("</theme>", '  <icon name="backspace" src="icon-backspace.png"/>\n</theme>')
    p = os.path.join(tempfile.gettempdir(), f"uat-apng-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml)
        z.writestr("icon-backspace.png", apng.getvalue())
    mn.delete_themes(d)
    push_download(d, p, "uat-apng")
    os.remove(p)
    mn.use_theme(d, "uat-apng")
    first = (near(d, "bksp", red), near(d, "bksp", blue))
    d.shot("kb", "APNG 的退格图标：第一帧（红）")
    time.sleep(1.0)
    later = (near(d, "bksp", red), near(d, "bksp", blue))
    check(first[0] > 20 and first[1] < 5 and later[0] > 20 and later[1] < 5,
          f"退格键上不是 APNG 的第一帧、一直不动（红 {first[0]}、{later[0]}，蓝 {first[1]}、{later[1]}）")
    mn.delete_themes(d)
    return f"退格键红 {first[0]}、{later[0]}，蓝 {first[1]}、{later[1]}"


def scroll_list_edit(d, name):
    """the 滑动列 card's row [name] tapped: its editor up"""
    slots_tab(d, "滑动列")
    # 「数字键盘」 is also a tab above the card: the row, not the tab
    row = next((n for n in d.screen().app() if n.clickable and n.desc.startswith(name + ", ")), None)
    if row:
        d.tap(row.c, 1.5)
    else:
        d.tap_text(name, after=1.5)
    d.wait_text("确定", timeout=5, where="all")


def scroll_list_drop(d, items):
    """[items] deleted from the open 滑动列 editor, one by one"""
    for item in items:
        n = next((n for n in d.screen().app() if n.clickable and n.desc == item), None)
        if not n:
            raise Blocked(f"编辑框里没有 {item}")
        d.tap(n.c, 0.4)
        # a delete leaves the next item selected: tapping it then unselects it, 删除 greyed
        if not any(n.text == "删除" and n.enabled for n in d.screen().app()):
            d.tap(n.c, 0.4)
        d.tap_text("删除", scroll=False, after=0.4)


def scroll_list_add(d, text):
    """[text] (letters and . typed in English, anything else sent as a hardware key) added to the open
    滑动列 editor"""
    e = next((n for n in d.screen().app() if n.cls.endswith("EditText") and n.rid not in LABEL_RIDS and n.text in ("", "添加字符，空格分隔")), None)
    if not e:
        raise Blocked("编辑框里没有添加字符的框")
    d.tap(e.c, 0.8)
    d.need_keyboard()
    for _ in range(3):
        if "英文" in d.im_label():
            break
        d.press("globe", after=0.8)
        d._keys = None
    for ch in text:
        if ch.isalpha() or ch == ".":
            d.type(ch)
            continue
        # a hardware key, English passing it through as is (the soft keyboard turns to its 实体键盘 bar)
        d.sh(f"input text {shlex.quote(ch)}")
        time.sleep(0.5)
        s = d.screen()
        # the toolbar's button, or with no toolbar the small floating one (it has no description)
        bar = s.find(desc="显示屏幕键盘", where="ime") or next(
            (n for n in s.nodes if n.pkg.startswith("io.github.sraw.youmo") and n.cls == "View"
             and n.b[2] - n.b[0] < 200 and n.b[3] - n.b[1] < 200), None)
        if bar and not s.find(rid="keyboard_view", where="ime"):
            d.tap(bar.c, 0.8)
    add = d.screen().find(text="添加")
    if not add:
        raise Blocked("编辑框里没有「添加」")
    d.tap(add.c, 0.6)
    d.sh("input keyevent 4")   # the keyboard down: 确定 under it
    time.sleep(0.8)


@case("ST-220", base="B0-设置", mutates=True, visual=True)
def st220(d):
    p = script("04-panels")
    url = ["/", ".", ".com", ":", "-", "_", "?", "=", "&", "#", ".cn", ".net", ".org"]
    scroll_list_edit(d, "网址")
    scroll_list_drop(d, url[1:])
    scroll_list_add(d, ".io")
    d.shot("app", "网址那一类改成 / .io")
    dialog_ok(d)
    scroll_list_edit(d, "数字键盘")
    scroll_list_add(d, ";")
    dialog_ok(d)
    d.open_page("url")
    d.clear()
    p.key(d, "numbers")
    on_url = p.column_all(d)
    d.shot("kb", "网址框里数字键盘的列：/ .io")
    d.to_letters()   # the pad opened by 123 stays for the next field unless the keyboard hid between
    d.open_page("text")
    d.clear()
    p.key(d, "numbers")
    plain = p.column_all(d)
    d.open_page("tel")
    tel = p.column_all(d)
    d.shot("kb", "电话框的列：数字键盘那一类，最后是 ;")
    check(on_url == ["/", ".io"], f"网址框里的列是 {on_url}")
    check(plain == ["+", "-", "*", "/", "%", ",", ":", "(", ")", "#", ";"], f"普通框数字键盘的列是 {plain}")
    check(tel == plain, f"电话框的列是 {tel}，不是数字键盘那一类")
    return f"网址框 {on_url}；普通框 {plain}；电话框 {tel}"


@case("ST-221", base="B0-设置", mutates=True, visual=True)
def st221(d):
    p = script("04-panels")
    push_layout(d, "uat-qwerty-scroll")
    import_layout(d, "uat-qwerty-scroll")
    d.wait_text("导入布局 UAT 26 键滑动列？", timeout=8, where="all")
    # the confirm box lists author, version, licence and description; min-app only refuses an older build
    d.shot("app", "导入确认框：没有拒收（文件写着 min-app 0.6.3）")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    d.wait_text("现在就用在", timeout=6, where="all", contains=True)
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    d.open_page("text")
    d.clear()
    v = p.column_node(d)
    check(v.cls == "HorizontalScrollView", f"滑动列是 {v.cls}")
    first = p.column_texts(d)
    d.shot("kb", "26 键底排上面一条横的滑动列，一屏 6 项")
    every = p.column_all(d)
    check(len(every) > len(first), f"左右滑没有更多：{first} → {every}")
    p.column_tap(d, every[0])
    t = d.field_text() or ""
    check(t in ("，", ","), f"点「{every[0]}」打出「{t}」")
    k = d.keys(refresh=True)
    d.swipe(k["space"], (k["space"][0] - 200, k["space"][1]), 400, after=0.6)
    t2 = d.field_text() or ""
    check(t2 == t, f"空格上滑动后框里「{t2}」")
    d.open_page("url")
    url = p.column_all(d)
    check(url[:3] == ["/", ".", ".com"], f"网址框里的列是 {url}")
    d.open_page("tel")
    check(p.wait_board(d, "数字") == "数字", f"电话框是{p.board(d)}键盘")
    p.key(d, "back")
    check(p.wait_board(d, "字母") == "字母", f"电话框返回后是{p.board(d)}")
    tel = p.column_all(d)
    d.shot("kb", "电话框里点返回到 26 键：列是它自己的九键那一类，和普通框一样")
    check(tel == every, f"电话框 26 键上的列是 {tel}，普通框是 {every}")
    return f"确认框照常；列 {every}，点打出「{t}」；网址 {url[:4]}…；电话 {tel}"


# the enhanced voice pack's imports, through the 资源包 page (uat.py --voice-fun imports it by the debug provider)
FUN_PACK = "manual:要在资源包页里手动导入增强语音包（youmo-voice-enhanced）看界面；"
case("ST-230", needs=FUN_PACK + "基础换增强，看确认框、卡片、语音输入页的语音包、许可证")(lambda d: None)
case("ST-231", needs=FUN_PACK + "增强换回基础")(lambda d: None)
case("ST-232", needs="release:要 0.6.x 的正式包导入增强语音包")(lambda d: None)
case("ST-233", needs="manual:导入 format 1 的基础语音包，看当作基础语音装上")(lambda d: None)
case("ST-234", needs="manual:装着基础语音包 v4，导入 0.6.x 发布的基础语音包 v2，看替换确认")(lambda d: None)
case("ST-235", needs=FUN_PACK + "导入中途 force-stop")(lambda d: None)
case("ST-236", needs=FUN_PACK + "占满空间后导入")(lambda d: None)
case("ST-246", needs=FUN_PACK + "内存不到 6 GB 的 AVD 上导入，看拒收")(lambda d: None)
case("ST-249", needs="manual:要宠物站在键盘上面的主题（先跑 MN-34，uat-pet-above.theme 留在下载里），在按键字符和快捷键的宠物卡片上手工设轻点、全部恢复默认、↶")(lambda d: None)
case("ST-247", needs="manual:主题制作网页；在电脑浏览器上手工看宠物面板「站在键盘上面」的三行（存盘规则由 pet.test.mjs 查）")(lambda d: None)


@case("ST-267", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页",
      covers="ST-05")
def st267(d):
    with tempfile.TemporaryDirectory() as tmp:
        def pack(name, bad=None):
            p = os.path.join(tmp, name)
            with zipfile.ZipFile(p, "w") as z:
                for n in sorted(os.listdir(SOUNDS_ICONS)):
                    if n == "theme.xml" or n.endswith((".svg", ".wav", ".ogg")) or n == "backspace.mp3":
                        z.write(os.path.join(SOUNDS_ICONS, "bad", bad) if bad and n == "backspace.svg" else os.path.join(SOUNDS_ICONS, n), n)
            return p
        d.themes_page()
        title, refused = d.import_theme(pack("uat-bad.theme", "no-fill.svg"))
        check(not title and "backspace" in refused, f"坏图标的主题：「{title}」「{refused}」")
        title, _ = d.import_theme(pack("uat-good.theme"))
    check(title == "导入主题 uat-sounds-icons？", f"确认框「{title}」")
    d._tap_node("theme-sheet-ok")
    own = "user:uat-sounds-icons"
    d._await(f"theme-{own}", "导入的主题")
    check(sum(c.startswith("user:") for c in d.theme_cards()) == 1, f"主题 {d.theme_cards()}")
    time.sleep(2)
    d._tap_node(f"theme-{own}")
    time.sleep(1)
    d.leave_themes()
    d._await("keyboard", "键盘", 10)
    time.sleep(1)
    im = d.shot().convert("RGB")
    # the star on the space key, a red circle no other theme has
    reds = sum(1 for r, g, b in im.crop((0, im.height * 3 // 4, im.width, im.height)).getdata() if r > g + 50 and r > b + 50)
    check(reds > 10, f"空格上没有星（{reds} 个红点）")
    d.themes_page()
    d.delete_theme(own)
    check(own not in d.theme_cards(), "删掉后还在列表里")
    return f"坏的：「{refused}」；好的画出来了（{reds} 个红点），删掉了"


@case("ST-741", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页", covers="ST-83")
def st741(d):
    own = "user:uat-two"

    def chip():
        """what the card's 浅/深 says"""
        return d._node(f"theme-version-{own}")["text"]

    def keyboard_dark(shot):
        d.leave_themes()
        d._await("keyboard", "键盘", 10)
        time.sleep(1)
        im = d.shot("full", shot).convert("L")
        im = im.crop((0, im.height * 3 // 4, im.width, im.height)).resize((1, 1))
        d.themes_page()
        return im.getpixel((0, 0)) < 110

    with tempfile.TemporaryDirectory() as tmp:
        xml = open(os.path.join(SOUNDS_ICONS, "../../../web/theme-maker/examples/gradient/theme.xml"), encoding="utf-8").read()
        p = os.path.join(tmp, "uat-two.theme")
        with zipfile.ZipFile(p, "w") as z:
            z.writestr("theme.xml", xml.replace('name="晚霞"', 'name="uat-two"'))
        d.switch("follow-dark", False)
        try:
            d.themes_page()
            d.import_theme(p)
            d._tap_node("theme-sheet-ok")
            d._await(f"theme-{own}", "导入的主题")
            time.sleep(2)
            check(chip() == "浅", f"系统浅色时卡片先显示「{chip()}」")
            d._tap_node(f"theme-version-{own}")
            d._tap_node(f"theme-{own}")
            time.sleep(1)
            check(chip() == "深", f"点成深再选，卡片变回「{chip()}」")
            d.shot("full", "选了深色版的卡片")
            check(keyboard_dark("系统浅色时的深色版键盘"), "跟随关着，选了深色版，键盘不是深色")
            d.switch("follow-dark", True)
            d.themes_page()
            d._tap_node(f"theme-{own}")
            time.sleep(1)
            check(chip() == "浅", f"打开跟随再选，卡片是「{chip()}」")
            check(not keyboard_dark("打开跟随后系统浅色时的键盘"), "打开跟随后系统浅色，键盘还是深色")
            d.look(dark="on")
            # the page reads the mode as it opens
            d._back_home()
            d.themes_page()
            d.shot("full", "应用转成深色模式后，跟随的主题")
            check(chip() == "深", f"应用转成深色模式后，跟随的主题卡片是「{chip()}」")
        finally:
            d.look(dark="system")
            d._back_home()
            d.themes_page()
            d.delete_theme(own)
            d.switch("follow-dark", True)
    return "跟随关着选深色版：卡片停在深、键盘是深色；打开跟随再选：跟着系统"


@case("ST-281", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页")
def st281(d):
    nord = open(os.path.join(SOUNDS_ICONS, "theme.xml"), encoding="utf-8").read()
    with tempfile.TemporaryDirectory() as tmp:
        def made(name, entries):
            p = os.path.join(tmp, name)
            with zipfile.ZipFile(p, "w", zipfile.ZIP_DEFLATED) as z:
                for n, data in entries:
                    z.writestr(n, data)
            return p
        font = nord.replace('name="uat-sounds-icons"', 'name="uat-evil-font"').replace(
            "<style ", '<font name="hand" src="hand.ttf"/>\n  <style ', 1).replace('font="system"', 'font="hand"', 1)
        files = [(n, open(os.path.join(SOUNDS_ICONS, n), "rb").read()) for n in sorted(os.listdir(SOUNDS_ICONS))
                 if n != "theme.xml" and os.path.isfile(os.path.join(SOUNDS_ICONS, n)) and not n.endswith(".md")]
        # each refused for its own fault, by the words that name it
        evil = [
            ("路径", "损坏", made("uat-evil-path.theme", [("theme.xml", nord), ("../../evil.txt", "x")] + files)),
            ("字体", "hand.ttf", made("uat-evil-font.theme", [("theme.xml", font), ("hand.ttf", os.urandom(4096))] + files)),
            ("炸弹", "超过", made("uat-evil-bomb.theme", [("theme.xml", nord), ("zero.png", b"\0" * (300 << 20))] + files)),
            ("不是主题", "theme.xml", made("uat-evil-name.theme", [("readme.txt", "x")])),
        ]
        d.themes_page()
        said = []
        for what, why, f in evil:
            title, refused = d.import_theme(f)
            check(not title and why in refused, f"{what}：「{title}」「{refused}」")
            said.append(f"{what}「{refused}」")
        check(not any(c.startswith("user:") for c in d.theme_cards()), f"列表里多了 {d.theme_cards()}")
        d.leave_themes()
        d._await("keyboard", "键盘", 10)
    return "；".join(said)


@case("ST-275", platforms="harmony", needs="harmony:鸿蒙的开源软件许可页")
def st275(d):
    def texts():
        return [t for t in _layout_texts(d.hdc.layout()) if t]

    def swipe():
        d.hdc.sh("uitest uiInput swipe 600 2000 600 900 2000")
        time.sleep(0.6)

    d._home()
    d.settings_page("about")
    d._scroll_to("about-licenses")
    d._tap_node("about-licenses")
    d._await("licenses", "开源软件许可页", 10)
    # credits.json's line, whose end says what this version made of it
    head = "拆字数据：开放词典《汉语拆字字典》kfcd/chaizi"
    chaizi = ""
    seen, opened = [], False
    for _ in range(40):
        seen += (now := texts())
        chaizi = next((t for t in now if t.startswith(head)), chaizi)
        if chaizi in now and not opened:
            d._click(*_middle(_layout_text(d.hdc.layout(), chaizi)["bounds"]))
            d._await("licence-text", "许可全文", 10)
            text = " ".join(texts())
            check("Creative Commons" in text and "CC-BY-3.0" in text, f"拆字数据的许可：{text[:200]}")
            d.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)
            check(chaizi in texts(), "返回后不在列表原来的位置")
            opened = True
        if "Rust 标准库" in now:
            break
        swipe()
    missing = [w for w in ("emoji-test.txt", "cnchar", "Make Me a Hanzi", "microsoft/onnxruntime:", "napi-ohos:", "Rust 标准库")
               if not any(w in t for t in seen)]
    check(opened and not missing, f"没有列出 {missing or head}")
    return f"列表到底，共 {len(set(seen))} 行字；拆字数据的许可全文打得开"


def _in_disabled(node, id, off=False):
    """whether the layout's node of id, or one it is in, is disabled"""
    a = node.get("attributes", {})
    off = off or a.get("enabled") == "false"
    if a.get("id") == id:
        return off
    return any(_in_disabled(n, id, off) for n in node.get("children", []))


def _harmony_setting(d, key):
    """the app's 设置 page scrolled to settings-<key>: its attributes and the texts of its row"""
    d._back_home()
    d._open_settings(key)
    # not only in the layout: a row just over the bottom edge has its middle under the gesture bar, which takes the tap
    d._scroll_to(f"settings-{key}")
    from uat import _layout_nodes
    layout = d.hdc.layout()
    node = _layout_nodes(layout, f"settings-{key}").get(f"settings-{key}")
    if not node:
        raise Blocked(f"鸿蒙的设置页上没有 settings-{key}")
    # a row greyed out is so as a whole: the switch in it still says it is enabled itself
    if _in_disabled(layout, f"settings-{key}"):
        node = dict(node, enabled="false")
    return node, " ".join(t for t in _layout_texts(layout) if t)


@case("ST-336", platforms="harmony", needs="harmony:鸿蒙关于页的隐私政策")
def st336(d):
    def bundles(node):
        out, stack = set(), [node]
        while stack:
            n = stack.pop()
            if b := n.get("attributes", {}).get("bundleName"):
                out.add(b)
            stack += n.get("children", [])
        return out

    d._home()
    d.settings_page("about")
    d._await("about-privacy", "关于页的隐私政策", 10)
    d._scroll_to("about-privacy")
    d._tap_node("about-privacy")
    end, other = time.time() + 15, set()
    while time.time() < end:
        layout = d.hdc.layout()
        if not d._node("about-privacy", layout) and (other := bundles(layout) - {HARMONY_BUNDLE}):
            break
        time.sleep(1)
    check(other, "点隐私政策没有打开别的应用")
    # the browser goes back through its own pages first: GitHub's adds entries as it loads
    after = []
    for _ in range(12):
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(1.5)
        layout = d.hdc.layout()
        if d._node("about-privacy", layout):
            break
        after.append(sorted(bundles(layout)))
    check(d._node("about-privacy"), f"返回没有回到关于页：每次返回后在前面的是 {after}")
    return f"打开了 {sorted(other)}，返回回到关于页"


@case("ST-310", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的设置页")
def st310(d):
    d.type("nihao")
    d.pick("你好")
    after = d.cands(timeout=4)
    check(after, "打完「你好」没有联想")
    d.switch("engine/Prediction", False)
    d.clear()
    d.type("nihao")
    d.pick("你好")
    off = d.cands(timeout=2)
    d.switch("engine/Prediction", True)
    check(not off, f"关掉联想后还有 {off[:4]}")
    d.clear()
    d.type("zg")
    on = d.cands()
    d.press("bksp", 2)
    d.switch("engine/Abbreviations", False)
    d.type("zg")
    plain = d.cands()
    d.press("bksp", 2)
    d.switch("engine/Abbreviations", True)
    check("中国" in on[:5] and "中国" not in plain, f"简拼开着 {on[:5]}，关掉 {plain[:5]}")
    return f"联想 {after[:3]}，关掉后没有；zg {on[:3]} → 关简拼 {plain[:3]}"


@case("ST-311", base="B0-双拼", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def st311(d):
    from uat import _layout_nodes
    d._back_home()
    d._open_settings("engine/Prediction")
    texts, ids = set(), set()
    for _ in range(16):
        layout = d.hdc.layout()
        texts |= {t for t in _layout_texts(layout) if t}
        ids |= set(_layout_nodes(layout, "settings-"))
        if "settings-fuzzy" in ids:
            break
        d.hdc.sh("uitest uiInput swipe 600 2000 600 1200 2000")
        time.sleep(0.6)
    check("通用输入" in texts, "通用输入页的标题不对")
    for title in ("所有输入法", "手写", "中文输入法", "拼音（全拼、双拼、九键）"):
        check(title in texts, f"通用输入页上没有「{title}」")
    for key in ("Prediction", "SpacePicksPrediction", "Emoji", "BuiltInPhrases", "ModelLevel", "CandidateReading",
                "LatinWords", "Chaizi", "Abbreviations"):
        check(f"settings-engine/{key}" in ids, f"设置页上没有 {key} 这一行")
    check("settings-corrections" in ids, "设置页上没有「纠错」这一行")
    # the level is whatever the emulator's processor makes it, not one the app picks
    tier = next((m.group(1) for t in texts for m in [re.search(r"本机：([低中高])）", t)] if m), None)
    check(tier is not None, "性能档位没写本机的档位")
    slips, texts = _harmony_setting(d, "engine/ShuangpinUnpairedSlips")
    check(slips.get("enabled") == "false" and "先在 通用输入 → 拼音 里关掉简拼才能开" in texts,
          f"简拼开着时「按偏到键中间也纠」{slips.get('enabled')}")
    d.back_to_field()
    d.switch("engine/Abbreviations", False)
    slips, _ = _harmony_setting(d, "engine/ShuangpinUnpairedSlips")
    d.back_to_field()
    d.switch("engine/Abbreviations", True)
    check(slips.get("enabled") == "true", f"关掉简拼后「按偏到键中间也纠」还是 {slips.get('enabled')}")
    return f"通用输入四节都在，性能档位写着本机：{tier}；按偏到键中间也纠跟着简拼开关"


@case("ST-582", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def st582(d):
    def even():
        return d._node("settings-engine/FuzzyEven")

    def tick():
        d._scroll_to("settings-fuzzy-IN_ING")
        d._tap_node("settings-fuzzy-IN_ING")
        time.sleep(0.8)
        # the row after the pairs
        d._scroll_to("settings-fuzzy-Z_ZH")
    d._back_home()
    d._open_settings("fuzzy")
    d._scroll_to("settings-fuzzy")
    d._tap_node("settings-fuzzy")
    d._scroll_to("settings-fuzzy-Z_ZH")
    check(even() is None, "一项都没勾就有「模糊音和精确的一起排」")
    tick()
    d._scroll_to("settings-engine/FuzzyEven")
    check(even().get("checked") == "false", "「模糊音和精确的一起排」默认不是关的")
    d._tap_node("settings-engine/FuzzyEven")
    time.sleep(0.8)
    tick()
    check(even() is None, "取消勾选后「模糊音和精确的一起排」还在")
    tick()
    d._scroll_to("settings-engine/FuzzyEven")
    check(even().get("checked") == "true", "再勾上时「模糊音和精确的一起排」没有记住")
    d.back_to_field()
    return "勾了模糊音才有，默认关，取消再勾上还记得"


@case("ST-312", mutates=True, platforms="harmony", needs="harmony:鸿蒙的大小与样式页")
def st312(d):
    def choose(id, name):
        d._scroll_to(id)
        d._tap_node(id)
        time.sleep(0.8)
        row = _layout_text(d.hdc.layout(), name)
        if not row:
            raise Blocked(f"「{id}」的列表里没有「{name}」")
        d._click(*_middle(row["bounds"]))
        time.sleep(0.8)

    d.app_page("size-style")
    time.sleep(1)
    first = [t for t in _layout_texts(d.hdc.layout()) if t]
    check(first.count("跟随主题") >= 3, f"新装时大小不都是跟随主题：{first}")
    check("候选栏最多显示几个词" in first and "自动" in first, f"候选栏最多显示几个词不在或不是自动：{first}")
    d._scroll_to("size-key_radius_choice")
    style = [t for t in _layout_texts(d.hdc.layout()) if t]
    style = style[style.index("按键边框"):] if "按键边框" in style else style
    check(style.count("跟随主题") == 4, f"新装时按键样式不都是跟随主题：{style}")
    d.app_page("size-style")
    time.sleep(1)
    choose("size-keyboard_height_level", "很高")
    choose("size-key_radius_choice", "大圆角")
    d.app_page("size-style")
    time.sleep(1)
    kept = [t for t in _layout_texts(d.hdc.layout()) if t]
    d._scroll_to("size-key_radius_choice")
    kept += [t for t in _layout_texts(d.hdc.layout()) if t]
    d.app_page("size-style")
    time.sleep(1)
    choose("size-keyboard_height_level", "跟随主题")
    choose("size-key_radius_choice", "跟随主题")
    d.back_to_field()
    check("很高" in kept and "大圆角" in kept, f"再打开时：{kept}")
    return "键盘高度很高、按键圆角大圆角存下了，再改回跟随主题"


@case("ST-313", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的学习备份页")
def st313(d):
    auto, texts = _harmony_setting(d, "auto-backup")
    check(auto.get("checked") == "true" and "每 7 个打字日存一份" in texts, f"新装时自动备份 {auto.get('checked')}：{texts}")
    d.app_page("kept-backups")
    time.sleep(1)
    before = [t for t in _layout_texts(d.hdc.layout()) if t]
    # the keyboard lists them at its next field
    d.back_to_field()
    d.app_page("kept-backups")
    time.sleep(1)
    layout = d.hdc.layout()
    after = [t for t in _layout_texts(layout) if t]
    revert = d._node("backups-revert", layout) or {}
    d.back_to_field()
    d.switch("auto-backup", False)
    off, _ = _harmony_setting(d, "auto-backup")
    d.back_to_field()
    d.switch("auto-backup", True)
    check(any("还没用键盘打过字" in t for t in before), f"开键盘前：{before}")
    check("还没有备份" in after and any(re.fullmatch(r".+ 更新", t) for t in after), f"开过键盘后：{after}")
    check(revert.get("enabled") == "false", f"没恢复过时「退回恢复前」enabled={revert.get('enabled')}")
    check(off.get("checked") == "false", f"关掉后自动备份 {off.get('checked')}")
    return "自动备份默认开、能关；开过键盘后学习备份页写着键盘列的时间和还没有备份，退回恢复前是灰的"


@case("ST-314", base="B0", mutates=False, platforms="harmony", needs="harmony:鸿蒙的基础词库页")
def st314(d):
    d.app_page("base-dictionaries")
    time.sleep(2)
    layout = d.hdc.layout()
    texts = [t for t in _layout_texts(layout) if t]
    check("内置词库" in texts and "常用词和近几年的新词，随应用更新 · 只读" in texts, f"没有内置词库那一行：{texts}")
    check(d._node("base-none", layout) is not None, f"新装时没写还没有并入过词库：{texts}")
    check(d._node("base-import", layout) is not None and "支持 .txt、.dict 和搜狗 .scel 文件" in texts, f"没有导入词库：{texts}")
    return "基础词库页列出内置词库、还没有并入过词库和导入词库"


def _harmony_tap_text(d, text, what):
    """the last node of text in the layout: a dialog's button comes after the page's link of the same words"""
    def last(node):
        found = None
        for n in node.get("children", []):
            found = last(n) or found
        a = node.get("attributes", {})
        return found or (a if a.get("text") == text and a.get("bounds") else None)
    end = time.time() + 5
    while not (node := last(d.hdc.layout())):
        if time.time() >= end:
            raise Blocked(f"鸿蒙的 App 上找不到「{text}」（{what}）")
        time.sleep(0.4)
    d._click(*_middle(node["bounds"]))
    time.sleep(0.8)


@case("ST-315", base="B0", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的英文词库页")
def st315(d):
    d.app_page("words-english")
    time.sleep(1)
    d._tap_node("english-add")
    d.fill("english-text", "youmo")
    d._tap_node("english-ok")
    d._tap_node("english-add")
    d.fill("english-text", "you mo")
    d._tap_node("english-ok")
    # the keyboard does both and lists the words at its next field
    d.back_to_field()
    d.app_page("words-english")
    time.sleep(1)
    layout = d.hdc.layout()
    listed = [t for t in _layout_texts(layout) if t]
    restore = d._node("english-restore-0", layout)
    d._tap_node("english-forget-0")
    _harmony_tap_text(d, "忘掉", "确认忘掉")
    d.back_to_field()
    d.app_page("words-english")
    time.sleep(1)
    after = [t for t in _layout_texts(d.hdc.layout()) if t]
    check("youmo" in listed and "不再自动改" in listed, f"加了 youmo 后：{listed}")
    check(any("「you mo」只能是字母" in t for t in listed), f"you mo 没说为什么没加：{listed}")
    # of a word added, not typed, it would leave nothing (Words.ets correctsAgain)
    check(restore is None, "加的词有「恢复自动改」")
    check("youmo" not in after and "还没有英文词" in after, f"忘掉后：{after}")
    return "英文词库加了 youmo（不再自动改），you mo 说只能是字母；忘掉后写还没有英文词"


@case("ST-316", base="B0-五笔", platforms="harmony", needs="harmony:鸿蒙的设置页")
def st316(d):
    d._back_home()
    d._set_methods(["engine-pinyin", "keyboard-us", "engine-wubi", "engine-stroke"])
    _, texts = _harmony_setting(d, "engine/Wubi/Hint")
    check(not any(t in texts for t in ("调频", "恢复码表顺序")), f"五笔一节：{texts}")
    d._scroll_to("settings-english-keyboard")
    titles = [t for t in _layout_texts(d.hdc.layout()) if t]
    check("笔画" not in titles, f"有笔画一节：{titles}")
    return "五笔一节没有调频、恢复码表顺序；没有笔画一节"


def _harmony_await_text(d, part, what, timeout=30):
    end = time.time() + timeout
    while True:
        texts = [t for t in _layout_texts(d.hdc.layout()) if t]
        if any(part in t for t in texts):
            return texts
        if time.time() >= end:
            raise Fail(f"{what}：{texts}")
        time.sleep(0.5)


@case("ST-317", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙导入词库时问并入哪个词库")
def st317(d):
    from uat import HARMONY_DOWNLOAD
    name = "uat-并入测试"
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, f"{name}.txt")
        with open(local, "w", encoding="utf-8") as f:
            f.write("鑫垚淼焱\txin yao miao yan\t100\n犇骉羴\tben biao shan\t90\n龘靐齉\tda bing nang\t80\n")
        d.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}.txt")
    try:
        d.app_page("word-files")
        d._tap_node("word-files-import")
        d._choose(f"{name}.txt")
        asked = _harmony_await_text(d, "并入哪个词库？", "没问并入哪个词库")
        _harmony_tap_text(d, "并入基础词库（推荐）", "选基础词库")
        d.app_page("base-dictionaries")
        listed = _harmony_await_text(d, name, "基础词库里没列出并入的词库")
        d.app_page("word-files")
        d._tap_node("word-files-import")
        d._choose(f"{name}.txt")
        clash = _harmony_await_text(d, "改为并入用户词库吗", "重名时没问改为并入用户词库")
        _harmony_tap_text(d, "取消", "不并入")
    finally:
        d.hdc.sh(f"rm -f '{HARMONY_DOWNLOAD}/{name}.txt'")
    check(any("基础词库（推荐）" in t and "用户词库：" in t for t in asked), f"并入哪个词库：{asked}")
    check("已开启 · 3 个词" in listed, f"基础词库页：{listed}")
    check(any(f"基础词库里已有名为「{name}」的词库。改为并入用户词库吗？" in t for t in clash), f"重名时：{clash}")
    return "导入和导出词库导入 .txt 时问并入哪个词库，并入基础词库后列出 3 个词；同名再导入问改为并入用户词库"


def _swipes_page(d):
    d.app_page("key-swipes")
    _harmony_await_text(d, "按键字符和快捷键", "没进按键字符和快捷键页")


def _swipes_reach(d, id, up=False):
    """the node of id scrolled into the page's (or the form's) scroll: they are longer than the screen, and after a fill
    the keyboard covers the screen's lower half, where a swipe would slide a key; the layout still has nodes under it,
    the scroll's bounds end where the keyboard begins; what is scrolled off its top is in no layout: up: id is there"""
    for _ in range(12):
        layout = d.hdc.layout()
        node = _layout_nodes(layout, id).get(id)
        # the id alone: swipes-scroll-<list> are the scroll lists' rows
        box = next((a["bounds"] for k, a in _layout_nodes(layout, "swipes-scroll").items() if k == "swipes-scroll"),
                   "[0,150][0,2400]")
        top, bottom = (int(v) for v in re.findall(r"-?\d+", box)[1::2])
        y = _middle(node["bounds"])[1] if node else top if up else bottom
        if node and top < y < bottom - 60:
            return node
        a, b = (bottom - 60, top + 60) if y >= bottom - 60 else (top + 60, bottom - 60)
        span = min(b - a, 900) if b > a else max(b - a, -900)
        d.hdc.sh(f"uitest uiInput swipe 600 {a} 600 {a + span} 1500")
        time.sleep(0.6)
    raise Blocked(f"鸿蒙的 App 页上找不到 {id}")


def _swipes_tap(d, id):
    d._click(*_middle(_swipes_reach(d, id)["bounds"]))
    time.sleep(0.6)


def _swipes_fill(d, id, text):
    _swipes_reach(d, id)
    d.fill(id, text)


def _swipes_said(d, key):
    """what the key's dialog says of it (its cards' summaries): the key on the page is drawn, not written"""
    _swipes_tap(d, f"swipes-key-{key}")
    texts = [t for t in _layout_texts(d.hdc.layout()) if t]
    d._tap_node("swipes-key-cancel")
    time.sleep(0.6)
    return " ".join(texts)


def _swipes_up_text(d, key, text):
    _swipes_tap(d, f"swipes-key-{key}")
    _swipes_tap(d, "swipes-card-up")
    _swipes_tap(d, "swipes-up-text")
    _swipes_fill(d, "swipes-up-text-field", text)
    d._tap_node("swipes-key-ok")


@case("ST-318", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st318(d):
    _swipes_page(d)
    _swipes_up_text(d, "full/q", "uat")
    _harmony_await_text(d, "已修改", "改了没提示已修改")
    after = _swipes_said(d, "full/q")
    d.back_to_field()
    d.slide("q", 0, -1.5)
    typed = d.field_text()
    d.clear()
    _swipes_page(d)
    d._tap_node("swipes-undo")
    d.back_to_field()
    d.slide("q", 0, -1.5)
    undone = d.field_text()
    check("uat" in after, f"改后 q：{after}")
    check(typed == "uat", f"改后 q 上滑打出「{typed}」")
    check(undone == "1", f"撤销后 q 上滑打出「{undone}」")
    return f"q 上滑改成文字后打出「{typed}」，撤销后「{undone}」"


@case("ST-319", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st319(d):
    _swipes_page(d)
    d._tap_node("swipes-flip-all")
    d.back_to_field()
    d.slide("e", 0, 1.5)
    flipped, left = d.field_text(), d.preedit()
    d.clear()
    _swipes_page(d)
    d._tap_node("swipes-multi")
    _swipes_tap(d, "swipes-key-full/e")
    picked = _harmony_await_text(d, "已选 1 个", "多选点了 e 没写已选 1 个")
    d._tap_node("swipes-set-empty")
    _harmony_tap_text(d, "全部", "设为空选全部")
    d._tap_node("swipes-done")
    d._tap_node("swipes-presets")
    _harmony_tap_text(d, "上滑长按首选，下滑快捷键", "选预设")
    _harmony_tap_text(d, "确定", "确认预设")
    time.sleep(1)
    texts = [t for t in _layout_texts(d.hdc.layout()) if t]
    check(flipped == "3", f"翻转后 e 下滑打出「{flipped}」，拼音行「{left}」")
    check(any("已选 1 个" in t for t in picked), f"多选：{picked}")
    check(not any(t.startswith("改过") for t in texts), f"预设后还有改过的键：{texts}")
    return f"翻转后 e 下滑「{flipped}」，多选设为空，预设后全部回到默认"


@case("ST-320", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st320(d):
    _swipes_page(d)
    _swipes_tap(d, "swipes-key-full/q")
    _swipes_fill(d, "swipes-add-field", "★")
    _swipes_tap(d, "swipes-add")
    # added, it is selected
    _swipes_tap(d, "swipes-make-first")
    # the add field, reached for the fill, has scrolled the card's head off the top
    _swipes_reach(d, "swipes-card-press", up=True)
    summary = _harmony_await_text(d, "首选 ★", "设为首选后长按菜单没写首选 ★")
    d._tap_node("swipes-key-ok")
    time.sleep(1)
    # the keyboard reads key_lists: q's swipe up types its first
    d.back_to_field()
    d.slide("q", 0, -1.5)
    typed = d.field_text()
    d.clear()
    _swipes_page(d)
    # the key is drawn, not written: what it says is in its node
    said = lambda: _swipes_said(d, "full/q")
    marked = said()
    d._tap_node("swipes-reset-all")
    asked = _harmony_await_text(d, "恢复为内置默认值", "全部恢复默认没问")
    _harmony_tap_text(d, "确定", "确认全部恢复默认")
    time.sleep(1)
    reset = said()
    check(any("首选 ★ · 共" in t for t in summary), f"长按菜单：{summary}")
    check("首选 ★" in marked, f"确定后 q：{marked}")
    check(typed == "★", f"键盘上 q 上滑打出「{typed}」")
    check(any("将所有按键的长按字符和滑动列恢复为内置默认值？" in t for t in asked), f"全部恢复默认：{asked}")
    check("★" not in reset, f"恢复后 q：{reset}")
    return "q 的长按加 ★ 设为首选，键上写 ★、键盘上滑打出 ★；全部恢复默认后没了"


@case("ST-321", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st321(d):
    _swipes_page(d)
    d._tap_node("swipes-tab-scroll")
    _swipes_tap(d, "swipes-scroll-number")
    before = _harmony_await_text(d, "共 ", "滑动列编辑页没写共几项")
    _swipes_fill(d, "swipes-add-field", "§")
    _swipes_tap(d, "swipes-add")
    _swipes_tap(d, "swipes-add-command")
    _swipes_tap(d, "swipes-command-copy")
    added = _harmony_await_text(d, "复制", "加命令后没列出复制")
    d._tap_node("swipes-scroll-ok")
    time.sleep(1)
    row = [t for t in _layout_texts(d.hdc.layout()) if t]
    undo = d._node("swipes-undo")
    # the keyboard reads scroll_lists: the number pad's column has § and 复制 last
    d.back_to_field()
    keys = [n for n in _layout_nodes(d.hdc.layout(), "side-")]
    d.press("numbers", after=1)
    d._keys = None
    shown = [n for n in _layout_nodes(d.hdc.layout(), "side-")]
    # the column shows a few at a time: dragged to its end
    first = d._node("side-+")
    if first:
        x1, y1, x2, y2 = map(int, re.findall(r"\d+", first["bounds"]))
        for _ in range(3):
            # from inside the column's last cell in view: its bottom edge is outside the list
            d.hdc.sh(f"uitest uiInput swipe {(x1 + x2) // 2} {y1 + 7 * (y2 - y1) // 2} {(x1 + x2) // 2} {(y1 + y2) // 2} 1500")
            time.sleep(0.6)
    dragged = list(_layout_nodes(d.hdc.layout(), "side-"))
    side = d._node("side-§")
    if side:
        d._tap_node("side-§")
    typed = d.field_text()
    copy = d._node("side-复制")
    d.clear()
    _swipes_page(d)
    d._tap_node("swipes-tab-scroll")
    _swipes_tap(d, "swipes-scroll-number")
    # the editor's buttons are in its title row, over the page's scroll: tapped where they are
    d._tap_node("swipes-scroll-reset")
    time.sleep(1)
    _swipes_tap(d, "swipes-scroll-number")
    reset = _harmony_await_text(d, "共 ", "恢复默认后再进编辑页没写共几项")
    d._tap_node("swipes-scroll-cancel")
    count = lambda texts: next((int(t[2:-2]) for t in texts if t.startswith("共 ") and t.endswith(" 项")), -1)
    check(count(added) == count(before) + 2, f"加之前 {before}，加之后 {added}")
    check(any("数字键盘" in t for t in row), f"确定后页面：{row}")
    check(undo is not None and undo.get("enabled") == "false", f"改滑动列后撤销：{undo}")
    check(count(reset) == count(before), f"恢复默认后：{reset}")
    check(side is not None and copy is not None and typed == "§", f"键盘的数字列：§ {side}，复制 {copy}，点 § 打出「{typed}」；切数字前 {list(keys)}，切后 {list(shown)}，拖后 {dragged}")
    return f"数字键盘一列加 § 和复制（{count(before)} → {count(added)} 项），键盘上点 § 打出 §，恢复默认"


@case("ST-322", base="B0", mutates=False, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st322(d):
    _swipes_page(d)
    _swipes_tap(d, "swipes-key-full/q")
    opened = d.hdc.layout()
    folded = [i for i in ("swipes-add-field", "swipes-up-text") if _layout_nodes(opened, i).get(i)]
    _swipes_tap(d, "swipes-card-up")
    # 换 beside the command's choice, within the card: no further right than the card's head
    change = _swipes_reach(d, "swipes-up-change")
    head = _layout_nodes(d.hdc.layout(), "swipes-card-up").get("swipes-card-up")
    right = lambda n: int(re.findall(r"-?\d+", n["bounds"])[2])
    inside = head is not None and right(change) <= right(head)
    edges = f"换 {change['bounds']}，上滑卡片的标题 {head and head['bounds']}"
    _swipes_tap(d, "swipes-up-text")
    _swipes_fill(d, "swipes-up-text-field", "$year年$yaer")
    _swipes_tap(d, "swipes-up-variables")
    year = time.localtime().tm_year
    said = _harmony_await_text(d, "现在打出", "勾使用变量后没写现在打出")
    # ticked first, then changed: the preview follows the text
    # inputText puts its text at the end of what is there: 「yaer」 taken off first, the cursor being after it
    d.hdc.sh("; ".join(["uitest uiInput keyEvent 2055"] * 4))
    _swipes_fill(d, "swipes-up-text-field", "month")
    time.sleep(0.8)
    changed = [t for t in _layout_texts(d.hdc.layout()) if t]
    switched = [i for i in ("swipes-add-field", "swipes-up-text") if _layout_nodes(d.hdc.layout(), i).get(i)]
    d._tap_node("swipes-key-cancel")
    time.sleep(0.6)
    d._tap_node("swipes-tab-scroll")
    _swipes_tap(d, "swipes-scroll-number")
    items = lambda layout: [_layout_nodes(layout, f"swipes-item-{i}").get(f"swipes-item-{i}") for i in range(3)]
    layout = d.hdc.layout()
    # the list's own, not the status bar's clock
    listed = lambda layout: [t for k, n in sorted(_layout_nodes(layout, "swipes-item-").items()) for t in [n.get("text", "")]]
    before = listed(layout)
    a, _, c = items(layout)
    (x1, y1), (x2, y2) = _middle(a["bounds"]), _middle(c["bounds"])
    d.hdc.sh(f"uitest uiInput drag {x1} {y1} {x2} {y2} 600")
    time.sleep(1)
    after = listed(d.hdc.layout())
    d._tap_node("swipes-scroll-cancel")
    check(folded == ["swipes-add-field"], f"打开时展开的：{folded}")
    check(switched == ["swipes-up-text"], f"点上滑后展开的：{switched}")
    check(inside, f"命令旁的换伸出卡片：{edges}")
    check(f"现在打出：{year}年" in said, f"变量预览：{said}")
    check("不认识 $yaer，会被去掉；要打出 $ 就写 $$" in said, f"变量问题：{said}")
    now = next((t for t in changed if t.startswith("现在打出")), "")
    check(re.fullmatch(rf"现在打出：{year}年\d+", now) and not any("不认识" in t for t in changed), f"$yaer 改成 $month 后：「{now}」，{[t for t in changed if '不认识' in t]}")
    check(len(before) == 10 and after == before[1:3] + before[:1] + before[3:], f"拖动前 {before}，拖动后 {after}")
    return f"对话框先只展开长按菜单；变量写「现在打出：{year}年」；滑动列第一项拖到第三项"


@case("ST-323", base="B0-笔画", mutates=False, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st323(d):
    _swipes_page(d)
    time.sleep(1)
    box = lambda n: tuple(map(int, re.findall(r"-?\d+", n["bounds"])))
    layout = d.hdc.layout()
    q, a = (_layout_nodes(layout, f"swipes-key-full/{k}").get(f"swipes-key-full/{k}") for k in "qa")
    texts = [t for t in _layout_texts(layout) if t]
    d._tap_node("swipes-tab-layout:stroke")
    time.sleep(1)
    strokes = [k for k in _layout_nodes(d.hdc.layout(), "swipes-key-") if not k.startswith("swipes-key-full/")]
    check(q is not None and a is not None, f"全键盘页没有 q 或 a 键：{texts}")
    (q1, _, q2, _), (a1, _, a2, _) = box(q), box(a)
    width = q2 - q1
    check(a1 - q1 > width * 0.3 and abs((a2 - a1) - width) <= width * 0.15, f"q {box(q)}，a {box(a)}")
    check("q" not in texts, f"键还是文字：{texts}")
    check(any("笔画" in t for t in texts), f"没有笔画标签卡：{texts}")
    check(len(strokes) >= 5, f"笔画页的键：{strokes}")
    return f"q {box(q)}、a {box(a)} 按键位排；笔画页 {len(strokes)} 个键"


@case("ST-324", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st324(d):
    # a 显示为 is drawn whole or not at all (named): too wide for a phone's j it steps down, as Android's does; a plain
    # long text is cut to 「现在…」 before it is drawn and fits (q's 「你好…」 too), said by neither
    _swipes_page(d)
    _swipes_tap(d, "swipes-key-full/j")
    _swipes_tap(d, "swipes-card-down")
    _swipes_tap(d, "swipes-down-text")
    _swipes_fill(d, "swipes-down-text-field", "现在怎么样了")
    _swipes_fill(d, "swipes-down-text-label", "现在怎么样了")
    told = ""
    end = time.time() + 30
    while not told:
        live = [t for t in _layout_texts(d.hdc.layout()) if t]
        # 「画不下，键上…」, or 「竖拿…，横拿…」 where the two differ
        told = next((t for t in live if t.startswith(("画不下", "竖拿"))), "")
        if not told and time.time() >= end:
            raise Fail(f"对话框里没实时说画不下：{live}")
        time.sleep(0.5)
    d._tap_node("swipes-key-ok")
    said = _harmony_await_text(d, "j 下滑：", "确定后页面没说画不下")
    note = next((t for t in said if t.startswith("j 下滑：")), "")
    d._tap_node("swipes-undo")
    time.sleep(1)
    after = [t for t in _layout_texts(d.hdc.layout()) if t]
    check(told and told in note, f"对话框说的：{told}；页面说的：{note}")
    check(not any(t.startswith("j 下滑：") for t in after), f"撤销后：{after}")
    return f"对话框：{told}；页面：{note}"


@case("ST-332", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的大小与样式页")
def st332(d):
    d.app_page("size-style")
    d._tap_node("size-code_row_style")
    _harmony_tap_text(d, "输入框里（实验性）", "编码行没有「输入框里」")
    asked = _harmony_await_text(d, "拼音带着下划线", "选输入框里没先说明")
    _harmony_tap_text(d, "确定", "说明框没有确定")
    time.sleep(1)
    node = d._node("size-code_row_style")
    shown = " ".join(t for t in _layout_texts(d.hdc.layout()) if t)
    check("输入框里（实验性）" in shown, f"选后：{shown}")
    return f"先说明（{next(t for t in asked if '拼音带着下划线' in t)[:20]}…），确定后编码行是输入框里；{node is not None}"


@case("ST-334", base="B0-五笔", mutates=True, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st334(d):
    d.settings(**{"engine/Wubi/KeyLabels": "Roots"})
    _swipes_page(d)
    _swipes_tap(d, "swipes-key-full/j")
    _swipes_tap(d, "swipes-card-down")
    _swipes_tap(d, "swipes-down-text")
    _swipes_fill(d, "swipes-down-text-field", "好")
    # the card's note is its last line, under the keyboard the fill brought up
    _swipes_reach(d, "swipes-down-fate")
    told = ""
    end = time.time() + 30
    while not told and time.time() < end:
        told = next((t for t in _layout_texts(d.hdc.layout()) if t and "字根" in t), "")
        time.sleep(0.5)
    d._tap_node("swipes-key-ok")
    _harmony_await_text(d, "已修改", "改了没提示已修改")
    # every letter's ways get a line under the roots, so j's is further down the page
    note = ""
    for _ in range(8):
        note = next((t for t in _layout_texts(d.hdc.layout()) if t and t.startswith("j 下滑：")), "")
        if note:
            break
        d.hdc.sh("uitest uiInput swipe 600 2000 600 1200 1500")
        time.sleep(0.6)
    check("字根占了位置，键上不显示（滑动照常有效）" in told, f"对话框说的：{told}")
    check("字根占了位置" in note and "画不下" not in note, f"页面说的：{note}")
    return f"对话框：{told}；页面：{note}"


@case("ST-333", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的剪贴板面板")
def st333(d):
    d.app_page("clipboard")
    d._scroll_to("clipboard-clipboard_clear_urls")
    on = d._node("clipboard-clipboard_clear_urls")
    texts = " ".join(t for t in _layout_texts(d.hdc.layout()) if t)
    d._tap_node("clipboard-clipboard_clear_urls")
    off = d._node("clipboard-clipboard_clear_urls")
    check(on is not None and on.get("checked") == "true", f"默认：{on}")
    check("ClearURLs" in texts, f"说明：{texts}")
    check(off is not None and off.get("checked") == "false", f"关掉后：{off}")
    return "去除链接中的跟踪参数默认开，点了关掉"


def _sounds_icons_theme(tmp):
    p = os.path.join(tmp, "uat-sounds-icons.theme")
    with zipfile.ZipFile(p, "w") as z:
        for n in sorted(os.listdir(SOUNDS_ICONS)):
            if n == "theme.xml" or n.endswith((".svg", ".wav", ".ogg")) or n == "backspace.mp3":
                z.write(os.path.join(SOUNDS_ICONS, n), n)
    return p


def _star_reds(d):
    """the red dots of the space key's star, which uat-sounds-icons alone draws"""
    d._await("keyboard", "键盘", 10)
    time.sleep(1)
    im = d.shot().convert("RGB")
    return sum(1 for r, g, b in im.crop((0, im.height * 3 // 4, im.width, im.height)).getdata() if r > g + 50 and r > b + 50)


def _harmony_log(d, what, timeout=15):
    end = time.time() + timeout
    while not (got := re.findall(what, d.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: '"))):
        if time.time() >= end:
            raise Fail(f"{timeout} s 日志里没有 {what}")
        time.sleep(0.3)
    return got[-1]


def _harmony_restart(d):
    d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
    d.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
    time.sleep(3)


@case("ST-330", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页")
def st330(d):
    d.hdc.sh("hilog -r")
    with tempfile.TemporaryDirectory() as tmp:
        d.themes_page()
        title, _ = d.import_theme(_sounds_icons_theme(tmp))
    check(title == "导入主题 uat-sounds-icons？", f"确认框「{title}」")
    d._tap_node("theme-sheet-ok")
    own = "user:uat-sounds-icons"
    d._await(f"theme-{own}", "导入的主题", 60)
    drawn, ms = _harmony_log(d, r"theme trial: (\d+) boards drawn in (\d+) ms")
    check(drawn == "58", f"试画了 {drawn} 次键盘")
    d.delete_theme(own)
    d.leave_themes()
    return f"导入前试画 {drawn} 次键盘，{ms} ms"


@case("ST-331", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页（UAT 包）")
def st331(d):
    own = "user:uat-sounds-icons"
    with tempfile.TemporaryDirectory() as tmp:
        d.themes_page()
        title, _ = d.import_theme(_sounds_icons_theme(tmp))
    check(title == "导入主题 uat-sounds-icons？", f"确认框「{title}」")
    d._tap_node("theme-sheet-ok")
    d._await(f"theme-{own}", "导入的主题", 60)
    d._tap_node(f"theme-{own}")
    time.sleep(1)
    d.leave_themes()
    chosen = _star_reds(d)
    check(chosen > 10, f"选用后空格上没有星（{chosen} 个红点）")
    # the hook starts the app anew; the keyboard the system starts again at once writes its own mark as it loads,
    # which would be over the hook's
    d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
    time.sleep(8)
    d.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat theme-ended --ps theme {own}")
    key = _harmony_log(d, r"youmo: uat: theme-ended (\S+)")
    check(key.startswith(own + "@"), f"记号写的是 {key}")
    _harmony_restart(d)
    said_first = [t for t in _layout_texts(d.hdc.layout()) if "上次显示时出错" in t]
    d._refocus()
    stopped = _star_reds(d)
    _harmony_restart(d)
    layout = d.hdc.layout()
    said = [t for t in _layout_texts(layout) if "上次显示时出错" in t]
    if said:
        d._click(*_middle(_layout_text(layout, "确定")["bounds"]))
        time.sleep(0.6)
    _harmony_restart(d)
    again = [t for t in _layout_texts(d.hdc.layout()) if "上次显示时出错" in t]
    d._refocus()
    after = _star_reds(d)
    d.themes_page()
    listed = own in d.theme_cards()
    d._tap_node(f"theme-{own}")
    time.sleep(1)
    d.leave_themes()
    back = _star_reds(d)
    d.themes_page()
    d.delete_theme(own)
    d.leave_themes()
    seen = f"（先说 {said_first}，记号后 {stopped} 红点，说 {said}，再说 {again}，之后 {after} 红点，列着 {listed}，再选 {back} 红点）"
    check(not said_first, f"键盘画之前 App 就说了{seen}")
    check(stopped < 3, f"留下记号后键盘仍画了它{seen}")
    # the dialog's text is in the layout twice
    check(set(said) == {"主题 uat-sounds-icons 上次显示时出错，已换回默认主题"}, f"App 说的不对{seen}")
    check(not again, f"又说了一次{seen}")
    check(after < 3, f"说过以后键盘画的是它{seen}")
    check(listed, f"主题页里没有它了{seen}")
    check(back > 10, f"再选它空格上没有星{seen}")
    return f"连着两次退出后用默认主题（{stopped} 个红点），App 说「{said[0]}」一次，再选它画出来了（{back} 个红点）"


@case("ST-325", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的网址和邮箱页")
def st325(d):
    d.app_page("addresses")
    page = _harmony_await_text(d, "邮箱后缀", "没进网址和邮箱页")
    d._tap_node("addresses-email")
    d.fill("addresses-field", "Company.COM")
    d._tap_node("addresses-add")
    added = [t for t in _layout_texts(d.hdc.layout()) if t]
    d.fill("addresses-field", "company.com")
    d._tap_node("addresses-add")
    again = [t for t in _layout_texts(d.hdc.layout()) if t]
    # the first Back may only put the keyboard away
    for _ in range(2):
        if d._node("addresses-remember"):
            break
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(0.8)
    back = [t for t in _layout_texts(d.hdc.layout()) if t]
    d._tap_node("addresses-remember")
    remember = d._node("addresses-remember")
    check(any("@qq.com" in t for t in page) and any(".com" in t for t in page) and "还没有" in page, f"网址和邮箱页：{page}")
    check("@company.com" in added, f"加了 Company.COM 后：{added}")
    check(any("已经有了" in t for t in again), f"再加 company.com：{again}")
    check(any(t.endswith("@company.com") for t in back), f"返回后：{back}")
    check(remember is not None and remember.get("checked") == "false", f"记住打过的邮箱地址：{remember}")
    return "邮箱后缀加了 company.com、重复的不加，记住打过的邮箱地址关掉"


@case("ST-339", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的网址和邮箱页")
def st339(d):
    def refused(row, typed):
        d._tap_node(row)
        d.fill("addresses-field", typed)
        d._tap_node("addresses-add")
        time.sleep(0.6)
        texts = [t for t in _layout_texts(d.hdc.layout()) if t]
        field = (d._node("addresses-field") or {}).get("text", "")
        for _ in range(2):
            if d._node("addresses-remember"):
                break
            d.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)
        return texts, field

    d.app_page("addresses")
    _harmony_await_text(d, "邮箱后缀", "没进网址和邮箱页")
    email, email_field = refused("addresses-email", "not a domain")
    url, url_field = refused("addresses-url", "a b")
    page = [t for t in _layout_texts(d.hdc.layout()) if t]
    for name, texts, field, typed in (("邮箱", email, email_field, "not a domain"), ("网址", url, url_field, "a b")):
        check(any("已经有了" in t for t in texts), f"{name}后缀填「{typed}」后没有红字：{texts}")
        check(not any("null" in t for t in texts), f"{name}后缀列表多了 null：{texts}")
        check(field == typed, f"{name}后缀框里的字：{field!r}")
    check(not any("null" in t for t in page), f"返回后：{page}")
    return "邮箱后缀「not a domain」、网址后缀「a b」都加不进去，红字提示，没有 @null"


@case("ST-326", base="B0", mutates=False, platforms="harmony", needs="harmony:鸿蒙按键字符和快捷键页")
def st326(d):
    _swipes_page(d)
    _swipes_tap(d, "swipes-tab-pet")
    card = _harmony_await_text(d, "宠物位置恢复默认", "宠物卡没出来")
    rows = [d._node(f"swipes-pet-{i}") for i in range(3)]
    _swipes_tap(d, "swipes-tab-full")
    _swipes_tap(d, "swipes-key-full/q")
    _swipes_tap(d, "swipes-card-up")
    _swipes_tap(d, "swipes-up-text")
    _swipes_tap(d, "swipes-up-variables")
    _swipes_tap(d, "swipes-up-variables-now-insert")
    listed = [t for t in _layout_texts(d.hdc.layout()) if t]
    _swipes_tap(d, "swipes-variable-year")
    year = time.localtime().tm_year
    said = _harmony_await_text(d, "现在打出", "插入变量后没写现在打出")
    d._tap_node("swipes-key-cancel")
    check(any("当前主题没有宠物" in t for t in card) and card.count("不做什么") == 3, f"宠物卡：{card}")
    check(all(r is not None and r.get("enabled") == "false" for r in rows), f"没有宠物时三行：{rows}")
    check("${year}" in listed and "两位年" in listed, f"插入变量：{listed}")
    check(f"现在打出：{year}" in said, f"插入 ${{year}} 后：{said}")
    return f"宠物卡三行不做什么（主题没有宠物，变淡）；插入变量 ${{year}} 打出 {year}"


@case("ST-327", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的声音与宠物设置")
def st327(d):
    node, texts = _harmony_setting(d, "key-sound-source")
    volume = d._node("settings-button-sound-volume")
    d.app_page("size-style")
    d._scroll_to("size-pet_above")
    d._tap_node("size-pet_above")
    pet = d._node("size-pet_above")
    check("跟随主题" in texts, f"按键音音色：{texts}")
    check(volume is not None, "没有按键音音量")
    check(pet is not None and pet.get("checked") == "false", f"宠物开关：{pet}")
    return "按键音音色跟随主题、按键音音量在；宠物可以站到键盘上面关掉"

@case("ST-335", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的声音与宠物设置")
def st335(d):
    from uat import _layout_text, _middle

    def choose(name):
        d._tap_node("settings-vibration_strength_level")
        time.sleep(0.8)
        row = _layout_text(d.hdc.layout(), name)
        if not row:
            raise Blocked(f"振动强度的列表里没有「{name}」")
        d._click(*_middle(row["bounds"]))
        time.sleep(1)
        # read again where the row is: the page may have scrolled as the choice was written
        return _harmony_setting(d, "vibration_strength_level")[1]
    _, before = _harmony_setting(d, "vibration_strength_level")
    strong = choose("强")
    d.back_to_field()
    d.type("a")
    typed = d.cands()
    _harmony_setting(d, "vibration_strength_level")
    choose("系统默认")
    check("振动强度 系统默认" in before, f"振动强度起初：{before}")
    check("振动强度 强" in strong, f"选强后：{strong}")
    check(len(typed) > 0, f"选强后打 a 没有候选：{typed}")
    return f"振动强度默认系统默认，选强后写强，a 照常有候选 {typed[:3]}"


@case("ST-736", base="B0-设置", mutates=True, platforms="android")
def st736(d):
    app = d.sh(f"pidof {PKG}").split()
    check(app, "App 没在运行")

    def asked(path, name, ext):
        """offered to be imported or not, and what the dialog says"""
        push_file(d, path, f"uat-736.{ext}")
        # a picker still running lists the recent files it had
        d.sh("am force-stop com.google.android.documentsui")
        import_theme(d, f"uat-736.{ext}", confirm=False)
        offer = d.wait(lambda s: s.find(contains="？", where="app") or s.find(contains="皮肤", where="app")
                       if not s.find(text="新增主题", where="app") else None, timeout=30, what=f"{name} 的确认框或提示")
        return "？" in offer.text, " ".join(d.screen().texts("all"))

    tmp = tempfile.mkdtemp()
    taken, refused = [], []
    try:
        for how in ("marked", "elsewhere", "count", "descriptor", "folder", "all", "encrypted"):
            d.step(f"防解包：{how}")
            path = os.path.join(tmp, "a.bds")
            spoiled_skin(path, how)
            offered, said = asked(path, how, "bds")
            d.shot("full", f"{how}")
            if how == "encrypted":
                check(not offered and "加密" in said, f"真加密的没有说明白：{said[:200]}")
                d.back(after=1.0)
                continue
            check(offered and "UAT 皮肤" in said, f"{how} 没有弹出导入确认框：{said[:200]}")
            d.tap_text("导入", where="all", scroll=False, after=3.0)
            appearance_tab(d, "主题")
            item = custom_item(d)
            check(item, f"{how} 导入后主题列表里没有它")
            taken.append(how)
            if how == "all":
                d.tap(item.c, 1.5)
                d.open_page("text")
                d.shot("kb", "防解包的皮肤选用后")
            delete_custom(d)
        for name, ext, data in bad_skins():
            d.step(f"坏文件：{name}")
            path = os.path.join(tmp, "b")
            with open(path, "wb") as f:
                f.write(data)
            offered, said = asked(path, name, ext)
            d.shot("full", name)
            refused.append(f"{name} {'能读的部分' if offered else '拒绝'}")
            d.back(after=1.0)
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
        d.sh("rm -f /sdcard/Download/uat-736.*")
    now = d.sh(f"pidof {PKG}").split()
    check(now == app, f"App 的进程换过：{app} → {now}")
    return f"导入了 {len(taken)} 种防解包的，真加密的拒绝；坏文件 {'、'.join(refused)}；App 没有退出过"


case("ST-290", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testToolbarPage")(lambda d: None)
case("ST-406", platforms="ios,harmony", needs="iosunit,manual:iOS 单测 ThemesTests.testAnEncryptedSogouSkinIsRefused；Rust youmo-themes 的 an_encrypted_sogou_skin；鸿蒙手工照做")(lambda d: None)
case("ST-407", platforms="ios", needs="iosunit:单测 AboutTests 的 testTheSourceIsTheTagsOfThisBuild")(lambda d: None)
case("ST-405", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 testAboutFilingNumber；单测 AboutTests")(lambda d: None)
case("ST-291", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testSoundAndSharedPages")(lambda d: None)
case("ST-292", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testLookPage")(lambda d: None)
case("ST-399", platforms="ios", needs="ios:SettingsPagesUITests 的 testSoundAndSharedPages；外观页看截图")(lambda d: None)
case("ST-293", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testAsciiFields")(lambda d: None)
case("ST-294", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 unit（ThemesTests）")(lambda d: None)
case("ST-295", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testSwipeKeysPage")(lambda d: None)
case("ST-296", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testAddressPage")(lambda d: None)
case("ST-340", platforms="ios", needs="manual:iOS 声音与振动、大小与样式的五行和键盘上的效果；行是不是 iOS 的设置见 SettingValuesTests")(lambda d: None)
case("ST-343", needs="manual:用一个运行不了 WebAssembly 引擎的旧浏览器打开主题制作页和布局制作页")(lambda d: None)


@case("ST-337", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的按键字符和快捷键页")
def st337(d):
    def choose_down(label):
        d._tap_node("swipes-key-fn/space")
        time.sleep(1.2)
        title = d._node("swipes-key-title")
        if title is None:
            raise Fail("点空格后没有对话框（闪退了？）")
        d._tap_node("swipes-card-down")
        time.sleep(0.8)
        row = _layout_text(d.hdc.layout(), label)
        if not row:
            raise Blocked(f"下滑里没有「{label}」")
        d._click(*_middle(row["bounds"]))
        time.sleep(0.6)
        sure = _layout_text(d.hdc.layout(), "确定")
        if not sure:
            raise Blocked("对话框上没有确定")
        d._click(*_middle(sure["bounds"]))
        time.sleep(1.2)
        return title.get("text", "")

    d.app_page("key-swipes")
    time.sleep(1)
    d._tap_node("swipes-tab-fn")
    time.sleep(1)
    title = choose_down("命令：全选")
    fn_tab = lambda: _layout_nodes(d.hdc.layout(), "swipes-tab-fn").get("swipes-tab-fn", {}).get("text", "")
    tab = fn_tab()
    choose_down("空")
    after = fn_tab()
    check(title == "空格", f"对话框标题「{title}」")
    check("改过 1" in tab, f"改完后功能键标签：{tab}")
    check("改过" not in after, f"改回空后功能键标签：{after}")
    return f"对话框「{title}」，改完「{tab}」，改回后「{after}」"


def _with_a_pet(d):
    """a theme with a pet in use, on 按键字符和快捷键's 宠物 tab"""
    from PIL import Image
    with zipfile.ZipFile(os.path.join(os.path.dirname(SOUNDS_ICONS), "..", "..", "web", "theme-maker", "test", "testdata", "from-maker.theme")) as z:
        xml = z.read("theme.xml").decode()
    xml = re.sub(r'(<theme [^>]*name=")[^"]*"', r'\g<1>uat-pet"', xml, count=1)
    png = io.BytesIO()
    Image.new("RGB", (384, 96), (150, 0, 150)).save(png, "PNG")
    with tempfile.TemporaryDirectory() as tmp:
        p = os.path.join(tmp, "uat-pet.theme")
        with zipfile.ZipFile(p, "w") as z:
            z.writestr("theme.xml", xml.replace("</theme>", '  <pet>\n    <state name="idle" sheet="idle.png" frames="4" fps="4"/>\n  </pet>\n</theme>'))
            z.writestr("idle.png", png.getvalue())
        d.themes_page()
        title, refused = d.import_theme(p)
    if not title:
        raise Blocked(f"带宠物的主题没导入：{refused}")
    d._tap_node("theme-sheet-ok")
    d._await("theme-user:uat-pet", "导入的主题")
    time.sleep(2)
    d._tap_node("theme-user:uat-pet")
    time.sleep(1)
    d.leave_themes()
    _swipes_page(d)


def _pet_does(d, gesture, group, command):
    """the pet's 轻点, 双击, 划一下 (0, 1, 2) set to [command], whose tab is [group]"""
    d._tap_node("swipes-tab-pet")
    _swipes_tap(d, f"swipes-pet-{gesture}")
    d._tap_node(f"swipes-group-{group}")
    time.sleep(0.6)
    d._tap_node(f"swipes-command-{command}")
    time.sleep(1)


@case("ST-655", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的按键字符和快捷键页")
def st655(d):
    _with_a_pet(d)
    _swipes_up_text(d, "full/q", "uat")
    _harmony_await_text(d, "已修改", "改了没提示已修改")
    _pet_does(d, 0, "edit", "copy")
    d._tap_node("swipes-tab-full")
    _swipes_up_text(d, "full/w", "two")
    time.sleep(1)
    kept = {k: _swipes_said(d, k) for k in ("full/q", "full/w")}
    d._tap_node("swipes-tab-pet")
    pet = (d._node("swipes-pet-0") or {}).get("text", "") + " ".join(t for t in _layout_texts(d.hdc.layout()) if t)
    d.back_to_field()
    d.slide("q", 0, -1.5)
    typed = d.field_text()
    d.clear()
    # 全部恢复默认 taken back brings the pet's too: the next one chosen is written beside it
    _swipes_page(d)
    d._tap_node("swipes-reset-all")
    _harmony_tap_text(d, "确定", "确认全部恢复默认")
    time.sleep(1)
    d._tap_node("swipes-undo")
    time.sleep(1)
    _pet_does(d, 1, "edit", "paste")
    both = " ".join(t for t in _layout_texts(d.hdc.layout()) if t)
    check("uat" in kept["full/q"] and "two" in kept["full/w"], f"设宠物前后改的键：{kept}")
    check("复制" in pet, f"宠物：{pet}")
    check(typed == "uat", f"键盘上 q 上滑打出「{typed}」")
    check("复制" in both and "粘贴" in both, f"撤销后再选一个手势：{both}")
    return f"q、w 和宠物三样都在，q 上滑「{typed}」；全部恢复默认撤销后再选双击，轻点还在"


@case("ST-721", mutates=True, platforms="harmony", needs="harmony:布局页和键盘上画出来的滑动列")
def st721(d):
    d.import_layout(os.path.join(LAYOUTS, "uat-qwerty-scroll.layout"))

    def items():
        all_ = sorted(([int(v) for v in re.findall(r"-?\d+", n["bounds"])], id) for id, n in _layout_nodes(d.hdc.layout(), "side-").items())
        wide = max((b[2] - b[0] for b, _ in all_), default=0)
        # the list's margin, where its content is clipped, still has a sliver of the next one's bounds
        return [(b, id) for b, id in all_ if b[2] - b[0] > wide // 2]

    was = items()
    d.shot("kb", "底排上面一条横的滑动列")
    check(len({(b[1], b[3]) for b, _ in was}) == 1, f"几项不在一行：{was}")
    check(all(abs(a[0][2] - b[0][0]) <= 2 for a, b in zip(was, was[1:])), f"几项没有挨着排：{was}")
    (x0, y0, x1, y1), second = was[1]
    x, y, wide = (x0 + x1) // 2, (y0 + y1) // 2, x1 - x0
    # a finger 1.8 items to the left: it rests on a whole one
    d.hdc.sh(f"uinput -T -m {x + wide * 2} {y} {x + wide // 5} {y} 400")
    time.sleep(1.2)
    now = items()
    check(now[0][1] not in (was[0][1], second), f"左右滑没有动：{was} → {now}")
    check(abs(now[0][0][0] - was[0][0][0]) <= 2, f"没停在整格：{now}")
    third = now[1][1].removeprefix("side-")
    d.hdc.sh(f"uinput -T -c {x} {y}")
    time.sleep(0.8)
    check(third in d.field_text(), f"点「{third}」，框里是「{d.field_text()}」")
    return f"{[i for _, i in was]} → {[i for _, i in now]}，点出「{third}」"


case("ST-694", platforms="harmony", needs="harmonyunit:CommonHarness 的 imagesAreWholeAfterAPressFadedOne")(lambda d: None)
case("ST-656", platforms="harmony", needs="harmonyunit:CommonHarness 的 aPictureDecodedSmallerIsCutAtTheSameCorners")(lambda d: None)
case("ST-660", needs="jvm:SpaceLongPressNextImTest.holdingTheSpaceTakesTurnsWithTheFirst")(lambda d: None)
case("ST-661", needs="jvm:SpaceLongPressNextImTest.holdingTheSpaceShowsThePicker")(lambda d: None)
case("ST-662", platforms="harmony", needs="harmonyunit:KeyboardActs 的 theSpaceShowsItsMicrophoneWhereAHoldTalks")(lambda d: None)


@case("ST-338", base="B0", platforms="harmony", needs="harmony:鸿蒙的设置页")
def st338(d):
    d._home()
    d._open_settings("engine/ModelLevel")
    level = None
    for _ in range(25):
        level = d._node("settings-engine/ModelLevel")
        if level and d._node("settings-engine/CandidateReading") and _middle(level["bounds"])[1] < 2000:
            break
        d.hdc.sh("uitest uiInput swipe 600 2000 600 1200 1500")
        time.sleep(0.6)
    layout = d.hdc.layout()
    level = d._node("settings-engine/ModelLevel", layout)
    reading = d._node("settings-engine/CandidateReading", layout)
    title = _layout_text(layout, "性能档位")
    reading_title = _layout_text(layout, "候选词注音")
    if not (level and reading and title and reading_title):
        raise Blocked("设置页上找不到性能档位或候选词注音")
    d.shot("app", "性能档位和候选词注音")
    box = lambda n: [int(x) for x in re.findall(r"-?\d+", n["bounds"])]
    lt, ls, rt, rs = box(title), box(level), box(reading_title), box(reading)
    check(lt[2] - lt[0] > 2 * (lt[3] - lt[1]), f"性能档位的标题被挤窄了：{lt}")
    check(ls[1] >= lt[3], f"性能档位的选项不在标题下面：标题 {lt}，选项 {ls}")
    check(rs[1] < rt[3] and rs[0] > rt[2], f"候选词注音的选项不在右边：标题 {rt}，选项 {rs}")
    return f"性能档位标题 {lt}、选项 {ls}；候选词注音选项在右边 {rs}"
case("ST-341", platforms="harmony", needs="manual:鸿蒙；从键盘的 ⚙ 打开设置时 App 停在首页，翻页半路切走再回来，看底下的页透不透出来")(lambda d: None)
case("ST-342", platforms="harmony", needs="manual:鸿蒙；在网页上制作、布局、隐私政策用浏览器打开，打不开时（停用浏览器）给网址和复制")(lambda d: None)
case("ST-344", platforms="harmony", needs="manual:鸿蒙；要往「下载」里放布局文件、用系统的文件选择；规则和每句话由 Rust ffi-ohos layout_page::tests 和 youmo-board layout_page 的测试查")(lambda d: None)
case("ST-345", platforms="ios,harmony", needs="manual:鸿蒙、iOS 导入 min-app 99.0.0 的布局被拒；拒收由 youmo-scene layout::user 的 a_layout_newer_than_this_build_is_refused 断言")(lambda d: None)
case("ST-346", platforms="ios", needs="manual:iOS 15 模拟器上的三处输入小框")(lambda d: None)
case("ST-347", platforms="ios", needs="manual:iOS 导出名字带「/」的主题，文件名 a_b.theme")(lambda d: None)
case("ST-348", platforms="harmony", needs="manual:鸿蒙邮箱后缀拖动排序后左滑删除；id addresses-item-<i>、addresses-delete-<i>")(lambda d: None)
case("ST-349", platforms="harmony", needs="manual:鸿蒙按键滑动选撤销、重做、语音输入时的说明，滑了当点按")(lambda d: None)


def aux_import(d, name):
    """通用输入's 导入辅助码码表 → [name] in 下载 (its toast is not read: the row's summary says what is there)"""
    d.tap_text("导入辅助码码表", after=1.0)
    in_picker(d, timeout=15)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"没出文件选择：{d.top_activity()}")
    s = d.screen()
    n = s.find(text=name)
    if not n:
        to_downloads(d, s)
        n = d.screen().find(text=name)
    if not n:
        raise Blocked(f"下载里没有 {name}")
    d.tap(n.c, 1.5)


def aux_row(d, contains):
    """the import row's summary holding [contains], scrolled to from the page's top (None where the row is not there)"""
    d.scroll_top()
    row, s = d._scan_down("导入辅助码码表", "app", False)
    return row and d.visible(contains, s, "app", True)


@case("ST-370", base="B0-设置", mutates=True)
def st370(d):
    """辅助码's choices; 导入的码表 shows the import row, a small table filters by it, a bad file leaves it"""
    fixture = os.path.join(os.path.dirname(__file__), "..", "fixtures", "aux-sample.txt")
    d.adb("push", fixture, "/sdcard/Download/aux-sample.txt")
    d.adb("push", os.path.join(os.path.dirname(fixture), "aux-tabs.txt"), "/sdcard/Download/aux-tabs.txt")
    d.sh("printf '\\377\\376\\000' > /sdcard/Download/aux-bad.txt")
    for f in ("aux-sample.txt", "aux-bad.txt", "aux-tabs.txt"):
        d.sh(f"touch /sdcard/Download/{f}; am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{f}")
    home(d, "通用输入")
    d.scroll_top()
    off, _ = d._scan_down("导入辅助码码表", "app", False)
    choose(d, "辅助码", "导入的码表")
    none = aux_row(d, "还没有导入")
    row = none or aux_row(d, "")
    aux_import(d, "aux-sample.txt")
    time.sleep(1.0)
    count = aux_row(d, "已导入 3 个字")
    aux_import(d, "aux-bad.txt")
    time.sleep(1.0)
    kept = aux_row(d, "已导入 3 个字")
    aux_import(d, "aux-tabs.txt")
    time.sleep(1.0)
    tabs = aux_row(d, "已导入 3 个字")
    d.open_page("text")
    d.type("zhen")
    n = d.screen().find(desc="辅助码", where="ime")
    if n is None:
        raise Blocked("导入后打 zhen 候选栏没有「形」")
    d.tap(n.c, 0.8)
    d.type("q")
    c = d.cands()
    check(off is None and row is not None and none is not None, f"选之前有导入行：{off is not None}，之后 {row is not None}，说明 {none is not None}")
    check(count is not None and kept is not None, f"导入后说明「{count.text if count else None}」，坏文件后「{kept.text if kept else None}」")
    check(tabs is not None, "制表符、空格隔开的码表没导入")
    check("镇" in c[:2] and "真" in c[:2] and "针" not in c, f"打 q 后 {c[:5]}")
    return f"导入 3 个字，坏文件后还是；q {c[:3]}"


# HarmonyOS's app pages as a release shows them: each screenshot is looked at by a person (visual), the checks below are
# what a machine can tell.
HARMONY_SETTING_ORDER = ["settings-cat-methods", "settings-cat-typing", "settings-cat-words", "settings-cat-look", "settings-cat-keys",
                         "settings-voice", "settings-cat-sound", "settings-cat-clip", "settings-hardware", "settings-backup",
                         "settings-about"]
HARMONY_SETTING_TITLES = ["输入法", "通用输入", "词库与短语", "外观", "按键", "语音输入", "声音与振动", "剪贴板与表情", "实体键盘",
                          "备份与恢复", "关于"]


def _shade(im):
    """the screenshot's median brightness, 0–255: a dark page is well under 100, a light one well over"""
    grey = sorted(im.convert("L").getdata())
    return grey[len(grey) // 2]


def _title(d):
    return (d._node("page-title") or {}).get("text", "")


case("ST-398", needs="manual:要选用带宠物的主题，点宠物两次看提示条")(lambda d: None)
case("ST-400", platforms="harmony", needs="manual:鸿蒙：看命令列表开在哪、选完对话框停在哪")(lambda d: None)
case("ST-393", platforms="harmony", needs="manual:鸿蒙：从几个子页返回，看那一行的说明")(lambda d: None)
case("ST-394", platforms="harmony", needs="manual:鸿蒙：要恢复一份两指上滑设成撤销的安卓备份")(lambda d: None)
case("ST-395", platforms="harmony", needs="manual:鸿蒙：编辑框在键盘上方，看截图")(lambda d: None)
case("ST-396", platforms="harmony", needs="manual:鸿蒙：设置页开着时到别的 App 里固定按钮")(lambda d: None)
case("ST-397", platforms="harmony", needs="manual:鸿蒙：系统设置里把输入法改成基础模式")(lambda d: None)
@case("ST-401", base="B0-九键", mutates=True, visual=True, platforms="harmony", needs="harmony:从键盘冷启动 App 的页")
def st399(d):
    def column_menu():
        x, _, right, _ = map(int, re.findall(r"-?\d+", d._node("keyboard")["bounds"]))
        y = d._place("1", "按住")[1]
        at = x + (right - x) // 15
        d.hdc.sh(f"uinput -T -d {at} {y} -i 900 -u {at} {y}")
        time.sleep(0.6)
        d._tap_node("column-menu-edit")

    ways = [("⋯ → 主题", lambda: d.bar("theme"), "主题"), ("⋯ → 设置", lambda: d.bar("settings"), "设置"),
            ("编辑这一列…", column_menu, "按键字符和快捷键")]
    for what, ask, title in ways:
        # both the app and the keyboard, which starts again in the next field
        d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
        d.testbed("types", "text")
        time.sleep(1.5)
        ask()
        time.sleep(2.5)
        check(_title(d) == title, f"{what}：冷启动后在最上面的是「{_title(d) or '首页'}」，不是「{title}」")
        if ask is column_menu:
            d._tap_node("swipes-add-field")
            time.sleep(1.2)
            layout = d.hdc.layout()
            keyboard = int(re.findall(r"-?\d+", d._node("keyboard", layout)["bounds"])[1])
            for id in ("page-title", "swipes-scroll-cancel", "swipes-scroll-ok"):
                node = d._node(id, layout)
                top, bottom = map(int, re.findall(r"-?\d+", node["bounds"])[1::2]) if node else (0, 0)
                check(node and 60 < top and bottom < keyboard, f"键盘弹出后 {id} 在 {top}–{bottom}，键盘从 {keyboard} 起")
            d.shot("full", "冷启动的编辑框：标题、取消、确定都在屏幕里，内容缩在键盘上方")
            # the keyboard, then the form, closed: the page itself is left
            for _ in range(2):
                d.hdc.sh("uitest uiInput keyEvent Back")
                time.sleep(0.8)
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(1)
        check(d._node("open-settings"), f"{what}：按返回没回到首页（标题「{_title(d)}」）")
    return "主题、设置、编辑这一列都在最上面，返回是首页；编辑框没被顶出屏幕"


# the system's own input method, switched to and from by ST-392
HARMONY_SYSTEM_IME = "com.huawei.hmos.inputmethod"


def _screen_width(d):
    return int(re.findall(r"-?\d+", d.hdc.layout().get("attributes", {}).get("bounds", "[0,0][0,0]"))[2])


def _node_shade(im, node, screen):
    """the median brightness of a node's own box in a screenshot (shot() scales it to 360 wide), its edges left out"""
    k = im.width / screen
    x1, y1, x2, y2 = (round(int(v) * k) for v in re.findall(r"-?\d+", node["bounds"]))
    return _shade(im.crop((x1 + 2, y1 + 2, max(x1 + 3, x2 - 2), max(y1 + 3, y2 - 2))))


@case("ST-380", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony,bothpacks:鸿蒙的首页")
def st380(d):
    d._home()
    d._back_home()
    titles = _layout_texts(d.hdc.layout())
    ids = {i: d._node(i) for i in ("home-step-on", "home-step-current", "try-lines", "open-settings")}
    importing = d._node("home-step-pack") is not None
    d.shot("full", "首页：开始使用的两步（不带文字包的包是三步；做完的打勾）、试一试、资源包、右上角设置")
    d.fill("try-lines", "a long text that would run out of the card " * 3)
    layout = d.hdc.layout()
    box = lambda i: tuple(map(int, re.findall(r"-?\d+", d._node(i, layout)["bounds"])))
    told, field = box("try-told"), box("try-lines")
    d.clear()
    d._home()
    # a phone's screen ends above the packs
    d._scroll_to("pack-state")
    ids["pack-state"] = d._node("pack-state")
    pack = ids["pack-state"]["text"] if ids["pack-state"] else ""
    delete = d._node("pack-delete") is not None
    d._scroll_to("home-settings")
    ids["voice-pack-state"] = d._node("voice-pack-state")
    d.shot("full", "首页往下：资源包（文字包、语音包）和设置一行")
    missing = [i for i, n in ids.items() if not n]
    check(not missing, f"首页上没有 {missing}")
    check("已经可以用了" in titles, "几步都做完了，标题不是「已经可以用了」")
    # a build without its own pack has the import as its first step, and the imported one to delete
    own = pack.startswith("随应用自带，v")
    check(own or pack.startswith("文字包 v"), f"文字包一行：{pack!r}")
    check(importing != own, f"「{pack}」，「开始使用」里{'有' if importing else '没有'}导入文字包")
    check(delete != own, f"「{pack}」，旁边{'有' if delete else '没有'}「删除」")
    check(not d._node("home-system-settings"), "键盘已经打开，首页还在要「去系统设置」")
    check(told[2] <= field[2] and told[3] <= field[1], f"「App 收到」{told} 超出卡片，输入框 {field}")
    return f"{2 if own else 3} 步都在、打了勾；{pack}"


@case("ST-381", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的设置首页",
      covers="ST-01")
def st381(d):
    d._home()
    d.settings_page(None)
    d.shot("full", "设置首页：11 个分类，每个一句说明、右边有 ›，图标各一种颜色")
    layout = d.hdc.layout()
    rows = _layout_nodes(layout, "settings-")
    order = sorted((i for i in rows if i in HARMONY_SETTING_ORDER), key=lambda i: _middle(rows[i]["bounds"])[1])
    # a phone shows the first rows: those in Android's order, the rest reached below
    check(len(order) >= 6 and order == [i for i in HARMONY_SETTING_ORDER if i in order], f"设置首页的顺序：{order}")
    check(_title(d) == "设置", f"设置首页的标题是「{_title(d)}」")
    seen = []
    for row, title in zip(HARMONY_SETTING_ORDER, HARMONY_SETTING_TITLES):
        d._scroll_to(row)
        d._tap_node(row)
        time.sleep(0.8)
        seen.append(_title(d))
        if row == "settings-cat-typing":
            d.shot("full", "通用输入：四组卡片，组名在卡片上方")
        # the bar's back for half of them, the system's for the rest: both go back to the home
        if len(seen) % 2:
            d._tap_node("page-back")
        else:
            d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(0.8)
        check(_title(d) == "设置", f"从「{title}」返回后不在设置首页，在「{_title(d)}」")
    check(seen == HARMONY_SETTING_TITLES, f"各页的标题：{seen}")
    return "11 个分类顺序同安卓，进去标题对，标题栏返回和系统返回都回到首页"


def _system_dark(d, on):
    """the system's own dark mode turned by its 设置's 显示和亮度 page, as a user does (no shell command turns it); whether
    the choice was there"""
    d.hdc.sh("aa start -b com.huawei.hmos.settings -a com.huawei.hmos.settings.MainAbility -U display_settings")
    time.sleep(2.5)
    want = ("深色", "Dark") if on else ("浅色", "Light")
    stack, hit = [d.hdc.layout()], None
    while stack and not hit:
        n = stack.pop()
        a = n.get("attributes", {})
        # the choice's whole card ("Dark, tab_unlock"): a tap on its caption alone does nothing
        if str(a.get("text", "")).split(",")[0] in want and str(a.get("clickable")).lower() == "true" and a.get("bounds"):
            hit = a["bounds"]
        stack.extend(n.get("children", []))
    if hit:
        x, y = _middle(hit)
        d.hdc.sh(f"uitest uiInput click {x} {y}")
        time.sleep(1.5)
    d.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
    time.sleep(1.5)
    return hit is not None


@case("ST-382", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的深色模式")
def st382(d):
    d._home()
    d.look(dark="on")
    # the keyboard follows the system's colours, not the app's: the system's dark mode too
    system = _system_dark(d, True)
    try:
        d._back_home()
        shades = {"首页": _shade(d.shot("full", "深色：首页"))}
        for page, note in (("typing", "深色：通用输入"), ("words", "深色：词库与短语"), ("clip", "深色：剪贴板与表情")):
            d.settings_page(page)
            shades[note[3:]] = _shade(d.shot("full", note))
        d.app_page("clipboard")
        shades["剪贴板"] = _shade(d.shot("full", "深色：剪贴板页，提示条不是亮黄的"))
        d.settings_page("about")
        shades["关于"] = _shade(d.shot("full", "深色：关于"))
        d._back_home()
        d.open_field("text")
        time.sleep(2)
        d.shot("full", "深色：首页上的键盘")
        im = d.shot("full", "深色：系统也是深色，键盘是暗的")
        # the screen's lowest quarter: the keys
        keyboard = _shade(im.crop((0, im.height * 3 // 4, im.width, im.height)))
    finally:
        d.look(dark="system")
        if system:
            _system_dark(d, False)
    check(system, "没能把系统换成深色（设置的「显示和亮度」页上没找到「深色」）")
    shades["键盘"] = keyboard
    light = [k for k, v in shades.items() if v > 100]
    check(not light, f"深色模式下这几页还是亮的：{light}（{shades}）")
    return "，".join(f"{k} {v}" for k, v in shades.items())


@case("ST-383", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的大字号")
def st383(d):
    d.choose_option("key-drawing", "笔画/声调筛选")
    d._home()
    d.settings_page("typing")
    normal = d._node("page-title")
    d.look(font=1.45)
    try:
        d.settings_page("typing")
        big = d._node("page-title")
        d.shot("full", "大字号：通用输入，长行换行不截断，选项不挤成一列")
        d.settings_page(None)
        d.shot("full", "大字号：设置首页")
        d._back_home()
        d.shot("full", "大字号：首页")
        d.settings_page("look")
        d._scroll_to("settings-wide_side")
        wide = d._node("settings-wide_side")
        screen = _screen_width(d)
        d.shot("full", "大字号：外观，「宽屏时窄键盘旁边」的选项在标题下面，标题不挤")
        d.settings_page("typing")
        d._scroll_to("settings-stroke-lift")
        d.shot("full", "大字号：「筛选灵敏度」的选项在标题下面")
        for row, page in (("size-style", "大小与样式"), ("hardware", "实体键盘"), ("voice", "语音输入")):
            d.app_page(row)
            d.shot("full", f"大字号：{page}，长选项在标题下面")
        d._back_home()
        d.open_field("text")
        time.sleep(2)
        d.shot("full", "大字号：键盘和候选栏不溢出")
    finally:
        d.look(font=1)

    def height(n):
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", n["bounds"]))
        return y2 - y1
    check(normal and big, "找不到页面标题")
    ratio = height(big) / max(1, height(normal))
    check(ratio > 1.15, f"字号放大后标题高度只变了 {ratio:.2f} 倍")
    # under its title the choice starts at the card's left; beside it, it would start past the middle
    left = int(re.findall(r"-?\d+", wide["bounds"])[0]) if wide else screen
    check(left < screen * 0.25, f"「宽屏时窄键盘旁边」的选项从 {left}/{screen} 开始，没挪到标题下面")
    return f"标题高 {ratio:.2f} 倍；长选项从 {left}/{screen} 开始"


@case("ST-384", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的词库各页")
def st384(d):
    d._home()
    # the lists are the keyboard's answer to a page that asked, at the next field it starts on: before, a page says
    # only to type something first
    d.app_page("words-added")
    time.sleep(1)
    d._back_home()
    d.open_field("text")
    time.sleep(3)
    found = {}
    for row, empty in (("words-added", "words-empty"), ("items-pins", "items-empty"), ("custom-phrases", "phrases-empty"),
                       ("common-words", "common-empty"), ("words-english", "english-empty")):
        d.app_page(row)
        end = time.time() + 6
        while d._node(empty) is None and time.time() < end:
            time.sleep(0.5)
        found[row] = d._node(empty) is not None
        d.shot("full", f"新装：{_title(d)} 是空的，说明这里放什么、怎么加")
    check(all(found.values()), f"没有空状态说明的页：{[r for r, ok in found.items() if not ok]}")
    return "五页都写着还没有什么、怎么加"


@case("ST-385", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的诊断页")
def st385(d):
    d._home()
    d.settings_page("voice")
    voice = (d._node("voice-last"), d._node("voice-speed-row"), _title(d))
    d.shot("full", "语音输入：首屏没有上次识别和测速")
    d.settings_page("about")
    d._scroll_to("about-diagnostics")
    d._tap_node("about-diagnostics")
    time.sleep(1)
    diag = (d._node("voice-last"), d._node("voice-speed"), _title(d), d._node("voice-how-to-talk"))
    d.shot("full", "关于 → 诊断：只有上次识别和测速")
    check(voice[0] is None and voice[1] is None and voice[2] == "语音输入", f"语音输入页：{voice[2]}，上次识别 {voice[0] is not None}")
    check(diag[0] and diag[1] and diag[2] == "诊断" and diag[3] is None, f"诊断页：标题「{diag[2]}」")
    return "诊断只在关于里"


@case("ST-386", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的生僻字屏蔽")
def st386(d):
    d._home()
    d.app_page("rare-chars")
    time.sleep(1.5)
    switch = d._node("rare-switch") or {}
    texts = _layout_texts(d.hdc.layout())
    d.shot("full", "生僻字屏蔽：总开关关着时每组写「打开后屏蔽」，勾是灰的")
    off = switch.get("checked") == "false"
    said = [t for t in texts if t.startswith(("已屏蔽 ", "打开后屏蔽 "))]
    check(said, "四组下面没有屏蔽数")
    check(not off or all(t.startswith("打开后屏蔽 ") for t in said), f"总开关关着，却写着：{said}")
    return f"总开关{'关' if off else '开'}：{said[:2]}"


@case("ST-387", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony,unfolded:展开的折叠屏")
def st387(d):
    d._home()
    d._back_home()
    w = int(re.findall(r"-?\d+", d.hdc.layout().get("attributes", {}).get("bounds", "[0,0][0,0]"))[2])
    if w < 1800:
        raise Blocked(f"这台屏宽 {w} px，不是展开的折叠屏（Mate X7 展开再跑）")
    d.shot("full", "展开：首页居中，不是拉长的手机版")
    d.settings_page("typing")
    card = d._node("settings-key-drawing")
    d.shot("full", "展开：通用输入，开关不贴在屏幕最右")
    x2 = int(re.findall(r"-?\d+", card["bounds"])[2]) if card else w
    check(x2 < w * 0.93, f"「在键上划」的选项在 {x2}/{w}，贴到最右了")
    d._back_home()
    d.open_field("text")
    time.sleep(2)
    d.shot("full", "展开：键盘")
    return f"屏宽 {w}，选项右缘 {x2}"


@case("ST-389", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的深色模式")
def st389(d):
    d._home()
    screen = _screen_width(d)
    d.look(dark="on")
    try:
        _swipes_page(d)
        time.sleep(1)
        layout = d.hdc.layout()
        caps = {k: v for k, v in _layout_nodes(layout, "swipes-key-").items() if "/" in k}
        bar = _layout_nodes(layout, "swipes-actions").get("swipes-actions")
        im = d.shot("full", "深色：按键字符和快捷键，按键格子和底部操作栏是暗的")
        shades = {k: _node_shade(im, n, screen) for k, n in caps.items()}
        bar_shade = _node_shade(im, bar, screen) if bar else None
        _swipes_tap(d, "swipes-key-full/q")
        # the selected is on the accent colour, bright by day and night
        items = {k: n for k, n in _layout_nodes(d.hdc.layout(), "swipes-item-").items() if n.get("selected") != "true"}
        im = d.shot("full", "深色：q 的编辑，长按字符的格子是暗的")
        item_shades = {k: _node_shade(im, n, screen) for k, n in items.items()}
        d._tap_node("swipes-key-cancel")
    finally:
        d.look(dark="system")
    light = {k: v for k, v in {**shades, **item_shades}.items() if v >= 100}
    check(caps and items and bar, f"找不到按键格子 {len(caps)}、长按字符 {len(items)}、操作栏 {bar is not None}")
    check(not light, f"深色模式下这些格子是亮的：{light}")
    check(bar_shade < 100, f"底部操作栏亮度 {bar_shade}")
    return (f"按键格子 {len(caps)} 个，最亮 {max(shades.values())}；长按字符 {len(items)} 个，最亮 {max(item_shades.values())}；"
            f"操作栏 {bar_shade}")


@case("ST-392", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的首页")
def st392(d):
    d._home()
    d._back_home()
    d.hdc.sh(f"ime -s {HARMONY_SYSTEM_IME}")
    time.sleep(1.5)
    before = (_layout_texts(d.hdc.layout()), d._node("home-pick-keyboard") is not None)
    d.shot("full", "换成系统输入法以后：「选作当前输入法」没打勾，有「换输入法」")
    try:
        d._tap_node("home-pick-keyboard")
        time.sleep(1.5)
        d.shot("full", "系统的输入法列表")
        # the list's rows are tapped, the page's heading of the same name is not; an emulator names a row by its bundle
        layout = d.hdc.layout()
        rows, stack = [], [layout]
        while stack:
            n = stack.pop()
            stack.extend(n.get("children", []))
            a = n.get("attributes", {})
            if a.get("text") in ("幽默输入法", "sraw") and a.get("clickable") == "true" and a.get("bounds"):
                rows.append(a)
        name = rows[0] if rows else None
        check(name, f"系统的输入法列表里没有幽默输入法：{[t for t in _layout_texts(layout) if t][:6]}")
        d._click(*_middle(name["bounds"]))
        time.sleep(2)
        after = (_layout_texts(d.hdc.layout()), d._node("home-pick-keyboard") is not None)
        d.shot("full", "选了幽默：「选作当前输入法」打勾，标题「已经可以用了」")
    finally:
        d.hdc.sh(f"ime -s {HARMONY_BUNDLE}")
    check("开始使用" in before[0] and before[1], f"换走以后：标题 {'开始使用' in before[0]}，换输入法 {before[1]}")
    check("已经可以用了" in after[0] and not after[1], f"选了幽默以后：标题 {'已经可以用了' in after[0]}，换输入法还在 {after[1]}")
    return "换走后「选作当前输入法」没勾；列表里选了幽默，不离开首页就打勾"


@case("ST-391", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的首页")
def st391(d):
    d._home()
    d._back_home()
    d.hdc.sh(f"ime -d {HARMONY_BUNDLE}")
    try:
        # shown again: the system tells no page that an input method was turned off
        d.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        time.sleep(2)
        d._back_home()
        button = d._node("home-system-settings") is not None
        d.shot("full", "输入法关着：「在系统设置里打开幽默输入法」没打勾，下面有「去系统设置」")
        d._tap_node("home-system-settings")
        time.sleep(2.5)
        layout = d.hdc.layout()
        texts = _layout_texts(layout)
        d.shot("full", "点了「去系统设置」：系统设置的「输入法」页，列着幽默输入法")
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(1)
    finally:
        d.hdc.sh(f"ime -e {HARMONY_BUNDLE} -f; ime -s {HARMONY_BUNDLE}")
    check(button, "输入法关着，首页没有「去系统设置」")
    # its 输入法 page itself (set_input), not 系统's list of pages (an emulator may be in English)
    check(any(t in texts for t in ("输入法", "Input methods")), f"打开的页不是「输入法」：{texts[:12]}")
    check(not any(t in texts for t in ("语言和地区", "Language & region", "日期和时间", "Date & time")),
          f"打开的是「系统」页，不是「输入法」页：{texts[:12]}")
    check(any("幽默" in t or "Youmo" in t for t in texts), f"「输入法」页上没列幽默输入法：{texts[:12]}")
    return f"打开的页：{[t for t in texts if t][:6]}"


@case("ST-388", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony,voicepack:鸿蒙的语音界面，用例自己导入语音包，录音代替麦克风")
def st388(d):
    # B0's reset takes both away
    d.import_voice()
    with tempfile.TemporaryDirectory() as tmp:
        clip = os.path.join(tmp, "clip.wav")
        with wave.open(clip, "wb") as w:
            w.setparams((1, 2, 16000, 0, "NONE", ""))
            # a room's noise: all zeros are 「麦克风没有声音」
            noise = random.Random(1)
            w.writeframes(b"".join(noise.randint(-300, 300).to_bytes(2, "little", signed=True) for _ in range(16000 * 20)))
        d.hear(clip)
    d.open_field("text")
    d._home()
    d._scroll_to("voice-pack-state")
    state = d._text("voice-pack-state", "读语音包状态")
    if not state or "还没有" in state or "读不了" in state:
        raise Blocked(f"导入以后，首页的语音包：{state or '没有那一行'}")
    d.open_field("text")
    time.sleep(1.5)
    d.bar("voice")
    time.sleep(1)
    d.shot("full", "点麦克风：在听或在准备，状态写在键盘上")
    time.sleep(3)
    d.shot("full", "3 秒后：在听")
    d.bar("voice")
    time.sleep(3)
    d.shot("full", "再点一下：结束，没有残留的「识别中」")
    check(d._node("keyboard") is not None, "语音后键盘不见了")
    return "三个状态都截了图"


case("ST-480", needs="manual:主题制作网页；起名字、保存后的说明在浏览器上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-481", needs="manual:主题制作网页；点键改键在浏览器上看，规则由 panels-smoke.mjs 查")(lambda d: None)
case("ST-482", needs="manual:主题制作网页；预览和手机上的背景图、导入时的提醒对着看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-483", needs="manual:主题制作网页；照片主题看不看得清在浏览器和手机上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-484", needs="manual:主题制作网页；问题列表在浏览器上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-485", needs="manual:主题制作网页；配色页在浏览器上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-486", needs="manual:主题制作网页；预览在浏览器上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-487", needs="manual:主题制作网页；手机、电脑浏览器各看一遍，规则由 panels-smoke.mjs 查")(lambda d: None)
case("ST-488", needs="manual:主题制作网页；网页上做、手机上看，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)
case("ST-695", needs="manual:键盘布局网页；用正在做的主题预览，规则由 tabs-smoke.mjs 查")(lambda d: None)


def key_sound_themes(d, *names):
    """the packs of uat/tools/key_sounds_theme.py in 下载"""
    tool = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "key_sounds_theme.py")
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([sys.executable, tool, tmp], check=True)
        for n in names:
            push_download(d, os.path.join(tmp, f"{n}.theme"), n)


@case("ST-530", base="B0-设置", mutates=True)
def st530(d):
    key_sound_themes(d, "uat-key-sounds")
    import_theme(d, "uat-key-sounds")
    appearance_tab(d, "主题")
    item = custom_item(d)
    check(item, "导入后主题列表里没有它")
    d.tap(item.c, 1.5)
    app_prefs(d, {"sound_on_keypress": "Enabled", "key_sound_source": "FollowTheme"})
    d.sh("logcat -c")
    d.open_page("text")
    d.type("asda")
    k = d.keys()
    d.tap(k["space"], 0.3)
    d.tap(k["bksp"], 0.5)
    log = d.sh("logcat -d | grep 'theme sound'")
    loaded = re.findall(r"theme sound \S+ wav status=(-?\d+) (\S+)", log)
    check(len(loaded) == 30 and len({n for _, n in loaded}) == 30 and all(s == "0" for s, _ in loaded), f"载进来的文件：{loaded}")
    played = re.findall(r"theme sound played (\S+)", log)
    check(played == ["a.wav", "s.wav", "d.wav", "a.wav", "space.wav", "backspace.wav"], f"放的文件：{played}")
    delete_custom(d)
    return f"30 个文件各载一次；依次放了 {'、'.join(played)}"


@case("ST-531", base="B0-设置", mutates=True)
def st531(d):
    key_sound_themes(d, "uat-key-sounds-files", "uat-key-sounds-long", "uat-key-sounds-max")
    for name, why in (("uat-key-sounds-files", "超过 64 个"), ("uat-key-sounds-long", "超过 8 MB")):
        import_theme(d, name)
        said = d.screen().texts("all")
        check(any(why in t for t in said), f"{name}：{said}")
        d.tap_text("确定", where="all", scroll=False)
        check(not custom_item(d), f"{name} 被拒绝了却留在主题列表里")
    import_theme(d, "uat-key-sounds-max")
    item = custom_item(d)
    check(item, "64 个文件的主题没导进来")
    d.tap(item.c, 1.5)
    app_prefs(d, {"sound_on_keypress": "Enabled", "key_sound_source": "FollowTheme"})
    d.sh("logcat -c")
    d.open_page("text")
    d.type("ab")
    log = d.sh("logcat -d | grep 'theme sound'")
    loaded = re.findall(r"theme sound \S+ wav status=(-?\d+) \S+", log)
    check(loaded == ["0"] * 64, f"载进来的文件：{loaded}")
    played = re.findall(r"theme sound played (\S+)", log)
    check(played == ["k0.wav", "k1.wav"], f"放的文件：{played}")
    delete_custom(d)
    return "两个超限的被拒并说了原因；64 个文件的能导入，都载进来了"


case("ST-532", needs="manual:主题制作网页；网页上配、手机上听，规则由 panels-smoke.mjs 和 node --test 查")(lambda d: None)


@case("ST-533", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、按键音的日志")
def st533(d):
    s19 = sys.modules["uat_19_motion_notices"]
    d.settings(sound_on_keypress="Enabled")
    tool = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "tools", "key_sounds_theme.py")
    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run([sys.executable, tool, tmp], check=True)
        said = s19._hm_use(d, os.path.join(tmp, "uat-key-sounds.theme"), "uat-key-sounds")
    check("带按键音：字母键、空格、回车、退格、单个按键。" in said, f"确认框「{said}」")
    d.open_field("text")
    time.sleep(2)
    # before any key
    loaded = d.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: theme sounds'")
    check("backspace,enter,letter,space keys=26" in loaded, f"载进来的主题声音：{loaded}")
    d.type("as", 2)
    d.clear()
    s19._hm_drop(d, "uat-key-sounds")
    return "键盘一弹出就载进四类和 26 个单键的声音"


case("ST-534", platforms="ios", needs="manual:iOS 导入 uat-key-sounds.theme 听按键音，看键盘日志 youmo theme sounds … keys=26")(lambda d: None)
def _ink_off(im, node, screen):
    """how far the ink in a node's box is from its middle, across and down, in the box's size; None for no ink"""
    k = im.width / screen
    x1, y1, x2, y2 = (round(int(v) * k) for v in re.findall(r"-?\d+", node["bounds"]))
    # without the ring round the selected
    c = im.convert("L").crop((x1 + 3, y1 + 3, x2 - 3, y2 - 3))
    ground = sorted(c.tobytes())[c.width * c.height // 2]
    box = c.point(lambda v: 255 if abs(v - ground) > 90 else 0).getbbox()
    return box and ((box[0] + box[2] - c.width) / 2 / (x2 - x1), (box[1] + box[3] - c.height) / 2 / (y2 - y1))


@case("ST-740", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的长按菜单")
def st740(d):
    d._home()
    screen = _screen_width(d)

    def off(when):
        items = _layout_nodes(d.hdc.layout(), "swipes-item-")
        im = d.shot("full", f"九键 5 的长按菜单（{when}），字在格子正中")
        found = {k: o for k, n in items.items() for o in [_ink_off(im, n, screen)] if o}
        check(len(found) > 6, f"{when}：只看到 {len(found)} 个字")
        # l and j lean, ( and ) hang: the middle one of them all tells a shift
        middle = [sorted(o[way] for o in found.values())[len(found) // 2] for way in (0, 1)]
        check(max(map(abs, middle)) < 0.08, f"{when}：字偏了，左右 {middle[0]:.2f}、上下 {middle[1]:.2f}")
        return f"{when} {middle[0]:.2f}/{middle[1]:.2f}"

    _swipes_page(d)
    _swipes_tap(d, "swipes-tab-t9")
    _swipes_tap(d, "swipes-key-t9/5")
    said = [off("刚打开")]
    _swipes_fill(d, "swipes-add-field", "M W")
    _swipes_tap(d, "swipes-add")
    _swipes_reach(d, "swipes-item-0", up=True)
    said.append(off("添加以后"))
    d._tap_node("swipes-key-ok")
    time.sleep(1)
    _swipes_tap(d, "swipes-key-t9/5")
    said.append(off("再打开"))
    d._tap_node("swipes-key-cancel")
    return "字离格子中心（左右/上下）：" + "，".join(said)


case("ST-540", platforms="harmony", needs="manual:鸿蒙真机上点开九键 5，拖动换位，开屏幕朗读听")(lambda d: None)
case("ST-541", platforms="ios", needs="manual:iPhone 上点开九键 5，拖动换位，开旁白听")(lambda d: None)
case("ST-500", platforms="harmony", needs="manual:鸿蒙真机上导出到一个快满的位置")(lambda d: None)
case("ST-501", platforms="harmony", needs="manual:鸿蒙真机上手工照做：点行、读屏")(lambda d: None)
case("ST-502", platforms="harmony", needs="manual:鸿蒙真机上看动效")(lambda d: None)
case("ST-561", needs="release:要 0.7.3 正式包和 uat-key-sounds.theme；发版时手动跑")(lambda d: None)
case("ST-562", platforms="ios", needs="manual:iOS 恢复安卓上只拖了横屏底部边距的备份，看键盘底边")(lambda d: None)


case("ST-735", needs="manual:网页的皮肤转换页；手机上选文件、导入 App 手工看，其余由 convert-smoke.mjs 查")(lambda d: None)
case("ST-560", needs="manual:制作网页的两个标签；手机、电脑浏览器各看一遍，规则由 tabs-smoke.mjs 查")(lambda d: None)
case("ST-576", platforms="android,harmony",
     needs="manual:照片背景和栏底色的接缝、换的时候闪不闪、宠物和长按菜单的位置，要人眼看")(lambda d: None)
case("ST-574", platforms="ios", needs="iosunit:LooksHarnessTests 的 testTheToolbarFillsTheEmptyCodeRowWhereAsked")(lambda d: None)


@case("ST-575", mutates=True, platforms="harmony", needs="harmony:画的键盘")
def st575(d):
    s05 = sys.modules["uat_05_toolbar"]

    def box(node):
        got = s05._bounds(d, node)
        check(got, f"没有 {node}")
        return got

    s05._docked(d)
    d.settings(code_row_style="Embedded", toolbar_fills_code_row=False)
    row, off = box("preedit"), box("bar-menu")
    check(off[1] >= row[3] - 2, f"关着时工具栏也占了编码行：编码行 {row}，按钮 {off}")
    d.shot("kb", "关着")
    d.settings(toolbar_fills_code_row=True)
    on = box("bar-menu")
    d.shot("kb", "开着，没打字")
    check(abs(on[1] - row[1]) <= 2 and on[3] == off[3], f"工具栏没占满：编码行 {row}，关着 {off}，开着 {on}")
    d._click((on[0] + on[2]) // 2, on[1] + 6)
    time.sleep(1)
    check(d._node("bar-clipboard"), "点图标上方那一截没展开工具栏")
    d.type("nihao")
    check("你好" in d.cands(), "打不出「你好」")
    typed, words = box("preedit"), box("cand-0")
    d.shot("kb", "开着，打字时")
    check(typed == row, f"打字时编码行挪了：{row} → {typed}")
    d.clear()
    again = box("bar-menu")
    check(all(abs(a - b) <= 2 for a, b in zip(again, on)), f"删光后没再占满：{on} → {again}")
    d.type("nihao ")
    d.expect_field("你好")
    check(d.cands(), "「你好」后没有联想")
    offered = box("cand-0")
    d.shot("kb", "开着，联想")
    check((offered[1], offered[3]) == (words[1], words[3]), f"联想不在候选那一行：{words} → {offered}")
    d.clear()
    tall = {}
    try:
        for fills in (True, False):
            if not fills:
                d.settings(toolbar_fills_code_row=False)
            s05._style(d, "floating")
            b = box("bar-menu")
            tall[fills] = b[3] - b[1]
            d.shot("kb", f"悬浮，{'开着' if fills else '关着'}")
            s05._docked(d)
            if fills:
                back = box("bar-menu")
                # read a px off on every side once in ten; not filled, it is the code row's height off
                check(all(abs(a - b) <= 2 for a, b in zip(back, on)), f"放回底部后没再占满：{on} → {back}")
    finally:
        s05._docked(d)
    check(tall[True] == tall[False], f"悬浮时开关还起作用：按钮高 关着 {tall[False]}，开着 {tall[True]}")
    return f"按钮高 {off[3] - off[1]} → {on[3] - on[1]} px；悬浮时都是 {tall[True]} px"


@case("ST-580", base="B0", mutates="learn", platforms="harmony", needs="harmony:鸿蒙浮着的编码行",
      covers="ST-48")
def st580(d):
    box = lambda n: list(map(int, re.findall(r"-?\d+", n["bounds"])))
    d.testbed("chat", "chat_clear")
    idle = d._node("preedit")
    d.type("nihao")
    layout = d.hdc.layout()
    strip, cand, field = (box(d._node(k, layout)) for k in ("preedit", "cand-0", "chat_clear"))
    wide = box({"bounds": layout.get("attributes", {}).get("bounds")})[2]
    d.shot("full", "拼音浮在键盘上方，盖在应用上")
    # tapped once, the line grows to be tapped in; then between ni and hao
    grown = strip
    for at in (0.3, 0.28):
        d._click(int(grown[0] + (grown[2] - grown[0]) * at), (grown[1] + grown[3]) // 2)
        time.sleep(1)
        grown = box(d._node("preedit"))
    plain = lambda: d.preedit().replace(" ", "").replace("'", "")
    put = plain()
    d.press("backspace")
    code = plain().replace("|", "")
    d.testbed("chat", "chat_clear")
    d.type("nihao ")
    d.expect_field("你好")
    after = d._node("preedit")
    still = box(d._node("chat_clear"))
    # the app has the touches where the strip was, and beside it while it shows
    events = lambda kind: len([e for e in d.testbed_log() if e.get("event") == kind])
    d._click((strip[0] + strip[2]) // 2, (strip[1] + strip[3]) // 2)
    time.sleep(0.8)
    # the page's third box is under it
    reached = (d._node("chat_area") or {}).get("focused") == "true"
    d._click(*_middle(d._node("chat_clear")["bounds"]))
    time.sleep(0.8)
    d.type("nihao")
    shown = d._node("preedit")
    d._click(*_middle(d._node("chat_send")["bounds"]))
    time.sleep(0.8)
    sent = events("send")
    check(not (idle or {}).get("text"), f"没打字时有编码行：{idle}")
    check(strip[3] <= cand[1] + 4 and strip[0] < wide * 0.1 and strip[2] < wide * 0.7, f"编码行 {strip} 没贴在候选栏 {cand} 左上角外面，屏宽 {wide}")
    check(field == still, f"打字时应用跳动了：{field} → {still}")
    check(put == "ni|hao", f"点 ni 和 hao 之间，编码行是「{put}」")
    check(code == "nhao", f"光标在 ni 后面退格，编码行是「{code}」")
    check(reached, "上屏后点编码行原来的位置，应用没收到")
    check((shown or {}).get("text") and sent == 1, f"编码行在时点「发送」，记到 {sent} 次")
    check(not (after or {}).get("text"), f"上屏后编码行还在：{after}")
    return f"编码行 {strip}，候选栏上沿 {cand[1]}；点中间退格后「{code}」"


@case("ST-581", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的输入法页",
      covers="ST-107 SET-12")
def st581(d):
    def methods():
        got = _layout_nodes(d.hdc.layout(), "method-")
        rows = [(int(re.findall(r"-?\d+", a["bounds"])[1]), k[7:]) for k, a in got.items()
                if not k.startswith(("method-add", "method-up-", "method-remove-"))]
        return [k for _, k in sorted(rows)]

    def offered():
        """the methods to add with their names, down the list"""
        found = {}
        for _ in range(3):
            got = _layout_nodes(d.hdc.layout(), "method-add-")
            for k, a in sorted(got.items(), key=lambda i: int(re.findall(r"-?\d+", i[1]["bounds"])[1])):
                found[k[11:]] = found.get(k[11:]) or a.get("text", "")
            last = d._node(f"method-add-{list(found)[-1]}")
            if not last:
                break
            x, y = _middle(last["bounds"])
            d.hdc.sh(f"uitest uiInput swipe {x} {y} {x} {y - 500} 1500")
            time.sleep(1)
        return found
    d.app_page("methods")
    before = methods()
    d._scroll_to("method-add")
    d._tap_node("method-add")
    adds = offered()
    names = list(adds.values())
    d.shot("full", "可添加的输入法")
    d.app_page("methods")
    d._scroll_to("method-add")
    d._tap_node("method-add")
    d._tap_node(f"method-add-{list(adds)[0]}")
    after = methods()
    d.settings_page("methods")
    unused = _layout_nodes(d.hdc.layout(), "settings-t9-letters")
    d.settings(pinyin_keyboard="NineKeys", english_keyboard="NineKeys")
    d.settings_page("methods")
    d._scroll_to("settings-t9-letters")
    # the section's title may have gone over the top
    d.hdc.sh("uitest uiInput swipe 600 900 600 1400 1500")
    time.sleep(1)
    # what the section shows, by its place on the screen: a node may be anywhere in the dump
    found, stack = [], [d.hdc.layout()]
    while stack:
        n = stack.pop()
        stack.extend(n.get("children", []))
        a = n.get("attributes", {})
        if a.get("text") and a.get("bounds"):
            found.append((int(re.findall(r"-?\d+", a["bounds"])[1]), a["text"]))
    texts = [t for _, t in sorted(found)]
    d.shot("full", "输入法 → 九键")
    _swipes_page(d)
    _swipes_tap(d, "swipes-tab-t9")
    held = _swipes_said(d, "t9/5")
    check(before == ["engine-pinyin", "keyboard-us"], f"新装的列表是 {before}")
    check(len(adds) == 7 and "五笔" in names[0] and "笔画" in names[-1], f"可添加的是 {names}")
    check(not any("九键" in n for n in names), f"可添加的里有九键：{names}")
    check(after == before + [list(adds)[0]], f"添加后列表 {after}")
    check(not unused, "没用九键也有九键一栏")
    # the method added has its section next
    check("连按选字母" in texts and "五笔" in texts, f"没看全九键一栏：{texts}")
    # by its first row: 拼音键盘's choice above says 九键 too
    first = texts.index("连按选字母")
    check(texts[first - 1] == "九键", f"「连按选字母」上面不是「九键」：{texts}")
    section = texts[first:texts.index("五笔")]
    titles = [t for t in section if len(t) <= 8 and t not in ("关", "预测", "连按")]
    check(titles == ["连按选字母", "九键英文打法", "按键字母"], f"九键一栏里是 {section}")
    check("长按" in held, f"按键字符和快捷键的九键页，5 的弹窗里没有长按：{held[:120]}")
    return f"可添加 {names}；点了第一个后 {after}"


case("ST-682", platforms="harmony",
     needs="harmonyunit:KeyboardActs 的 aThemesOwnBoardsAreDrawn、anAreaNoSceneCanBeMadeOfIsTheApps；iPhone：ThemeBoardsHarnessTests；导入的那一页手工看")(lambda d: None)


@case("ST-680", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的输入法页")
def st680(d):
    def line(im):
        return (d._node(f"keyboard-of-{im}") or {}).get("text", "")
    d.app_page("methods")
    full = line("engine-pinyin")
    d._scroll_to("method-add")
    d._tap_node("method-add")
    d._scroll_to("method-add-engine-wubi")
    d._tap_node("method-add-engine-wubi")
    time.sleep(1)
    wubi = d._node("method-engine-wubi"), line("engine-wubi")
    d.settings(pinyin_keyboard="NineKeys")
    d.app_page("methods")
    nine = line("engine-pinyin")
    d.shot("full", "输入法页，拼音用九键")
    check(full.startswith("全键盘，可换") and "九键" in full, f"拼音那一行写的是「{full}」")
    check(nine.startswith("九键，可换全键盘"), f"换成九键后写的是「{nine}」")
    check(wubi[0] and wubi[1].startswith("全键盘，可换"), f"五笔那一行写的是「{wubi[1]}」")
    return f"「{full}」，换了以后「{nine}」"


@case("ST-590", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的输入法列表",
      covers="SET-05 SET-06")
def st590(d):
    def methods():
        names = [i for i in _layout_nodes(d.hdc.layout(), "method-")]
        rows = {i: d._node(i) for i in names if not i.startswith(("method-up-", "method-remove-", "method-add", "method-undo", "method-snack"))}
        return sorted((i for i in rows if rows[i]), key=lambda i: _middle(rows[i]["bounds"])[1])
    d._home()
    d._back_home()
    d._tap_node("open-settings")
    d._scroll_to("settings-cat-methods")
    d._tap_node("settings-cat-methods")
    d._scroll_to("settings-methods")
    d._tap_node("settings-methods")
    time.sleep(1)
    before = methods()
    check(len(before) >= 2, f"列表里只有 {before}")
    last = before[-1]
    d._tap_node(last.replace("method-", "method-remove-", 1))
    # one look, then the tap: the bar goes after five seconds
    layout = d.hdc.layout()
    undo = d._node("method-undo", layout)
    check(undo, "删了没有「撤销」")
    check(not d._node(last, layout), f"{last} 还在")
    d._click(*_middle(undo["bounds"]))
    time.sleep(1)
    check(methods() == before, f"撤销后是 {methods()}，原来是 {before}")
    x, y = _middle(d._node(last)["bounds"])
    top = _middle(d._node(before[0])["bounds"])[1]
    # held first: a drag at once scrolls the page
    d.hdc.sh(f"uitest uiInput drag {x} {y} {x} {top - 60} 600")
    time.sleep(1.5)
    after = methods()
    d.shot("full", f"{last} 拖到了最上面")
    check(after[0] == last, f"拖完是 {after}")
    return f"{before} 拖成 {after}"


@case("ST-591", base="B0", mutates=True, visual=True, platforms="harmony", needs="harmony:鸿蒙的关于和开发者页",
      covers="ST-31 ST-199")
def st591(d):
    def said(id):
        return (d._node(id) or {}).get("text", "")
    def developer():
        d._home()
        d._back_home()
        d._tap_node("open-settings")
        d._scroll_to("settings-about")
        d._tap_node("settings-about")
        time.sleep(1)
        facts = {i: said(i) for i in ("about-data", "about-processor", "about-commit-time")}
        d._scroll_to("about-developer")
        d._tap_node("about-developer")
        time.sleep(1)
        return facts
    facts = developer()
    check(all(facts.values()) and re.search("档 · .*内核", facts["about-processor"]), f"关于里是 {facts}")
    check(said("dev-panics") == "引擎出错（panic）0 次", f"开发者页写 {said('dev-panics')!r}")
    d._tap_node("editor_info_inspector")
    d._back_home()
    d.open_field("url")
    time.sleep(2)
    check(d._node("keyboard"), "点了网址框，键盘没有弹出来：没有框可记")
    developer()
    d.shot("full", "开发者页：检查器开着，列出刚才那个框的信息")
    check(said("dev-field-inputPattern") == "URI (6)", f"inputPattern 是 {said('dev-field-inputPattern')!r}")
    d._tap_node("dev-logs")
    time.sleep(1.5)
    d.shot("full", "实时日志：一行一条，有 field: pattern=6")
    lines = _layout_texts(d.hdc.layout())
    check(any("field: pattern=6" in t for t in lines), f"日志里是 {lines[-6:]}")
    d._tap_node("log-clear")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(1)
    d._tap_node("editor_info_inspector")
    time.sleep(0.8)
    check(d._node("dev-field-inputPattern") is None, "检查器关了那几行还在")
    return str(facts)


@case("ST-681", base="B0-双拼", mutates=True, visual=True)
def st681(d):
    """the two ways into the 辅助码, each switched for itself: 形 on the bar, the last keys without it"""
    ways = ("候选栏显示「形」", "辅助码直接接着打")
    home(d, "通用输入")
    choose(d, "辅助码", "鹤形")
    d.tap_text(ways[1], after=0.8)
    d.sh("input swipe 540 1500 540 1200 400")
    time.sleep(0.8)
    d.shot("full", "辅助码下面三行：候选栏显示「形」开着，辅助码方式，辅助码直接接着打")
    gear(d, "双拼")
    choose(d, "双拼方案", "小鹤")

    def typed(keys):
        d.open_page("text")
        d.switch_im("双拼")
        d.clear()
        d.type(keys)
        return [c.split(" ")[0] for c in d.cands()], d.preedit(), d.screen().find(desc="辅助码", where="ime") is not None

    c, p, form = typed("ulpbf")
    d.shot("kb", "小鹤 ulpbf：「双拼」第一，编码行 shuang pin ·f，它上方写着码")
    check(c[:1] == ["双拼"] and p == "shuang pin ·f" and form, f"两个都开：{c[:4]}，编码行「{p}」，形 {form}")
    seen = {k: typed(k)[:2] for k in ("ulpbv", "ulpbkk", "ulpbfa")}
    d.open_page("text")
    d.switch_im("拼音")
    d.clear()
    d.type("shuangpinf")
    check(d.preedit() == "shuang pin ·f", f"全拼：编码行「{d.preedit()}」")
    home(d, "通用输入")
    d.tap_text(ways[0], after=0.8)
    d.tap_text(ways[1], after=0.8)
    c, p, form = typed("ulpbf")
    check("·" not in p and not form, f"两个都关：{c[:4]}，编码行「{p}」，形 {form}")
    return "；".join(f"{k} {c[:3]}「{p}」" for k, (c, p) in seen.items())


case("ST-670", platforms="ios", needs="ios:AppRestUITests 的 testThemeInformation；ThemesTests")(lambda d: None)
case("ST-671", platforms="ios", needs="ios:AppRestUITests 的 testTheAppTurned")(lambda d: None)
case("ST-672", platforms="ios", needs="ios:AppRestUITests 的 testDeveloperPage；AboutTests")(lambda d: None)
case("ST-693", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 BoardsHarness 的 aThemesMovingPictureMovesWhileItMayAndStopsWhereItIs、aMovingPictureIsMarkedThroughItsFirstLoopAndOneThatEndedTheKeyboardIsStill、theKeyboardsMovingPictureFollowsEachFieldsSettingsAndTheSceneShown、whatShowsAMovingPictureOnlyDarkensIt")(lambda d: None)

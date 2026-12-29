"""uat/19-motion-notices.md. The .md is the source of truth; each function follows its case's
前提/操作/预期."""
import io
import os
import re
import statistics
import sys
import tempfile
import time
import zipfile

from uat import PKG, Blocked, case, check


case("MN-13", base="B0-设置", needs="manual:要 TalkBack 读屏，在模拟器（google_apis 镜像带 TalkBack）或真机上手动做")(lambda d: None)
case("MN-42", base="B0-设置", needs="manual:两根手指同时按和 TalkBack 读屏，真机或手动做")(lambda d: None)


@case("MN-27", base="B0-设置", mutates=True)
def mn27(d):
    """a skin's press shrink (backspace's, to 90%) drawn with 键盘动效 on, not with it off; its press-scale and
    transition are skin_corpus.rs's"""
    s14 = sys.modules["uat_14_settings"]
    s14.appearance_tab(d, "大小与样式")
    d.switch("跟随系统深色模式", False)
    d.switch("键盘动效", True)
    p = os.path.join(tempfile.gettempdir(), f"uat-skin-press-{d.port}.bds")
    s14.baidu_skin_full(p, "uat 按下皮肤", press=True)
    s14.use_skin(d, p, "uat-skin-press.bds")

    def width(colour, held):
        # the face's span along the key's middle row: its leftmost to rightmost pixel of [colour]
        k = d.keys(refresh=True)
        pitch = int(abs(k["h"][0] - k["g"][0]))
        cx, cy = (int(v) for v in k["bksp"])
        if held:
            # past the press's transition (at most 80 ms): a screenshot right after the down shows its first frame, unshrunk
            d.touch(("down", cx, cy), ("sleep", 0.15))
        try:
            im = d.png().convert("RGB")
        finally:
            if held:
                d.touch(("up", cx, cy))
        if held:
            raw = io.BytesIO()
            im.save(raw, "PNG")
            d.shot("kb", "按住退格", png=raw.getvalue())
        # backspace is at the screen's edge: the span looked at stops there
        xs = [x for x in range(max(0, cx - pitch), min(im.width, cx + pitch))
              if sum(abs(a - b) for a, b in zip(im.getpixel((x, cy - int(pitch * 0.3))), colour)) < 60]
        return (max(xs) - min(xs) + 1) if xs else 0
    faces = s14.SKIN_FACES
    up, down = width(faces["function"], False), width(faces["pressed"], True)
    d.shot("kb", "键盘动效开着")
    s14.appearance_tab(d, "大小与样式")
    d.switch("键盘动效", False)
    try:
        d.open_page("text")
        off = width(faces["pressed"], True)
    finally:
        s14.appearance_tab(d, "大小与样式")
        d.switch("键盘动效", True)
    d.clear()
    delete_themes(d)
    d.sh("rm -f /sdcard/Download/uat-skin-press.bds")
    check(up > 0, "退格的键面找不到")
    check(0.85 <= down / up <= 0.95, f"动效开着时按住退格没缩到约九成：{down}/{up} px")
    check(off / up >= 0.97, f"动效关掉后按住退格还缩小：{off}/{up} px")
    return f"退格键面 {up} px，按住 {down} px（动效开）、{off} px（动效关）"


# ---- 宠物（MN-28、MN-31、MN-34、MN-36、MN-40；MN-29、30、32、35、37–39、41 只在 JVM 上，MN-42 手工） ----
THEME_XML = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "web", "theme-maker", "test", "testdata",
                         "from-maker.theme")
# each state a colour of its own: the pet's corner of a screenshot says which one is drawn
PET_COLORS = {"idle": (150, 0, 150), "typing": (230, 0, 0), "delete": (0, 0, 230), "enter": (0, 190, 0),
              "space": (230, 200, 0), "sleep": (40, 40, 40), "wake": (0, 200, 200)}
# slow enough for a screenshot to catch a state before it is over
PET_STATES = {"idle": (4, 4), "typing": (6, 2), "delete": (6, 2), "enter": (6, 2), "space": (6, 2), "sleep": (2, 4), "wake": (2, 2)}


def pet_sheet(state, frames, px=96):
    """[frames] frames of [px] in a row, all the state's colour, each with the state's name and its number on it"""
    from PIL import Image, ImageDraw
    im = Image.new("RGB", (px * frames, px), PET_COLORS[state])
    dr = ImageDraw.Draw(im)
    for i in range(frames):
        dr.text((i * px + 8, 8), f"{state} {i}", fill=(255, 255, 255))
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


def pet_theme(d, name, pet='<pet>', states=PET_STATES, sheet=pet_sheet):
    """a .theme of the maker's test theme renamed [name], with [pet] and [states] ({state: (frames, fps)}; pet None: no
    pet) drawn by [sheet], pushed into 下载"""
    with zipfile.ZipFile(THEME_XML) as z:
        xml = z.read("theme.xml").decode()
    xml = re.sub(r'(<theme [^>]*name=")[^"]*"', rf'\g<1>{name}"', xml, count=1)
    files = {}
    if pet is not None:
        rows = "".join(f'\n    <state name="{s}" sheet="pet-{s}.png" frames="{f}" fps="{fps}"/>' for s, (f, fps) in states.items())
        xml = xml.replace("</theme>", f"  {pet}{rows}\n  </pet>\n</theme>")
        files = {f"pet-{s}.png": sheet(s, f) for s, (f, _) in states.items()}
    p = os.path.join(tempfile.gettempdir(), f"{name}-{d.port}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml)
        for n, b in files.items():
            z.writestr(n, b)
    sys.modules["uat_14_settings"].push_download(d, p, name)


def use_theme(d, name):
    """[name] (pushed) imported and picked, the keyboard up on the test page"""
    s14 = sys.modules["uat_14_settings"]
    s14.import_theme(d, name)
    s14.appearance_tab(d, "主题")
    item = s14.custom_item(d)
    if not item:
        raise Blocked(f"导入 {name} 后主题列表里没有它")
    d.tap(item.c, 1.5)
    d.open_page("text")


def delete_themes(d):
    s14 = sys.modules["uat_14_settings"]
    s14.appearance_tab(d, "主题")
    while s14.custom_item(d):
        s14.delete_custom(d)
        s14.appearance_tab(d, "主题")


def pet_state(d, im=None, among=PET_COLORS):
    """which state's colour of [among] fills most of the keys' top-right corner (where a keyboard pet sits by default), or None"""
    x0, y0, x1, y1 = sys.modules["uat_14_settings"].kb_box(d)
    side = int(64 * d.dpx())
    px = list((im or d.png()).crop((x1 - side, y0, x1, y0 + side + int(60 * d.dpx()))).resize((40, 60)).getdata())
    near = {s: sum(1 for p in px if sum(abs(a - b) for a, b in zip(p, c)) < 60) for s, c in PET_COLORS.items() if s in among}
    best = max(near, key=near.get)
    return best if near[best] >= 60 else None


@case("MN-28", base="B0-设置", mutates=True, visual=True)
def mn28(d):
    """smoke on a device: the JVM's PetUatTest has the rest"""
    delete_themes(d)
    pet_theme(d, "uat-pet")
    use_theme(d, "uat-pet")
    check(pet_state(d) == "idle", f"选用后键盘角上不是 idle 的宠物：{pet_state(d)}")
    d.shot("kb", "宠物 idle")
    for press, want in ((lambda: d.type("q"), "typing"), (d.bksp, "delete"), (d.enter, "enter"), (d.space, "space")):
        d.step(want)
        press()
        got = pet_state(d)
        check(got == want, f"按了 {want} 的键，宠物是 {got}")
        d.shot("kb", f"宠物 {want}")
        time.sleep(3.5)
        check(pet_state(d) == "idle", f"{want} 播完没回 idle")
    d.step("空格上滑动移光标")
    d.type("nihao ")
    time.sleep(3.5)
    check(pet_state(d) == "idle", f"打完「你好」没回 idle：{pet_state(d)}")
    x, y = d.keys(refresh=True)["space"]
    p = d.dpx()
    d.touch(("down", x, y), *[("move", x - dx * p, y) for dx in range(8, 81, 12)], ("sleep", 0.2))
    slid = pet_state(d)
    d.touch(("move", x + 40 * p, y), ("up", x + 40 * p, y), ("sleep", 0.3))
    after = pet_state(d)
    check(slid == "idle" and after == "idle", f"空格上滑动移光标时宠物是 {slid}，松手后 {after}，要停在 idle")
    d.step("sleep")
    time.sleep(31)
    check(pet_state(d) == "sleep", f"30 s 不按键没睡着：{pet_state(d)}")
    d.type("a")
    check(pet_state(d) in ("wake", "typing"), f"睡着时按键没醒：{pet_state(d)}")
    d.step("收起再弹出")
    time.sleep(4)
    # a comma commits at once: the bar is back to its toolbar and its hide button (letters would leave candidates there)
    d.type(",")
    check(pet_state(d) == "typing", f"按了逗号，宠物是 {pet_state(d)}")
    d.hide_keyboard()
    # a keyboard back before its window went away was never hidden
    time.sleep(0.8)
    if d.screen().find(rid="keyboard_view", where="ime"):
        d.sh("input keyevent 4")
        time.sleep(0.8)
    check(not d.screen().find(rid="keyboard_view", where="ime"), "键盘没收起来")
    d.open_page("text")
    check(pet_state(d) == "idle", f"收起再弹出后不是 idle：{pet_state(d)}")
    delete_themes(d)


@case("MN-33", base="B0-设置", mutates=True, visual=True)
def mn33(d):
    """the system's dark mode on and off with the keyboard up: the pet still plays a key and falls asleep"""
    delete_themes(d)
    pet_theme(d, "uat-pet")
    use_theme(d, "uat-pet")

    # the dark version's keyboard is near sleep's dark grey: its corner is read for the other states only
    awake = [s for s in PET_COLORS if s != "sleep"]

    def plays(mode):
        d.step(mode)
        d.sh(f"cmd uimode night {mode}")
        time.sleep(1.5)
        d.open_page("text")
        got = pet_state(d, among=awake)
        check(got == "idle", f"night {mode} 之后宠物不是 idle：{got}")
        d.type("q")
        got = pet_state(d, among=awake)
        d.shot("kb", f"night {mode} 后按字母")
        check(got == "typing", f"night {mode} 之后按了字母，宠物是 {got}")

    # up before each switch, as the system's hide-and-show of a shown keyboard is what stopped the pet
    d.open_page("text")
    try:
        plays("yes")
        plays("no")
        d.step("sleep")
        time.sleep(31)
        check(pet_state(d) == "sleep", f"切回浅色后 30 s 不按键没睡着：{pet_state(d)}")
    finally:
        d.sh("cmd uimode night no")
    d.clear()
    delete_themes(d)


def above_state(d, left=False, among=PET_COLORS):
    """which state's colour fills most of the pet's spot standing on the keyboard's top edge, at the right or [left] end:
    a band from the keys' top up past the candidate bar, as wide as the pet"""
    x0, y0, x1, _ = sys.modules["uat_14_settings"].kb_box(d)
    side = int(40 * d.dpx())
    band = int(120 * d.dpx())
    box = (x0, y0 - band, x0 + side, y0) if left else (x1 - side, y0 - band, x1, y0)
    px = list(d.png().crop(box).resize((20, 60)).getdata())
    near = {s: sum(1 for p in px if sum(abs(a - b) for a, b in zip(p, c)) < 60) for s, c in PET_COLORS.items() if s in among}
    best = max(near, key=near.get)
    return best if near[best] >= 200 else None


@case("MN-34", base="B0-设置", mutates=True, visual=True)
def mn34(d):
    """smoke on a device: the pet stands on the keyboard's top edge at its right end (PetAboveUatTest has the rest)"""
    delete_themes(d)
    pet_theme(d, "uat-pet-above", pet='<pet place="above">')
    use_theme(d, "uat-pet-above")
    got = above_state(d)
    d.shot("full", "站在键盘上沿")
    check(got == "idle", f"键盘上沿右头不是 idle 的宠物：{got}")
    check(above_state(d, left=True) is None, "左头也有宠物的颜色")
    delete_themes(d)


@case("MN-36", base="B0-设置", mutates=True, visual=True)
def mn36(d):
    """held, the pet is dragged to the left and up, and is still there after the keyboard hides and comes back"""
    delete_themes(d)
    pet_theme(d, "uat-pet-above", pet='<pet place="above">')
    use_theme(d, "uat-pet-above")
    check(above_state(d) == "idle", f"键盘上沿右头不是 idle 的宠物：{above_state(d)}")
    x0, y0, x1, _ = sys.modules["uat_14_settings"].kb_box(d)
    p = d.dpx()
    # the pet's middle, found by its colour above the keys
    im = d.png()
    hits = [(x, y) for y in range(int(y0 - 120 * p), int(y0), 4) for x in range(int(x1 - 40 * p), int(x1), 4)
            if sum(abs(a - b) for a, b in zip(im.getpixel((x, y)), PET_COLORS["idle"])) < 60]
    check(hits, "键盘上方找不到宠物")
    x = sum(h[0] for h in hits) / len(hits)
    y = sum(h[1] for h in hits) / len(hits)
    d.step("长按拖到左边")
    # held past the long press, then to the left edge at the same height (snapped there)
    path = [("move", x - (x - x0) * i / 10, y) for i in range(1, 11)]
    d.touch(("down", x, y), ("sleep", 0.8), *path, ("sleep", 0.3), ("up", x0, y), ("sleep", 0.5))
    d.shot("full", "拖到左头")
    check(above_state(d, left=True) == "idle", f"拖完左头没有宠物：{above_state(d, left=True)}")
    check(above_state(d) is None, "拖完右头还有宠物")
    d.step("收起再弹出")
    d.hide_keyboard()
    time.sleep(0.8)
    d.open_page("text")
    check(above_state(d, left=True) == "idle", f"收起再弹出后宠物不在左头：{above_state(d, left=True)}")
    delete_themes(d)


def corner_sheet(state, frames, px=96):
    """[frames] frames of [px], only the bottom-right quarter drawn (the state's colour), the rest see-through"""
    from PIL import Image
    im = Image.new("RGBA", (px * frames, px), (0, 0, 0, 0))
    for i in range(frames):
        im.paste(PET_COLORS[state] + (255,), (i * px + px // 2, px // 2, i * px + px, px))
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


def half_sheet(state, frames, px=96):
    """[frames] frames of [px], the bottom half drawn (grey, red for tap), the top see-through: PetUatTest's halfDrawn"""
    from PIL import Image
    im = Image.new("RGBA", (px * frames, px), (0, 0, 0, 0))
    for i in range(frames):
        im.paste((230, 0, 0, 255) if state == "tap" else (128, 128, 128, 255), (i * px, px // 2, i * px + px, px))
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


def hand_pets(d):
    """MN-30's, MN-41's and MN-42's themes left in 下载 for a hand to import: only PetUatTest draws them otherwise"""
    half = {"idle": (1, 1), "tap": (1, 1)}
    pet_theme(d, "uat-pet-corner-half", pet='<pet size="56dp">', states=half, sheet=half_sheet)
    pet_theme(d, "uat-pet-bar", pet='<pet place="bar-end">', states=half, sheet=half_sheet)


def drawn_box(d, color=PET_COLORS["idle"]):
    """the bounds of [color]'s pixels in the screen's lower half, or None"""
    im = d.png()
    W, H = im.size
    step = 4
    pts = [(x, y) for y in range(H // 3, H, step) for x in range(0, W, step)
           if sum(abs(a - b) for a, b in zip(im.getpixel((x, y))[:3], color)) < 40]
    if len(pts) < 20:
        return None
    return min(p[0] for p in pts), min(p[1] for p in pts), max(p[0] for p in pts) + step, max(p[1] for p in pts) + step


def tinted(d, box, color=PET_COLORS["idle"]):
    """the share of [box]'s pixels pulled toward [color] (magenta) from grey: the pet still there, if faded"""
    im = d.png()
    px = [im.getpixel((x, y))[:3] for y in range(box[1], box[3], 4) for x in range(box[0], box[2], 4)]
    return sum(1 for c in px if c[0] - c[1] >= 35 and c[2] - c[1] >= 35) / max(len(px), 1)


def last_icon(im, top, p, x0):
    """(left, right) of the bar's last icon (⌄) right of [x0], by its pixels: Android 10's dump leaves the keyboard out"""
    W = im.size[0]
    y0, y1 = int(top + 8 * p), int(top + 32 * p)
    bg = im.getpixel((W - 2, y0))[:3]
    cols = {x for x in range(int(x0), W) for y in range(y0, y1, 2)
            if sum(abs(a - b) for a, b in zip(im.getpixel((x, y))[:3], bg)) > 80}
    if not cols:
        return None
    right = max(cols)
    left = right
    while left - 1 in cols:
        left -= 1
    return left, right


def sends(d):
    """how many times the testbed's chat page logged 发送"""
    return d.sh("logcat -d -s Testbed:I").count('"event":"send"')


@case("MN-40", base="B0-设置", mutates=True, visual=True)
def mn40(d):
    """on the testbed's chat page the pet stands over 发送: a tap on its see-through corner, or on it faded, is the app's;
    sunk into the bar it stands just inside ⌄, which stays"""
    from uat import TESTBED
    s14 = sys.modules["uat_14_settings"]

    # picked without the test page, which Android 10 (youmo29) has no browser for; one's own newest is listed first
    def chat(name):
        s14.import_theme(d, name)
        s14.appearance_tab(d, "主题")
        item = s14.custom_item(d)
        if not item:
            raise Blocked(f"导入 {name} 后主题列表里没有它")
        d.tap(item.c, 1.5)
        d.step(f"{name}：测试台 chat 页，点底部输入框")
        d.sh(f"am force-stop {TESTBED}")
        d.testbed("chat")
        d.page = d.host = d._keys = None
        time.sleep(1)
        s = d.screen()
        field = next((n for n in s.app() if n.rid == "chat_input" and n.pkg == TESTBED), None)
        check(field and any(n.rid == "chat_send" and n.pkg == TESTBED for n in s.app()), "chat 页底部没有输入框和「发送」")
        d.tap(field.c, 1.5)
        return d.screen()

    delete_themes(d)
    pet_theme(d, "uat-pet-corner", pet='<pet place="above" size="64dp">', states={"idle": (2, 2)}, sheet=corner_sheet)
    s = chat("uat-pet-corner")
    send = next((n for n in s.app() if n.rid == "chat_send"), None)
    hide = s.find(desc="收起键盘", where="ime")
    bar = d.png()
    drawn = drawn_box(d)
    d.shot("full", "宠物站在「发送」上")
    check(drawn, "键盘上方找不到宠物")
    p = d.dpx()
    x1, y1 = drawn[2], drawn[3]
    # only its bottom-right quarter is drawn
    box = (2 * drawn[0] - x1, 2 * drawn[1] - y1, x1, y1)
    check(send.b[0] <= box[0] + 12 * p and send.b[3] >= y1 - 4 * p, f"「发送」{send.b} 不在宠物 {box} 底下")
    d.step("点宠物框里透明的左下角")
    d.sh("logcat -c")
    d.tap((box[0] + 12 * p, y1 - 12 * p), 1.0)
    check(sends(d) == 1, f"点宠物透明的角没点到「发送」：记到 {sends(d)} 次")
    d.step("点宠物画出来的地方（没设功能）")
    d.tap(((drawn[0] + x1) / 2, (drawn[1] + y1) / 2), 1.0)
    check(sends(d) == 1, f"点宠物本身漏到了「发送」：记到 {sends(d)} 次")
    d.step("dumpsys input 里输入法窗口的触摸区")
    region = d.ime_touchable_region()
    check(region, "dumpsys input 里没有输入法窗口的 touchableRegion")
    # the pet's cells are the rectangles that start above its feet; the keys' and the bar's start lower
    over = [r for r in region if r[1] < y1 - 2]
    pad = 4 * p + 2
    check(over, f"触摸区没有键盘上方的宠物：{region}")
    check(all(r[0] >= drawn[0] - pad and r[2] <= x1 + pad and r[1] >= drawn[1] - pad for r in over),
          f"键盘上方的触摸区 {over} 超出了宠物画出来的 {drawn}")
    d.step("光标走到宠物身下：变淡，点它中心点到「发送」")
    s = d.screen()
    note = next((n for n in s.app() if n.rid == "chat_note"), None)
    check(note and note.b[3] <= y1, "找不到右对齐的 chat_note 框")
    d.tap(note.c, 1.2)
    faded = drawn_box(d)
    d.shot("full", "光标在宠物身下，变淡")
    check(faded is None, f"光标在宠物身下，宠物没变淡：{faded}")
    there = tinted(d, drawn)
    check(there >= 0.9, f"变淡的宠物不见了：画出来的地方只有 {there:.0%} 带它的颜色")
    d.tap(((drawn[0] + x1) / 2, (drawn[1] + y1) / 2), 1.0)
    check(sends(d) == 2, f"变淡后点宠物中心没点到「发送」：记到 {sends(d)} 次")

    d.step("沉进栏尾的宠物：站在 ⌄ 里侧，⌄ 不动")
    d.sh(f"am force-stop {TESTBED}")
    pet_theme(d, "uat-pet-sunk", pet='<pet place="above" size="64dp" offset-x="16dp" offset-y="24dp">', states={"idle": (2, 2)})
    s = chat("uat-pet-sunk")
    sunk = drawn_box(d)
    d.shot("full", "沉进栏尾，站在 ⌄ 里侧")
    check(sunk, "键盘上方找不到沉下去的宠物")
    # the bar's top is the keyboard's, where the first pet stood
    check(sunk[3] >= y1 + 16 * p, f"宠物 {sunk} 没沉进栏（键盘上沿 {y1}）")
    now = s.find(desc="收起键盘", where="ime")
    if hide:
        check(now and now.b == hide.b, f"宠物沉进来后 ⌄ 挪了：{hide.b} → {now and now.b}")
        check(-4 <= hide.b[0] - sunk[2] <= 16 * p, f"宠物右边 {sunk[2]} 没紧挨在 ⌄ 左边 {hide.b[0]} 里侧")
        # the bar's buttons (the pet's own node is taller than the bar)
        under = [n.b for n in s.ime() if n.desc and n.b[1] >= hide.b[1] - 2 and n.b[3] <= hide.b[3] + 2
                 and n.b[2] > sunk[0] + 4 and n.b[0] < sunk[2] - 4]
        check(not under, f"栏里的按钮 {under} 压在宠物 {sunk} 底下")
    else:
        was, icon = last_icon(bar, y1, p, bar.size[0] / 2), last_icon(d.png(), y1, p, sunk[2] + 2)
        check(was and icon and abs(was[0] - icon[0]) <= 2, f"宠物沉进来后 ⌄ 的图标挪了：{was} → {icon}")
        # ⌄'s icon sits mid-slot: the slot's left is about 18 dp short of it
        check(0 <= icon[0] - sunk[2] <= 40 * p, f"宠物右边 {sunk[2]} 没紧挨在 ⌄（图标 {icon}）里侧")
    d.sh(f"am force-stop {TESTBED}")
    delete_themes(d)
    hand_pets(d)


def total_pss(d):
    """the app's TOTAL PSS in KB after a GC (SIGUSR1 makes ART collect), the median of three readings"""
    out = []
    for _ in range(3):
        pid = d.sh(f"pidof {PKG}").strip()
        if pid:
            d.root(f"kill -10 {pid}")
        time.sleep(1.5)
        m = re.search(r"TOTAL(?: PSS)?:\s+(\d+)", d.sh(f"dumpsys meminfo {PKG}"))
        if m:
            out.append(int(m.group(1)))
    if not out:
        raise Blocked("dumpsys meminfo 读不出 TOTAL")
    return statistics.median(out)


@case("MN-31", base="B0-设置", mutates=True, heavy=True)
def mn31(d):
    """the same theme without and with the pet: the memory it adds within its budget + 1 MB, and 1000 keys add none"""
    heap = d.sh("getprop dalvik.vm.heapgrowthlimit").strip()
    mb = int(re.sub(r"\D", "", heap) or 0)
    budget = 3 if mb <= 192 else 6   # LowMemory.MAX_HEAP_MB, PetFrames' two budgets
    print(f"{d.serial}: MN-31 memoryClass {heap}：宠物预算 {budget} MB", flush=True)
    delete_themes(d)
    # the process grows 2–3 MB on its second theme switch, pet or not: taken before the baseline
    pet_theme(d, "uat-warm", pet=None)
    use_theme(d, "uat-warm")
    d.type("nihao")
    d.clear()
    delete_themes(d)
    pet_theme(d, "uat-nopet", pet=None)
    pet_theme(d, "uat-pet")

    def taps():
        # ⌫ on an empty field: the pet plays each time, the engine and the field take nothing in
        x, y = d.keys(refresh=True)["bksp"]
        d.adb("shell", f"for i in $(seq 1000); do input tap {x} {y}; done", timeout=1800)

    use_theme(d, "uat-nopet")
    d.type("nihao")
    d.clear()
    taps()   # warms the app up as the later rounds find it
    without = total_pss(d)
    taps()
    without_after = total_pss(d)
    delete_themes(d)
    use_theme(d, "uat-pet")
    d.type("nihao")
    d.clear()
    with_pet = total_pss(d)
    print(f"{d.serial}: MN-31 TOTAL PSS 没有宠物 {without} KB（连按 1000 下后 {without_after}），有宠物 {with_pet} KB", flush=True)
    check(with_pet - without <= (budget + 1) * 1024, f"宠物多占 {with_pet - without} KB，超过 {budget} MB + 1 MB")
    d.step("连按 1000 下")
    taps()
    after = total_pss(d)
    grew = (after - with_pet) - (without_after - without)
    print(f"{d.serial}: MN-31 有宠物连按 1000 下后 {after} KB，比没有宠物时多长 {grew} KB", flush=True)
    check(grew <= 1024, f"有宠物连按 1000 下比没有宠物时多长 {grew} KB")
    delete_themes(d)


# ---- 鸿蒙的主题按键音、特效（MN-60、MN-61） ----
def _hm_theme(tmp, name, extra=""):
    """uat-sounds-icons renamed [name], with [extra] styles and fx.png, a magenta circle, zipped in [tmp]"""
    from PIL import Image, ImageDraw
    s14 = sys.modules["uat_14_settings"]
    xml = open(os.path.join(s14.SOUNDS_ICONS, "theme.xml"), encoding="utf-8").read()
    xml = xml.replace('name="uat-sounds-icons"', f'name="{name}"', 1).replace('  <icon name="backspace"', extra + '  <icon name="backspace"', 1)
    im = Image.new("RGBA", (48, 48), (0, 0, 0, 0))
    ImageDraw.Draw(im).ellipse((0, 0, 47, 47), fill=(255, 0, 255, 255))
    png = io.BytesIO()
    im.save(png, "PNG")
    p = os.path.join(tmp, f"{name}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml)
        z.writestr("fx.png", png.getvalue())
        for n in sorted(os.listdir(s14.SOUNDS_ICONS)):
            if n.endswith((".svg", ".wav", ".ogg")) or n == "backspace.mp3":
                z.write(os.path.join(s14.SOUNDS_ICONS, n), n)
    return p


def _hm_use(d, p, name):
    """[p] imported and picked: the sheet's text"""
    d.themes_page()
    title, said = d.import_theme(p)
    check(title == f"导入主题 {name}？", f"确认框「{title}」「{said}」")
    d._tap_node("theme-sheet-ok")
    own = f"user:{name}"
    d._await(f"theme-{own}", "导入的主题")
    time.sleep(2)
    d._tap_node(f"theme-{own}")
    time.sleep(1)
    d.leave_themes()
    if not d._node("keyboard"):
        # a field tapped while the page still slid away took no focus
        d.open_field("text")
    d._await("keyboard", "键盘", 10)
    return said


def _hm_drop(d, name):
    d.themes_page()
    d.delete_theme(f"user:{name}")
    d.leave_themes()


def _hm_log(d, what, timeout=6):
    end = time.time() + timeout
    while time.time() < end:
        got = re.findall(rf"youmo: {what}: (\S+)", d.hdc.sh(f"hilog -x -D 0x5970 | grep 'youmo: {what}'"))
        if got:
            return got[-1]
        time.sleep(0.3)
    return None


@case("MN-60", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、按键音的日志")
def mn60(d):
    with tempfile.TemporaryDirectory() as tmp:
        said = _hm_use(d, _hm_theme(tmp, "uat-sounds"), "uat-sounds")
    check("带按键音" in said and "还不放" not in said, f"确认框「{said}」")
    d.settings(sound_on_keypress="Enabled")
    d.type("n", 1)
    loaded = _hm_log(d, "theme sounds")
    check(loaded == "backspace,enter,function,letter,space", f"载进来的主题声音：{loaded}")
    d.settings(key_sound_source="System")
    d.type("n", 1)
    again = _hm_log(d, "theme sounds", 3)
    check(again is None, f"跟随系统时还载了主题的声音：{again}")
    d.clear()
    _hm_drop(d, "uat-sounds")
    return f"确认框说带按键音；跟随主题载进 {loaded}；跟随系统不载"


def _hm_magenta(d, key, region_dp=60):
    """a tap on [key] and the screen right after, on the device in one go: magenta pixels around the key"""
    from PIL import Image
    places = d._key_places()
    check(key in places, f"找不到键 {key}")
    x, y = places[key]
    d.hdc.sh(f"uitest uiInput click {x} {y} & sleep 0.12; snapshot_display -f /data/local/tmp/uat-fx.jpeg >/dev/null")
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, "fx.jpeg")
        d.hdc.recv("/data/local/tmp/uat-fx.jpeg", local)
        im = Image.open(local).convert("RGB")
    r = int(region_dp * im.width / 360)
    box = im.crop((max(0, x - r), max(0, y - r), x + r, y + r))
    time.sleep(0.8)
    return sum(1 for p, g, b in box.getdata() if p > 180 and b > 180 and g < 90)


@case("MN-61", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、截屏赶在特效里")
def mn61(d):
    styles = ('  <style select="key.space:pressed" effect="ripple-image(fx.png, 200%, 600ms)"/>\n'
              '  <style select="key.function:pressed" effect="particles(fx.png, 8, 40dp, 600ms)"/>\n')
    with tempfile.TemporaryDirectory() as tmp:
        said = _hm_use(d, _hm_theme(tmp, "uat-effects", styles), "uat-effects")
    check("特效" not in said, f"确认框还说特效：「{said}」")
    space = max(_hm_magenta(d, "space") for _ in range(2))
    back = max(_hm_magenta(d, "backspace") for _ in range(2))
    d.settings(keyboard_motion=False)
    off = max(_hm_magenta(d, "space") for _ in range(2))
    d.settings(keyboard_motion=True)
    _hm_drop(d, "uat-effects")
    check(space > 50, f"空格上没有涟漪（{space} 个品红点）")
    check(back > 20, f"退格四周没有粒子（{back} 个品红点）")
    check(off < 10, f"键盘动效关掉后还有特效（{off} 个品红点）")
    return f"涟漪 {space}、粒子 {back} 个品红点；动效关掉 {off}"


def _hm_face(d, key, how, wait):
    """[how] ("click", "longClick") on [key], the screen [wait] s after on the device: the magenta around it as
    (pixels, width, centre y) px"""
    from PIL import Image
    places = d._key_places()
    check(key in places, f"找不到键 {key}")
    x, y = places[key]
    # a click's screenshot after it is let go, a long click's while held
    d.hdc.sh(f"uitest uiInput {how} {x} {y} {'&' if how == 'longClick' else ';'} sleep {wait}; "
             "snapshot_display -f /data/local/tmp/uat-fx.jpeg >/dev/null")
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, "fx.jpeg")
        d.hdc.recv("/data/local/tmp/uat-fx.jpeg", local)
        im = Image.open(local).convert("RGB")
    r = int(40 * im.width / 360)
    box = im.crop((max(0, x - r), max(0, y - r), x + r, y + r))
    w = box.width
    at = [(i % w, i // w) for i, (p, g, b) in enumerate(box.getdata()) if p > 180 and b > 180 and g < 90]
    time.sleep(1.5)
    if not at:
        return 0, 0, 0
    xs = [a[0] for a in at]
    ys = [a[1] for a in at]
    return len(at), max(xs) - min(xs) + 1, (max(ys) + min(ys)) / 2


@case("MN-77", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、截屏赶在按住和松手的淡出里")
def mn77(d):
    styles = ('  <style select="qwerty/w" transition="600ms linear"/>\n'
              '  <style select="qwerty/w:pressed" fill="#FF00FF" press-scale="85%" press-sink="4dp"/>\n')
    with tempfile.TemporaryDirectory() as tmp:
        _hm_use(d, _hm_theme(tmp, "uat-press", styles), "uat-press")
    # the key's bubble would hide its face
    d.settings(popup_on_key_press=False)
    held = _hm_face(d, "w", "longClick", 0.3)
    fading = max(_hm_face(d, "w", "click", 0) for _ in range(2))
    d.settings(keyboard_motion=False)
    flat = _hm_face(d, "w", "longClick", 0.3)
    # a screenshot can catch the key still held: a fade would be in every one of them
    gone = min(_hm_face(d, "w", "click", 0) for _ in range(3))
    d.settings(keyboard_motion=True, popup_on_key_press=True)
    d.clear()
    _hm_drop(d, "uat-press")
    check(held[0] > 0 and flat[0] > 0, f"按住时没有品红的按下样子：开 {held}、关 {flat}")
    ratio = held[1] / flat[1]
    check(0.8 <= ratio <= 0.9, f"按住时宽是不缩时的 {ratio:.2f}（应约 0.85）")
    sink = held[2] - flat[2]
    check(sink > 3, f"按住时没往下沉（中心低了 {sink} px）")
    check(fading[0] > 50, f"松手后没有淡出的按下样子（{fading[0]} 个品红点）")
    check(gone[0] < 10, f"键盘动效关掉后松手还在淡出（{gone[0]} 个品红点）")
    return f"按住宽 {held[1]}/{flat[1]} px（{ratio:.2f}），沉 {sink:.1f} px；松手淡出 {fading[0]} 点，动效关 {gone[0]}"


# ---- 鸿蒙的宠物（MN-67、MN-68、MN-69） ----
def _hm_pet_theme(tmp, name, pet="<pet>", states=PET_STATES, sheet=pet_sheet):
    """the maker's test theme renamed [name] with [pet] drawn by [sheet] (as pet_theme), zipped in [tmp]"""
    with zipfile.ZipFile(THEME_XML) as z:
        xml = z.read("theme.xml").decode()
    xml = re.sub(r'(<theme [^>]*name=")[^"]*"', rf'\g<1>{name}"', xml, count=1)
    rows = "".join(f'\n    <state name="{s}" sheet="pet-{s}.png" frames="{f}" fps="{fps}"/>' for s, (f, fps) in states.items())
    xml = xml.replace("</theme>", f"  {pet}{rows}\n  </pet>\n</theme>")
    p = os.path.join(tmp, f"{name}.theme")
    with zipfile.ZipFile(p, "w") as z:
        z.writestr("theme.xml", xml)
        for s, (f, _) in states.items():
            z.writestr(f"pet-{s}.png", sheet(s, f))
    return p


def _hm_pet_box(d, timeout=6):
    """the pet's box on the screen, px, as the keyboard last logged it (not taking touches it is in no layout dump), or None"""
    got = _hm_log(d, "pet box", timeout)
    return tuple(int(v) for v in got.split(","))[:4] if got else None


def _hm_keyboard_edge(d):
    """the keyboard's top edge on the screen (the bar's top), px, as the pet logged it"""
    got = _hm_log(d, "pet box")
    check(got is not None, "键盘没记下宠物的框")
    return int(got.split(",")[4])


def _hm_pet_state(d, box, im=None):
    """which state's colour fills most of the pet's box on a screenshot"""
    im = im or _hm_screen(d)
    x1, y1, x2, y2 = box
    px = list(im.crop((x1, y1, x2, y2)).resize((24, 24)).getdata())
    near = {s: sum(1 for p in px if sum(abs(a - b) for a, b in zip(p, c)) < 60) for s, c in PET_COLORS.items()}
    best = max(near, key=near.get)
    return best if near[best] >= 100 else None


def _hm_screen(d):
    from PIL import Image
    with tempfile.TemporaryDirectory() as tmp:
        local = os.path.join(tmp, "s.png")
        d.hdc.sh("snapshot_display -f /data/local/tmp/uat-pet.jpeg >/dev/null")
        d.hdc.recv("/data/local/tmp/uat-pet.jpeg", local)
        return Image.open(local).convert("RGB")


def _hm_keyboard_top(d):
    node = d._node("keyboard")
    check(node is not None, "找不到键盘")
    return tuple(map(int, re.findall(r"-?\d+", node["bounds"])[:4]))


@case("MN-67", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、截屏认宠物的颜色")
def mn67(d):
    with tempfile.TemporaryDirectory() as tmp:
        said = _hm_use(d, _hm_pet_theme(tmp, "uat-pet"), "uat-pet")
    check("宠物" not in said, f"确认框还说宠物：「{said}」")
    loaded = _hm_log(d, "pet", 10)
    check(loaded is not None and "idle" in loaded.split(","), f"宠物的帧没载进来：{loaded}")
    box = _hm_pet_box(d)
    check(box is not None, "键盘上没有宠物")
    kx1, ky1, kx2, ky2 = _hm_keyboard_top(d)
    check(box[2] <= kx2 and box[2] >= kx2 - (box[2] - box[0]) * 2 and box[1] >= ky1, f"宠物不在键区右上角：{box}，键盘 {kx1, ky1, kx2, ky2}")
    d.shot("kb", "宠物 idle")
    check(_hm_pet_state(d, box) == "idle", f"选用后宠物不是 idle：{_hm_pet_state(d, box)}")
    seen = {}
    for name, want in (("q", "typing"), ("backspace", "delete"), ("enter", "enter"), ("space", "space")):
        d.press(name) if name != "q" else d.type("q")
        got = _hm_pet_state(d, box)
        seen[want] = got
        check(got == want, f"按了 {want} 的键，宠物是 {got}")
        time.sleep(3.5)
        check(_hm_pet_state(d, box) == "idle", f"{want} 播完没回 idle")
    d.settings(keyboard_motion=False)
    d.open_field("text")
    box = _hm_pet_box(d, 15) or box
    time.sleep(1)
    before = _hm_pet_state(d, box)
    d.type("q")
    still = _hm_pet_state(d, box)
    d.settings(keyboard_motion=True)
    d.clear()
    _hm_drop(d, "uat-pet")
    check(before == "idle" and still == "idle", f"键盘动效关掉后宠物：按键前 {before}，按键后 {still}")
    return f"载进 {loaded}；角上 {box}；四类键 {seen}；动效关掉停在 idle"


@case("MN-68", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、长按拖动")
def mn68(d):
    d.settings(pet_actions="@1\ntap\tselect_all")
    with tempfile.TemporaryDirectory() as tmp:
        _hm_use(d, _hm_pet_theme(tmp, "uat-pet-above", '<pet place="above">'), "uat-pet-above")
    box = _hm_pet_box(d, 10)
    check(box is not None, "键盘上面没有宠物")
    kx1, ky1, kx2, ky2 = _hm_keyboard_top(d)
    edge = _hm_keyboard_edge(d)
    check(abs(box[3] - edge) <= 3, f"宠物的脚不在键盘上沿：框 {box}，键盘上沿 {edge}")
    check(abs(box[2] - kx2) <= (box[2] - box[0]), f"宠物不在右头：{box}")
    d.type("hello ")
    time.sleep(1.2)
    d._click((box[0] + box[2]) // 2, (box[1] + box[3]) // 2)
    time.sleep(0.8)
    gesture = _hm_log(d, "pet gesture", 2)
    d.press("backspace")
    d.expect_field("", msg=f"点宠物没有全选框里的字，退格没删光（宠物：{gesture}）")
    time.sleep(1.2)
    cx, cy = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
    d.hdc.sh(f"uitest uiInput drag {cx} {cy} {kx1 + 40} {cy - 120} 900")
    time.sleep(1)
    moved = _hm_pet_box(d)
    check(moved is not None and moved[0] < box[0] - (box[2] - box[0]), f"拖完宠物没到左边：{moved}")
    d.hdc.sh("hilog -r")
    d.restart("text")
    # the box is logged again once the panel is shown where the system placed it: read the last one
    time.sleep(1.5)
    after = _hm_pet_box(d, 10)
    d.settings(pet_actions="@1")
    d.clear()
    _hm_drop(d, "uat-pet-above")
    check(after is not None and abs(after[0] - moved[0]) <= 6 and abs(after[1] - moved[1]) <= 6, f"重新弹出后宠物不在拖到的地方：{moved} → {after}")
    return f"站在键盘上沿 {box}；点它全选（{gesture}）；拖到 {moved}，重新弹出还在 {after}"


@case("MN-69", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页")
def mn69(d):
    d.open_field("text")
    plain = {n["id"]: _bounds(n) for n in _hm_bar_nodes(d)}
    check(plain, "栏上没有工具栏的按钮")
    end = max(plain, key=lambda k: plain[k][2])
    with tempfile.TemporaryDirectory() as tmp:
        _hm_use(d, _hm_pet_theme(tmp, "uat-pet-bar", '<pet place="bar-end">'), "uat-pet-bar")
    d.open_field("text")
    box = _hm_pet_box(d, 10)
    check(box is not None, "候选栏右头没有宠物")
    time.sleep(0.5)
    idle = {n["id"]: _bounds(n) for n in _hm_bar_nodes(d) if "pet" not in n["id"]}
    d.shot("kb", "栏右头的宠物，工具栏")
    d.type("nihao")
    cands = d.cands()
    words = [n for n in _layout_nodes_of(d, "cand-")]
    expand = [_bounds(n) for n in _hm_nodes(d, "expand")]
    d.shot("kb", "栏右头的宠物，候选")
    d.clear()
    _hm_drop(d, "uat-pet-bar")
    check(idle.get(end) == plain[end], f"有宠物时栏最右的按钮挪了：{plain[end]} → {idle.get(end)}")
    check(box[2] <= idle[end][0] + 2, f"宠物不在 ⌄ 左边：{box}，⌄ {idle[end]}")
    under = [k for k, b in idle.items() if k != end and b[2] > box[0] and b[0] < box[2]]
    check(not under, f"压在宠物下面的按钮：{under}，宠物 {box}")
    check(expand and expand[0][2] == plain[end][2], f"候选的 ⌄ 不在最右：{expand}，工具栏的 {plain[end]}")
    check(all(r <= box[0] for r in words), f"候选压在宠物下面：候选右边 {max(words, default=0)}，宠物左边 {box[0]}")
    return f"⌄ 不动 {plain[end]}；宠物在它左边 {box}；{len(cands)} 个候选都在宠物左边"


def _hm_drag_pet(d, box, x, y):
    cx, cy = (box[0] + box[2]) // 2, (box[1] + box[3]) // 2
    d.hdc.sh(f"uitest uiInput drag {cx} {cy} {x} {y} 900")
    time.sleep(1)
    return _hm_pet_box(d)


def _hm_above(d):
    with tempfile.TemporaryDirectory() as tmp:
        _hm_use(d, _hm_pet_theme(tmp, "uat-pet-above", '<pet place="above">'), "uat-pet-above")
    box = _hm_pet_box(d, 10)
    check(box is not None, "键盘上面没有宠物")
    return box


@case("MN-70", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、长按拖动")
def mn70(d):
    d.settings(pet_actions="@1\ntap\tselect_all")
    box = _hm_above(d)
    check(_hm_log(d, "pet faded", 1) != "true", "宠物在右头就变淡了")
    # over the field's left end, where its empty lines have the cursor
    field = d._node(d.field)
    check(field is not None, "找不到输入框")
    left = int(re.findall(r"-?\d+", field["bounds"])[0])
    # up as well: from the keyboard's edge the pet does not reach the field. Before typing, after which it is no one's to
    # drag for a while (pet_touch.rs QUIET_MS)
    moved = _hm_drag_pet(d, box, left + (box[2] - box[0]) // 2, (box[1] + box[3]) // 2 - 100)
    check(moved is not None and moved[0] < box[0], f"长按拖不动宠物：{box} → {moved}")
    # the cursor goes down a line at a time till it is under it
    lines = 0
    while (faded := _hm_log(d, "pet faded", 1)) != "true" and lines < 6:
        d.press("enter")
        lines += 1
    d.shot("kb", "宠物在光标上面")
    d.type("h")
    time.sleep(1.2)
    d.hdc.sh("hilog -r")
    d._click((moved[0] + moved[2]) // 2, (moved[1] + moved[3]) // 2)
    time.sleep(0.8)
    gesture = _hm_log(d, "pet gesture", 1)
    d.press("backspace")
    kept = d.field_text()
    d.settings(pet_actions="@1")
    d.clear()
    _hm_drop(d, "uat-pet-above")
    check(faded == "true", f"宠物拖到光标上面没变淡：{faded}，框 {moved}")
    check(gesture is None, f"变淡了点它还是宠物的手势：{gesture}")
    check(kept == "\n" * lines, f"点宠物后退格，框里是「{kept}」（应是 {lines} 个换行）")
    return f"右头不淡；拖到 {moved}、光标下移 {lines} 行后变淡；点它落到框里（没有手势），退格只删掉 h"


@case("MN-71", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、长按拖动、转屏")
def mn71(d):
    box = _hm_above(d)
    kx1, _, kx2, _ = _hm_keyboard_top(d)
    w = box[2] - box[0]
    # a third of the way, clear of the cursor at the field's start
    up = _hm_drag_pet(d, box, kx1 + (kx2 - kx1) // 3, box[1] - 60)
    check(up is not None and up[0] < box[0] - w, f"竖屏拖完没到左头：{up}")
    # its touches go with it: the old place is the app's again
    d.hdc.sh("hilog -r")
    d._click((up[0] + up[2]) // 2, (up[1] + up[3]) // 2)
    time.sleep(0.8)
    tapped = _hm_log(d, "pet gesture", 2)
    check(tapped is not None and tapped.startswith("tap"), f"拖到 {up} 后点它没有反应：{tapped}")
    try:
        d.turn(True)
        d.open_field("text")
        land = _hm_pet_box(d, 10)
        lx1, _, lx2, _ = _hm_keyboard_top(d)
        d.shot("kb", "横屏，宠物在主题的位置")
        check(land is not None and land[0] > (lx1 + lx2) // 2, f"横屏的宠物不在主题的右头：{land}，键盘 {lx1}–{lx2}")
        lw = land[2] - land[0]
        moved = _hm_drag_pet(d, land, lx1 + (lx2 - lx1) // 3, land[1] - 40)
        d.shot("kb", "横屏，宠物拖到左边")
        check(moved is not None and moved[0] < land[0] - lw, f"横屏长按拖不动：{land} → {moved}")
        d.turn(False)
        d.open_field("text")
        # the turn back lays the panel out more than once
        time.sleep(2)
        back = _hm_pet_box(d, 10)
        d.turn(True)
        d.open_field("text")
        time.sleep(2)
        again = _hm_pet_box(d, 10)
    finally:
        d.turn(False)
    d.clear()
    _hm_drop(d, "uat-pet-above")
    near = lambda a, b: a is not None and b is not None and abs(a[0] - b[0]) <= 6 and abs(a[1] - b[1]) <= 6
    check(near(back, up), f"竖屏回来不在竖屏拖到的地方：{up} → {back}")
    check(near(again, moved), f"再转横屏不在横屏拖到的地方：{moved} → {again}")
    return f"竖屏拖到 {up}；横屏在主题的右头 {land}，拖到 {moved}；回竖屏 {back}；再横屏 {again}"


@case("MN-72", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、长按拖动")
def mn72(d):
    box = _hm_above(d)
    before = {n["id"]: _bounds(n) for n in _hm_bar_nodes(d)}
    check(before, "栏上没有工具栏的按钮")
    end = max(before, key=lambda k: before[k][2])
    h = box[3] - box[1]
    sunk = _hm_drag_pet(d, box, (box[0] + box[2]) // 2, (box[1] + box[3]) // 2 + h // 2)
    time.sleep(0.5)
    after = {n["id"]: _bounds(n) for n in _hm_bar_nodes(d)}
    d.shot("kb", "宠物沉进栏头")
    d.clear()
    _hm_drop(d, "uat-pet-above")
    check(sunk is not None and sunk[3] > box[3], f"宠物没沉进栏：{box} → {sunk}")
    check(after.get(end) == before[end], f"栏最右的按钮挪了：{before[end]} → {after.get(end)}")
    under = [k for k, b in after.items() if k != end and b[2] > sunk[0] and b[0] < sunk[2]]
    check(not under, f"压在宠物下面的按钮：{under}，宠物 {sunk}")
    return f"沉到 {sunk}；{end} 不动；其余 {len(after) - 1} 个都在它左边"


def _bounds(n):
    return tuple(map(int, re.findall(r"-?\d+", n["bounds"])[:4]))


def _hm_bar_nodes(d):
    """the idle toolbar's buttons in the layout"""
    from uat import _layout_nodes
    return [n for n in _layout_nodes(d.hdc.layout(), "bar-").values() if n["id"] != "bar-sum"]


def _hm_nodes(d, prefix):
    from uat import _layout_nodes
    return list(_layout_nodes(d.hdc.layout(), prefix).values())


def _layout_nodes_of(d, prefix):
    """the right edges of the nodes whose id starts with [prefix]"""
    from uat import _layout_nodes
    return [int(re.findall(r"-?\d+", n["bounds"])[2]) for n in _layout_nodes(d.hdc.layout(), prefix).values()]


# ---- iOS 的主题按键音、按键特效和宠物（XCUITest 和 ffi-ios 的单测） ----
case("MN-62", platforms="ios", needs="manual:iOS 听主题按键音；选哪个声音见 ffi-ios fx_door::tests，载入看键盘日志")(lambda d: None)
case("MN-78", platforms="ios", needs="manual:iOS 选内置主题奶油听按键音，看键盘日志 youmo theme sounds")(lambda d: None)
case("MN-06", platforms="harmony", needs="manual:鸿蒙各种状态下看提示条在键盘上方，截图；位置由 ffi-ohos bar 测试和 ArkTS NoticePlace 断言")(lambda d: None)
case("MN-79", platforms="harmony", needs="manual:鸿蒙按着键时收起键盘、再弹出后点宠物；收起时清掉按着的键由 ffi-ohos pet 测试断言")(lambda d: None)
case("MN-63", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testThemeEffects，ffi-ios fx_door::tests")(lambda d: None)
case("MN-64", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testThemePet，ffi-ios pet_door::tests")(lambda d: None)
case("MN-65", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testThemePet，ffi-ios pet_door::tests")(lambda d: None)
case("MN-66", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testThemePetAbove，ffi-ios pet_door::tests")(lambda d: None)
case("MN-73", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testThemePressMotion")(lambda d: None)
case("MN-74", platforms="ios", needs="manual:iOS 开 VoiceOver 试宠物的动作；逻辑见 ffi-ios pet_door::tests")(lambda d: None)
case("MN-75", platforms="ios", needs="ios:ffi-ios pet_door::tests 的 a_screen_reader_runs_the_gestures_and_its_own_command_is_no_typing")(lambda d: None)
case("MN-103", platforms="ios", needs="iosunit:MotionHarnessTests 的 testABubbleRisesInFadesOutAndNeverWaitsForTheLast、testALongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce、testAPopupLetGoWhileItComesKeepsItsSize")(lambda d: None)
case("MN-104", platforms="ios", needs="iosunit:MotionHarnessTests 的 testTheOneHandedKeysSlideOverAndWidenBack，ffi-ios style_door::tests")(lambda d: None)
case("MN-105", platforms="ios", needs="iosunit:MotionHarnessTests 的 testThePetIsAwayWhileAPanelIsOpen、testAKeyRunsThePetsWaitingTapFirst、testATapThatChangesTheBoardLeavesTheFingerToTheOldOne、testAFingerDownAsTheKeyboardGoesIsForgotten，ffi-ios pet_door::tests")(lambda d: None)
case("MN-102", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 KeysHarness 的 aBubbleRisesInAndFadesOutAndNeverWaitsForTheLast、aLongPressGrowsOutOfItsKeyAndStillnessTakesItAtOnce、aPopupLetGoWhileItComesFadesFromWhereItWas、aFadingBubblesVariablesAreNoLongerFollowed、aTurnedTextsShadowStaysWithItAsItGrows")(lambda d: None)
case("MN-76", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testPetCard，board swipe_editor_tests")(lambda d: None)


@case("MN-100", base="B0", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的提示条",
      covers="MN-01")
def mn100(d):
    d.open_field("text")
    # typed as letters: after Chinese the words it goes on with are over the bar
    d.type("hello")
    d.press("enter")
    d.bar("cursor_move")
    d._await("edit-panel", "文本编辑面板", 5)
    top = _bounds(d._node("title"))[1]
    d._tap_node("edit-select_all")
    d._tap_node("edit-copy")
    copied, end = None, time.time() + 4
    while copied is None and time.time() < end:
        copied = d._node("said")
    d.shot("kb", "已复制，在键盘上方")
    time.sleep(3)
    gone = d._node("said") is None
    d._tap_node("title-back")
    d.clear()
    d.type("shi")
    word = d.cands()[1]
    d.hold(2)
    d.menu_tap("固定首位")
    # the notice with 撤销 stays 3 s: long enough to see that the tap takes it away
    t0 = time.time()
    said = d._node("said")
    check(said is not None, "固定后没有提示")
    x1, y1, x2, y2 = _bounds(said)
    d._click((x1 + x2) // 2, (y1 + y2) // 2)
    time.sleep(0.4)
    left = d._node("said")
    took = time.time() - t0
    if took > 2.8:
        raise Blocked(f"点一下、再看用了 {took:.1f} s，分不清是点掉的还是自己走的")
    d.type("")
    pinned = d.cands()[:2]
    check(copied is not None and "已复制" in copied["text"], f"复制后的提示 {copied}")
    check(_bounds(copied)[3] <= top + 2, f"提示 {_bounds(copied)} 盖住了栏（上沿 {top}）")
    check(gone, "不碰它，3 秒后提示还在")
    check(left is None, f"点了一下提示还在：{left}")
    check(pinned[0] == word, f"固定的「{word}」不在第一个：{pinned}")
    # its line is the button's edge, no gap where a tap is only the notice's
    d.hold(2)
    d.menu_tap("固定首位")
    undo = d._node("undo-act")
    check(undo is not None, "再固定一个，提示上没有「撤销」")
    x1, y1, _, y2 = _bounds(undo)
    d._click(x1 + 1, (y1 + y2) // 2)
    time.sleep(0.6)
    d.type("")
    back = d.cands()[:2]
    check(back == pinned, f"点「撤销」左边那条线，候选是 {back}，没换回 {pinned}")
    return f"「{copied['text']}」下沿 {_bounds(copied)[3]}，栏上沿 {top}；点一下就收（{took:.1f} s），固定的还在 {pinned}"


def _hm_corner_sheet(state, frames, px=96):
    """a pet drawn only in its bottom right quarter"""
    from PIL import Image
    im = Image.new("RGBA", (px * frames, px), (0, 0, 0, 0))
    for i in range(frames):
        im.paste((*PET_COLORS[state], 255), (i * px + px // 2, px // 2, (i + 1) * px, px))
    out = io.BytesIO()
    im.save(out, "PNG")
    return out.getvalue()


@case("MN-101", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的主题页、长按拖动",
      covers="MN-40")
def mn101(d):
    name = "uat-pet-corner"
    with tempfile.TemporaryDirectory() as tmp:
        _hm_use(d, _hm_pet_theme(tmp, name, '<pet place="above" size="64dp">', {"idle": (2, 2)}, _hm_corner_sheet), name)
    d.testbed("chat", "chat_clear")
    d.type("hao ")
    box = _hm_pet_box(d, 10)
    send = _bounds(d._node("chat_send"))
    check(box is not None, "键盘上面没有宠物")
    # held by what is drawn, and so moved that its see-through corner stands over the button
    w, h = box[2] - box[0], box[3] - box[1]
    sx, sy = (send[0] + send[2]) // 2, (send[1] + send[3]) // 2
    d.hdc.sh(f"uitest uiInput drag {box[2] - w // 4} {box[3] - h // 4} {sx + w // 2} {sy + h // 2} 900")
    time.sleep(1)
    now = _hm_pet_box(d)
    d.shot("full", "宠物的透明角盖在「发送」上")
    corner = now[0] + w // 4, now[1] + h // 4
    check(send[0] < corner[0] < send[2] and send[1] < corner[1] < send[3], f"宠物拖到 {now}，透明的角没盖住「发送」{send}")
    sends = lambda: len([e for e in d.testbed_log("chat_clear") if e.get("event") == "send"])
    d._click(*corner)
    time.sleep(0.8)
    through = sends()
    # the drawn quarter over the button
    d.hdc.sh(f"uitest uiInput drag {now[2] - w // 4} {now[3] - h // 4} {sx} {sy} 900")
    time.sleep(1)
    drawn = _hm_pet_box(d)
    check((drawn[0] + drawn[2]) // 2 < sx < drawn[2] and (drawn[1] + drawn[3]) // 2 < sy < drawn[3],
          f"宠物拖到 {drawn}，画出来的那块没盖住「发送」{send}")
    d.type("hao ")
    d.expect_field("好")
    d._click(sx, sy)
    time.sleep(0.8)
    painted = sends()
    kept = d._node("keyboard") is not None
    # the testbed is still in front
    d.restart("text")
    _hm_drop(d, name)
    check(through == 1, f"点宠物透明的角，「发送」记到 {through} 次")
    check(painted == 1, f"点宠物画出来的地方漏到了「发送」：{painted} 次")
    check(kept, "键盘收起来了")
    return f"透明的角点到「发送」，画出来的地方点不到；宠物 {now}，「发送」{send}"

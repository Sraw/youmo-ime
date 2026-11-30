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
    transition are BaiduClassicTest's"""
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
    hide = s.find(desc="隐藏键盘", where="ime")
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
    now = s.find(desc="隐藏键盘", where="ime")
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

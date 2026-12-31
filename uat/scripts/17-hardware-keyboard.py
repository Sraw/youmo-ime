"""uat/17-hardware-keyboard.md (实体键盘): on every device of a run (each an emulator), whose USB
keyboard is uat/tools/emu-keyboard.sh's uinput one (B0-实体 plugs it in; the script refuses a non-emulator).
"按 X" is a key of that keyboard (Device.kb). The .md is the source of truth."""
import re
import time

from uat import (PKG, Blocked, Fail, add_im, case, check, choose, gear, grouped_keys, has_keyboard_code, home,
                 pinyin_keyboard, shuangpin_keyboard)

MANUAL_NO_CURSOR = ("manual:要一个不告诉输入法光标位置的应用（终端、游戏、自绘编辑器）；模拟器上没有，"
                    "测试页和系统应用都告诉光标")
BUTTON = "显示屏幕键盘"


def typ(d, text, after=0.5):
    d.kb("type", text)
    time.sleep(after)


def key(d, *names, after=0.5):
    d.kb("key", *names)
    time.sleep(after)


def combo(d, *names, after=0.5):
    d.kb("combo", *names)
    time.sleep(after)


def soft(s):
    return bool(s.find(rid="keyboard_view", where="ime"))


def floating(s):
    """the window by the cursor: its nodes (no resource id, outside the touch keyboard and the
    navigation bar)"""
    kb = s.find(rid="keyboard_view", where="ime")
    nav = s.find(rid="input_method_navigation_bar_view", where="ime")
    out = []
    for n in s.ime():
        if n.rid or not (n.text or n.desc):
            continue
        if kb and n.b[1] >= kb.b[1] - 5 or nav and n.b[1] >= nav.b[1]:
            continue
        out.append(n)
    return out


def fcands(s):
    """the floating window's candidates, without their number"""
    return [re.sub(r"^\d+", "", n.text) for n in floating(s) if n.clickable and re.match(r"^\d+\S", n.text or "")]


def fcand_nodes(s):
    return [n for n in floating(s) if n.clickable and re.match(r"^\d+\S", n.text or "")]


# the temporary modes' labels are keyToLabel's ("1. ", "A-1. "), shown in the same text as the word
TEMP_LABEL = r"^(?:[CASM]-)*\d+\.\s*"


def tcand_nodes(s):
    return [n for n in floating(s) if n.clickable and re.match(TEMP_LABEL + r"\S", n.text or "")]


def tcands(s):
    """the floating window's candidates in quick input / Unicode, without their label and the comment
    after them (the phrase's key, \\alpha, the character's name: LabeledCandidateItemUi appends it)"""
    return [re.sub(r"\s+[\\:A-Za-z_\- ]+$", "", re.sub(TEMP_LABEL, "", n.text)) for n in tcand_nodes(s)]


def fpre(s):
    """the floating window's code (pinyin) line"""
    t = [n.text for n in floating(s) if n.text and not n.clickable]
    return t[0] if t else ""


def button(s):
    return s.find(desc=BUTTON, where="ime")


def field_text(d):
    return d.field_text() or ""


def back_on_screen(d, timeout=6):
    d.wait(lambda s: soft(s), timeout, what="the touch keyboard")


@case("HK-01", base="B0-实体")
def hk01(d):
    typ(d, "ni")
    s = d.screen()
    check(not soft(s), "按 n i 后屏幕键盘没收起")
    c, p = fcands(s), fpre(s)
    check(p == "ni", f"小窗的拼音是「{p}」")
    check("你" in c[:3], f"小窗的候选 {c[:6]}")
    b, f = button(s), d.field(s)
    check(b, "小窗上没有键盘图标")
    right = max(n.b[2] for n in fcand_nodes(s))
    check(b.b[0] >= right - 5, f"键盘图标不在右端：图标 {b.b}，候选到 {right}")
    check(f and abs(b.b[1] - f.b[3]) < 300, f"小窗不在光标附近：小窗 {b.b}，框 {f.b if f else None}")
    return f"屏幕键盘收起；小窗 `{p}` {c[:4]}，右端键盘图标"


@case("HK-03", base="B0-实体", mutates="learn")
def hk03(d):
    typ(d, "ni ")
    key(d, "ESC")
    s = d.screen()
    fl = floating(s)
    b, f = button(s), d.field(s)
    check(b and len(fl) == 1, f"Esc 后光标旁不只一个键盘图标：{[(n.text, n.desc) for n in fl]}")
    check(f.b[1] - 10 <= b.c[1] <= f.b[3] + 10, f"图标不和光标同一行：图标 {b.b}，框 {f.b}")
    check(b.b[0] > f.b[0] + 30, f"图标不在光标右边：图标 {b.b}，框 {f.b}")
    d.tap(b.c, 1.0)
    back_on_screen(d)
    d.type("hao")
    c = d.cands()
    check("好" in c[:4], f"屏幕键盘上打 hao，候选 {c[:5]}")
    d.pick("好")
    typ(d, "a")
    s = d.screen()
    check(not soft(s), "再按实体字母，屏幕键盘没收起")
    key(d, "ESC")
    return f"只剩图标 {b.b}（框 {f.b}）；点它屏幕键盘回来，打出「{field_text(d)}」；再按字母又收起"


@case("HK-03a", base="B0-实体", needs=MANUAL_NO_CURSOR)
def hk03a(d):
    pass


@case("HK-03b", base="B0-实体", needs=MANUAL_NO_CURSOR)
def hk03b(d):
    pass


def drag(d, b, to):
    x, y = b.c
    tx, ty = to
    steps = [("down", x, y), ("sleep", 0.15)]
    for i in range(1, 9):
        steps += [("move", x + (tx - x) * i // 8, y + (ty - y) * i // 8), ("sleep", 0.03)]
    steps += [("sleep", 0.2), ("up", tx, ty)]
    d.touch(*steps)
    time.sleep(0.8)


def lone_button(d):
    """the keyboard button alone by the cursor (typed and committed, the suggestions closed)"""
    typ(d, "ni ")
    key(d, "ESC")
    s = d.screen()
    b = button(s)
    if not b:
        raise Fail(f"光标旁没有键盘图标：{[(n.text, n.desc) for n in floating(s)]}")
    return s, b


@case("HK-03c", base="B0-实体", mutates=True)
def hk03c(d):
    s, b = lone_button(d)
    f = d.field(s)
    to = (b.c[0], f.b[3] + 200)
    drag(d, b, to)
    s = d.screen()
    b1 = button(s)
    check(not soft(s), "拖图标松手后屏幕键盘弹出来了")
    check(b1 and abs(b1.c[1] - to[1]) < 40, f"图标没停在拖到的地方：{b1.b if b1 else None}，拖到 {to}")
    dx, dy = b1.c[0] - b.c[0], b1.c[1] - b.c[1]
    typ(d, "abc")
    key(d, "ENTER")
    key(d, "ESC")
    s = d.screen()
    b2 = button(s)
    moved = b2 and b2.c[0] - b.c[0]
    check(b2 and abs(b2.c[1] - b1.c[1]) < 40 and moved > 30,
          f"打字后图标没和光标保持距离：先 {b1.b}，后 {b2.b if b2 else None}")
    d.open_page("long")
    lone_button(d)
    s = d.screen()
    b3, f3 = button(s), d.field(s)
    check(b3 and f3.b[1] - 10 <= b3.c[1] <= f3.b[3] + 10, f"到「长文本」后图标没回到光标右边：{b3.b if b3 else None}，框 {f3.b}")
    return f"拖到 {b1.b}（偏移 {dx},{dy}）；打字后 {b2.b}；长文本里 {b3.b}"


@case("HK-03d", base="B0-实体", mutates=True)
def hk03d(d):
    s, b = lone_button(d)
    f = d.field(s)
    to = (b.c[0], f.b[3] + 200)
    drag(d, b, to)
    b1 = button(d.screen())
    if not b1:
        raise Fail("拖过之后没有图标")
    d.tap(b1.c, 1.0)
    back_on_screen(d)
    typ(d, "a")
    key(d, "ESC")
    s = d.screen()
    b2 = button(s)
    check(not soft(s), "按实体字母后屏幕键盘没收起")
    check(b2 and abs(b2.c[1] - b1.c[1]) < 40, f"图标回到了 {b2.b if b2 else None}，不是拖过去的 {b1.b}")
    return f"拖到 {b1.b}；叫出再收起后 {b2.b}"


@case("HK-29", base="B0-实体")
def hk29(d):
    d.sh("am force-stop com.android.settings; am force-stop com.google.android.settings.intelligence; "
         "am start -W -a android.settings.SETTINGS")
    time.sleep(1.5)
    s = d.screen()
    sb = s.find(text="搜索设置") or next((n for n in s.app() if "搜索" in (n.text or n.desc)), None)
    if not sb:
        raise Blocked(f"设置首页没有搜索框：{s.texts()[:8]}")
    d.tap(sb.c, 1.5)
    e = d.wait(lambda s: next((n for n in s.app() if n.cls.endswith("EditText") and n.focused), None), 8,
               what="设置的搜索框")
    try:
        return search_box(d, e)
    finally:
        d.sh("am force-stop com.android.settings; am force-stop com.google.android.settings.intelligence")


def search_box(d, e):
    d.wait(lambda s: soft(s), 6, what="屏幕键盘")
    typ(d, "ni ")
    s = d.screen()
    t = next((n.text for n in s.app() if n.cls.endswith("EditText") and n.focused), "")
    check(not soft(s), "在设置的搜索框里按 n i 空格，屏幕键盘没收起")
    check(t == "你", f"设置的搜索框里是「{t}」")
    # no Esc first: a search box offers no 联想 to close, so the app takes the Esc and the box loses focus
    d.tap(e.c, 1.0)
    ok = False
    try:
        back_on_screen(d, 4)
        ok = True
    except Blocked:
        pass
    check(ok, "点设置的搜索框，屏幕键盘没回来")
    return f"按 n i 空格「{t}」，屏幕键盘收起；点框回来"


@case("HK-30", base="B0-实体", needs="manual:要分屏（上面测试页、下面设置）再点回上面的窗口；模拟器上手动摆（最近任务里点应用图标→分屏）")
def hk30(d):
    pass


@case("HK-17", base="B0-实体")
def hk17(d):
    others = [x for x in d.sh("ime list -s").split() if x and PKG not in x]
    if not others:
        raise Blocked("设备上没有别的输入法")
    pid0 = d.sh(f"pidof {PKG}").strip()
    typ(d, "a")
    key(d, "ESC")
    d.sh("logcat -c")   # only a crash from this case counts, not one left by an earlier case
    combo(d, "META", "SPACE", after=1.2)
    cur = d.sh("settings get secure default_input_method").strip()
    pid1 = d.sh(f"pidof {PKG}").strip()
    # the second grep prints the "Process: <pkg>" line: anything printed is our crash
    crash = bool(d.sh(f"logcat -d -t 300 | grep -A2 'FATAL EXCEPTION' | grep -m1 {PKG} || true").strip())
    d.sh(f"ime set {PKG}/org.fcitx.fcitx5.android.input.FcitxInputMethodService")
    check(pid1 and pid1 == pid0 and not crash, f"按 Meta+空格 后输入法进程 {pid0} → {pid1}，崩溃 {crash}")
    return f"Meta+空格 后当前输入法 {cur.split('/')[0]}；幽默没报错"


@case("HK-24", base="B0-实体", page="password")
def hk24(d):
    typ(d, "abc123")
    s = d.screen()
    t = d.field_text(s) or ""
    check(len(t) == 6, f"框里「{t}」")
    check(not fcands(s) and not fpre(s), f"有候选窗：`{fpre(s)}` {fcands(s)[:3]}")
    combo(d, "CTRL", "SPACE", after=0.8)
    typ(d, "ni")
    c = fcands(d.screen())
    check(c and c[0] == "你", f"Ctrl+空格 后打 ni，候选窗 {c[:3]}")
    key(d, "SPACE")
    combo(d, "CTRL", "SPACE", after=0.8)
    typ(d, "d")
    for _ in range(6):
        t = d.field_text(d.screen()) or ""
        if len(t) >= 8:
            break
        time.sleep(0.4)
    check(t == "abc123你d", f"框里「{t}」")
    d.open_page("text")
    typ(d, "ni")
    c2 = fcands(d.screen())
    check(c2 and c2[0] == "你", f"「普通文本」框打 ni，候选窗 {c2[:3]}")
    return f"框里「{t}」；Ctrl+空格 后候选窗 {c[:2]}，普通框仍是拼音"


case("HK-33", base="B0-实体", needs="manual:要一个输入框在屏幕最顶上的应用（候选窗贴屏幕顶）；测试页的框不够高，手动跑")(lambda d: None)




def tip_seen(d, timeout=1.5, text="全角标点"):
    """the engine's tip (by default the one about full-width punctuation), waited for; its text, else None"""
    end = time.time() + timeout
    while time.time() < end:
        n = d.screen().find(contains=text, where="all")
        if n:
            return n.text
        time.sleep(0.1)
    return None


@case("HK-35", base="B0-实体", mutates=True)
def hk35(d):
    typ(d, "a")   # the touch keyboard away first
    key(d, "ESC")
    d.step("Ctrl+. 后马上打字")
    # the 1 s tip is shorter than the reads around the key, so it is lengthened as accessibility asks (5 s); restored after
    was = d.sh("settings get secure accessibility_non_interactive_ui_timeout_ms").strip()
    d.sh("settings put secure accessibility_non_interactive_ui_timeout_ms 5000")
    try:
        time.sleep(0.5)   # the setting reaches the app's AccessibilityManager
        t0 = time.time()
        combo(d, "CTRL", "DOT", after=0)
        t1 = tip_seen(d)
        typ(d, "n", after=0.3)   # its way out (the slide)
        gone1 = tip_seen(d, 0.1) is None
        late = time.time() - t0
    finally:
        if was.isdigit():
            d.sh(f"settings put secure accessibility_non_interactive_ui_timeout_ms {was}")
        else:
            d.sh("settings delete secure accessibility_non_interactive_ui_timeout_ms")
    if t1 and gone1 and late >= 4.5:
        # its 5 s could have run out by now: a pass would not show typing put it away
        raise Blocked(f"按下 Ctrl+. 后 {late:.1f} 秒才看完提示，延长到 5 秒的超时也可能已经收起它")
    time.sleep(0.5)   # the setting gone back to the app
    key(d, "ESC")
    d.step("Ctrl+. 后不打字")
    t0 = time.time()
    combo(d, "CTRL", "DOT", after=0)
    t2 = tip_seen(d)
    # said for 1 s, not a failure's 2 s: looked at 1.6 s from the shortcut, the tip is gone while a failure's is not
    time.sleep(max(0.0, t0 + 1.6 - time.time()))
    gone2 = tip_seen(d, 0.1) is None
    late2 = time.time() - t0
    if t2 and gone2 and late2 >= 1.95:
        # a failure's 2 s could have run out too: a pass would not tell the tip from one
        raise Blocked(f"按下 Ctrl+. 后 {late2:.1f} 秒才看完第二次提示，2 秒的出错提示也会收起")
    combo(d, "CTRL", "DOT", after=0)
    t3 = tip_seen(d)
    check(t1, "第一次 Ctrl+. 没有提示")
    check(gone1, f"打了 n 提示「{t1}」还在")
    check(t2 and t2 != t1, f"第二次 Ctrl+. 的提示「{t2}」（第一次「{t1}」）")
    check(gone2, f"不打字约 {late2:.1f} 秒后提示「{t2}」还在")
    check(t3 == t1, f"第三次 Ctrl+. 的提示「{t3}」，和第一次「{t1}」不同")
    return f"「{t1}」→「{t2}」→「{t3}」，打字那次 {late:.1f} 秒内看完"


def hclear(d):
    """the field emptied by this keyboard's Backspace: the touch keyboard, which d.clear() uses, is away"""
    key(d, *["BACKSPACE"] * 6)


def away(d):
    """the touch keyboard put away by a key of this keyboard, nothing left typed"""
    typ(d, "a")
    key(d, "ESC")
    hclear(d)


@case("HK-36", base="B0-实体")
def hk36(d):
    away(d)
    combo(d, "CTRL", "SHIFT", "F", after=0)
    t1 = tip_seen(d, text="繁")
    typ(d, "guojia")
    c1 = fcands(d.screen())
    key(d, "SPACE")
    f1 = field_text(d)
    hclear(d)
    combo(d, "CTRL", "SHIFT", "F", after=0)
    t2 = tip_seen(d, text="简")
    typ(d, "guojia ")
    f2 = field_text(d)
    check(t1, "第一次 Ctrl+Shift+F 光标旁没有繁體的提示")
    check("國家" in c1[:3], f"繁體下 guojia 的候选 {c1[:5]}")
    check(f1 == "國家", f"繁體下上屏「{f1}」")
    check(t2, "第二次 Ctrl+Shift+F 没有切回简体的提示")
    check(f2 == "国家", f"切回简体后上屏「{f2}」")
    return f"「{t1}」→「{f1}」；「{t2}」→「{f2}」"


# Android's window manager consumes every key pressed with Meta before an input method sees it: Super+` and Super+; asserted on the JVM
@case("HK-37", base="B0-实体")
def hk37(d):
    away(d)
    combo(d, "META", "GRAVE", after=0)
    t = tip_seen(d, text="快速输入")
    p = fpre(d.screen())
    f0 = field_text(d)
    typ(d, "ni ")
    f = field_text(d)
    check(not t, f"按 Super+` 光标旁出了「{t}」")
    check(not p and f0 == "", f"Super+` 后小窗「{p}」框「{f0}」")
    check(f == "你", f"之后 ni 空格 上屏「{f}」")
    return f"Super+` 后没有快速输入，小窗「{p}」框「{f0}」；再打「{f}」"


@case("HK-39", base="B0-实体")
def hk39(d):
    away(d)
    combo(d, "CTRL", "ALT", "SHIFT", "U", after=0)
    t = tip_seen(d, text="Unicode")
    typ(d, "degree")
    s = d.screen()
    c = tcands(s)
    nodes = tcand_nodes(s)
    labels = [n.text for n in nodes][:3]
    combo(d, "ALT", "1")
    f = field_text(d)
    hclear(d)
    typ(d, "shi")
    py = fcand_nodes(d.screen())
    hclear(d)
    check(len(py) > 1 and py[0].b[1] == py[1].b[1] and py[0].b[0] < py[1].b[0],
          f"之后拼音候选不是横排 {[n.b[:2] for n in py[:3]]}")
    check(t, "按 Ctrl+Alt+Shift+U 光标旁没有「Unicode：」")
    check(any("°" in x for x in c), f"degree 的候选 {c[:5]}")
    check(labels and all(x.startswith("A-") for x in labels), f"标号不是 Alt 加数字 {labels}")
    # 方向「自动」: the Unicode list asks for vertical, pinyin stays horizontal
    check(len(nodes) > 1 and all(a.b[1] < b.b[1] and abs(a.b[0] - b.b[0]) < 5 for a, b in zip(nodes, nodes[1:])),
          f"Unicode 候选不是竖排 {[n.b[:2] for n in nodes[:3]]}")
    check(f and c and f in c[0], f"Alt+1 上屏「{f}」，第一个候选 {c[:1]}")
    return f"「{t}」{labels}，Alt+1 →「{f}」"


@case("HK-40", base="B0-实体")
def hk40(d):
    away(d)
    combo(d, "CTRL", "SHIFT", "U")
    typ(d, "4f60 ")
    f = field_text(d)
    hclear(d)
    typ(d, "ni")
    p = fpre(d.screen())
    key(d, "ESC")
    check(f == "你", f"4f60 空格 后框里「{f}」")
    check(p == "ni", f"之后打 ni，小窗的拼音是「{p}」")
    return f"「{f}」；之后拼音 `{p}`"


@case("HK-41", base="B0-实体")
def hk41(d):
    away(d)
    im0 = d.sh("settings get secure default_input_method").strip()
    shown = []
    for k in (("CTRL", "SEMI"), ("META", "SPACE")):
        combo(d, *k, after=0.8)
        shown += [n.text or n.desc for n in floating(d.screen())]
    im1 = d.sh("settings get secure default_input_method").strip()
    d.sh(f"ime set {PKG}/org.fcitx.fcitx5.android.input.FcitxInputMethodService")
    typ(d, "ni ")
    f = field_text(d)
    # the keyboard icon by the cursor may stay; a list or an input method's name may not
    shown = [x for x in shown if x != BUTTON]
    check(not shown, f"按下后光标旁出现 {shown[:5]}")
    check(im1 == im0, f"输入法 {im0.split('/')[0]} → {im1.split('/')[0]}")
    check(f == "你", f"之后 ni 空格 上屏「{f}」")
    return f"两个快捷键后光标旁什么也没有，输入法没变；再打「{f}」"


@case("HK-42", base="B0-实体")
def hk42(d):
    away(d)
    # the system takes it (as Super+`, HK-37): what is checked is that nothing reaches the pinyin
    combo(d, "META", "J", after=0)
    p = fpre(d.screen())
    f0 = field_text(d)
    typ(d, "ni ")
    f = field_text(d)
    check(not p, f"Super+J 后小窗的拼音是「{p}」")
    check(f0 == "", f"Super+J 后框里「{f0}」")
    check(f == "你", f"之后 ni 空格 上屏「{f}」")
    return f"Super+J 后小窗「{p}」框「{f0}」；再打「{f}」"


def show_touch(d, must=True):
    """the toolbar's 显示屏幕键盘, as HK-43 to HK-45 bring the touch keyboard up under a hardware one;
    not must: absent is fine (the touch keyboard already up)"""
    s = d.screen()
    b = s.find(desc=BUTTON, where="ime") or s.find(text=BUTTON, where="ime")
    if b:
        d.tap(b.c, 1.0)
    elif must:
        raise Blocked("工具栏上没有「显示屏幕键盘」")


def to_14(d):
    """拼音's 键盘 set to 14 键, back on the test page"""
    d.hide_keyboard()
    pinyin_keyboard(d, "14 键")
    d.open_page("text")


@case("HK-43", base="B0-实体", mutates=True)
def hk43(d):
    to_14(d)
    away(d)
    typ(d, "nihao")
    c = fcands(d.screen())
    key(d, "SPACE")
    f1 = field_text(d)
    hclear(d)
    typ(d, "nih")
    show_touch(d)
    grouped_keys(d, "as")
    f2 = field_text(d)
    check(c[:1] == ["你好"], f"实体键盘 nihao 的候选 {c[:4]}")
    check(f1 == "你好", f"空格上屏「{f1}」")
    check(f2 is not None and f2.startswith("nih") and not has_keyboard_code(f2), f"点屏幕上的 AS 后框里「{f2}」")
    return f"「{f1}」；中途换屏幕键盘后「{f2}」"


@case("HK-44", base="B0-实体", mutates=True)
def hk44(d):
    # the Escape half is the engine tests': here a smoke, and only the digit picking is checked
    to_14(d)
    show_touch(d, must=False)
    # BN UI GH AS OP is 不好 as well as 你好: each tapped on its letter's half, as a finger means it
    grouped_keys(d, "bn ui gh as op", at=[.75, .75, .75, .25, .25])
    d.space()
    f1 = field_text(d)
    pred = d.candidates(d.screen())
    key(d, "ESC")
    typ(d, "ni")
    c = fcands(d.screen())
    key(d, "2")
    f2 = field_text(d)
    check(f1 == "你好", f"14 键上屏「{f1}」")
    check(pred, f"14 键上屏后没有联想：{pred[:3]}")
    check(len(c) > 1 and f2 == f1 + c[1], f"ni 按 2：候选 {c[:3]}，框里「{f2}」")
    return f"「{f1}」；Esc（冒烟，规则在引擎的测试）；ni 2 →「{f2}」"


@case("HK-45", base="B0-实体", mutates=True)
def hk45(d):
    d.hide_keyboard()
    add_im(d, "双拼")
    gear(d, "双拼")
    choose(d, "双拼方案", "微软")
    shuangpin_keyboard(d, "18 键")
    d.open_page("text")
    d.switch_im("双拼")
    # switching by the touch keyboard's globe leaves it up: the toolbar button only when it went away
    show_touch(d, must=False)
    grouped_keys(d, "bn io")
    c = d.cands()
    key(d, "2")
    f1 = field_text(d)
    hclear(d)
    # the hardware key put the touch keyboard away: shown again from the toolbar
    show_touch(d)
    grouped_keys(d, "bn io")
    typ(d, "d;")
    f2 = field_text(d)
    p = fpre(d.screen())
    c2 = fcands(d.screen())
    hclear(d)
    check(len(c) > 1 and f1 == c[1], f"BN IO 按 2：候选 {c[:3]}，框里「{f1}」")
    check(f2 and f2.isascii() and f2.isalpha() and not has_keyboard_code(f2), f"按 d 后框里「{f2}」")
    check(c2 and ("定" in c2[:5] or "顶" in c2[:5]), f"d ; 的小窗「{p}」候选 {c2[:5]}")
    return f"「{f1}」；「{f2}」+ d; {c2[:3]}"


case("HK-46", needs="manual:编码行在输入框里时实体键盘的悬浮候选窗没有拼音那一行：接 emu-keyboard.sh 的实体键盘手工看")(lambda d: None)


HM_HARD = "harmony:实体键盘（uinput -K 造键）"


def hm_window(d, what):
    icon, touch = d.hard_window()
    check(icon is not None and not touch, f"{what}：小窗{'在' if icon else '不在'}，屏幕键盘{'还在' if touch else '已收起'}")
    return icon


@case("HK-51", mutates="learn", platforms="harmony", needs=HM_HARD,
      covers="HK-01 HK-02 HK-03")
def hk51(d):
    d.kb("type", "nihao")
    time.sleep(0.8)
    hm_window(d, "按 n i h a o 后")
    # the code row's syllables are spaced, as the touch keyboard's
    check(d.preedit().replace(" ", "") == "nihao", f"小窗的拼音是「{d.preedit()}」")
    c = d.cands()
    check(c and c[0].split(".", 1)[-1] == "你好", f"小窗的候选 {c[:5]}")
    d.kb("key", "SPACE")
    d.expect_field("你好")
    d.kb("type", "shi")
    time.sleep(0.8)
    third = d.cands()[2].split(".", 1)[-1]
    d.kb("key", "3")
    t = d.expect_field("你好" + third)
    d.step("点小窗的键盘图标")
    hm_window(d, "上屏后")
    d.hard_icon()
    for _ in range(8):
        icon, touch = d.hard_window()
        if touch:
            break
        time.sleep(0.5)
    check(touch and icon is None, "点键盘图标后屏幕键盘没回来")
    d.type("hao")
    check("好" in d.cands()[:4], f"屏幕键盘上打 hao，候选 {d.cands()[:5]}")
    d.kb("type", "a")
    time.sleep(0.8)
    hm_window(d, "再按实体字母")
    return f"「{t}」，图标叫回屏幕键盘，再按字母又收起"


@case("HK-52", mutates="learn", platforms="harmony", needs=HM_HARD,
      covers="HK-09 HK-10 HK-11 HK-12")
def hk52(d):
    d.kb("key", "SHIFT")
    d.kb("type", "hi ")
    d.expect_field("hi ")
    d.kb("key", "SHIFT")
    d.kb("type", "ni ")
    d.expect_field("hi 你")
    d.step("打拼音时 Shift")
    d.kb("type", "ni")
    d.kb("key", "SHIFT")
    d.expect_field("hi 你ni")
    d.step("按住 Shift 打大写")
    d.kb("combo", "SHIFT", "A")
    d.kb("type", "b")
    d.expect_field("hi 你niAb")
    d.step("Ctrl+空格")
    d.kb("combo", "CTRL", "SPACE")
    d.kb("type", "ni ")
    t = d.expect_field("hi 你niAb你")
    d.step("Ctrl+Shift")
    d.kb("combo", "CTRL", "SHIFT")
    d.kb("type", "ok")
    d.kb("key", "SPACE")
    t = d.expect_field("hi 你niAb你ok ")
    return f"「{t}」"


@case("HK-53", mutates="learn", platforms="harmony", needs=HM_HARD)
def hk53(d):
    d.kb("type", "abc")
    d.kb("key", "ENTER")
    d.expect_field("abc")
    d.kb("type", "xyz")
    d.kb("key", "ESC")
    time.sleep(0.6)
    check(d.preedit() == "" and d.field_text() == "abc", f"Esc 后拼音「{d.preedit()}」，框里「{d.field_text()}」")
    d.step("退格")
    d.kb("type", "nihao")
    d.kb("key", "BACKSPACE")
    time.sleep(0.6)
    check(d.preedit().replace(" ", "") == "niha", f"退格后拼音「{d.preedit()}」")
    d.kb("key", "ESC")
    d.step("- = 翻页")
    d.kb("type", "shi")
    time.sleep(0.8)
    first = d.cands()
    d.kb("key", "EQUAL")
    time.sleep(0.6)
    second = d.cands()
    check(second and second != first, f"= 后候选没换：{first[:3]} → {second[:3]}")
    d.kb("key", "MINUS")
    time.sleep(0.6)
    check(d.cands() == first, f"- 后没回第一页：{d.cands()[:3]}")
    d.kb("key", "ESC")
    d.kb("type", "-=")
    t = d.expect_field("abc-=")
    d.step("没在打字时退格、回车给应用")
    d.kb("key", "BACKSPACE")
    t = d.expect_field("abc-")
    return f"「{t}」"


case("HK-54", platforms="harmony", needs="manual:鸿蒙真机接实体键盘：模拟器拔不了键盘，点框也不是真的手指")(lambda d: None)


def hm_icon_back(d, what):
    """the window alone with its icon, which brings the touch keyboard back"""
    hm_window(d, what)
    d.hard_icon()
    for _ in range(8):
        icon, touch = d.hard_window()
        if touch:
            break
        time.sleep(0.5)
    check(touch and icon is None, f"{what}，点图标后：小窗{'还在' if icon else '没了'}，屏幕键盘{'在' if touch else '没回来'}")


@case("HK-61", mutates="learn", platforms="harmony", needs=HM_HARD)
def hk61(d):
    d.kb("type", "ni ")
    d.expect_field("你")
    d.step("点另一个框")
    d.open_field("url")
    time.sleep(1.5)
    hm_window(d, "换到网址框、还没按键时")
    d.step("回桌面再回来点框")
    d.hdc.sh("uitest uiInput keyEvent Home")
    time.sleep(2)
    d.hdc.sh("aa start -a EntryAbility -b io.github.sraw.youmo")
    time.sleep(3)
    d.open_field("text")
    time.sleep(1.5)
    hm_icon_back(d, "回桌面再回来、还没按键时")
    d.open_field("url")
    time.sleep(1.5)
    d.open_field("text")
    time.sleep(1.5)
    icon, touch = d.hard_window()
    check(touch and icon is None, f"再换回来：小窗{'在' if icon else '不在'}，屏幕键盘{'在' if touch else '不在'}")
    d.type("hao")
    check("好" in d.cands()[:5], f"屏幕键盘打 hao 的候选 {d.cands()[:5]}")
    return "换框、回桌面再回来后光标旁都有键盘图标，点它屏幕键盘回来"


@case("HK-62", mutates=True, platforms="harmony", needs=HM_HARD)
def hk62(d):
    d.kb("type", "ni ")
    d.expect_field("你")
    hm_window(d, "上屏后")
    d.hard_settings(window="禁用")
    time.sleep(1.0)
    icon, touch = d.hard_window()
    check(touch and icon is None, f"改成禁用后：小窗{'在' if icon else '不在'}，屏幕键盘{'在' if touch else '不在'}")
    d.kb("type", "ni ")
    t = d.expect_field("你你")
    d.hard_settings(window="根据输入设备而定")
    return f"小窗用着时改成禁用，屏幕键盘回来；「{t}」"


@case("HK-63", mutates="learn", platforms="harmony", needs=HM_HARD)
def hk63(d):
    d.kb("type", "ni ")
    d.expect_field("你")
    hm_window(d, "上屏后")
    d.testbed("quiet")
    time.sleep(1)
    d._tap_node("quiet_focus")
    time.sleep(2)
    icon, touch = d.hard_window()
    check(icon is None and not touch, f"应用给焦点后：小窗{'在' if icon else '不在'}，屏幕键盘{'在' if touch else '不在'}")
    d._tap_node("quiet")
    time.sleep(2)
    hm_window(d, "手指点框后")
    return "应用只给焦点时什么都不出来，手指点框小窗才出来"


def hm_node(d, id):
    return d._node(id)


def hm_box(node):
    return list(map(int, re.findall(r"-?\d+", node["bounds"])))


@case("HK-55", mutates=True, platforms="harmony", needs=HM_HARD)
def hk55(d):
    d.hard_settings(window="禁用")
    d.kb("type", "ni")
    time.sleep(0.8)
    icon, touch = d.hard_window()
    check(touch and icon is None, f"禁用时：小窗{'在' if icon else '不在'}，屏幕键盘{'在' if touch else '收起了'}")
    check("你" in d.cands()[:3], f"候选栏 {d.cands()[:5]}")
    d.kb("key", "SPACE")
    d.expect_field("你")
    d.hard_settings(window="根据输入设备而定")
    d.kb("type", "ni")
    time.sleep(0.8)
    hm_window(d, "改回后按 n i")
    d.kb("key", "SPACE")
    t = d.expect_field("你你")
    return f"禁用时候选在栏上；改回后小窗；「{t}」"


@case("HK-56", mutates=True, platforms="harmony", needs=HM_HARD)
def hk56(d):
    d.hard_settings(shortcuts=False)
    d.kb("key", "SHIFT")
    d.kb("combo", "CTRL", "SPACE")
    d.kb("combo", "CTRL", "SHIFT")
    d.kb("type", "ni ")
    d.expect_field("你")
    d.hard_settings(shortcuts=True)
    d.kb("key", "SHIFT")
    d.kb("type", "hi ")
    t = d.expect_field("你hi ")
    return f"关着不切；打开后 Shift 切英文：「{t}」"


@case("HK-57", mutates=True, platforms="harmony", needs=HM_HARD)
def hk57(d):
    d.hard_settings(orientation="纵向", font="max", page_size="3")
    d.kb("type", "shi")
    time.sleep(1.0)
    hm_window(d, "按 s h i 后")
    first = d.cands()
    check(len(first) == 3, f"一页 {len(first)} 个：{first}")
    check(hm_node(d, "hw-vertical") is not None, "候选不是竖排")
    boxes = [hm_box(hm_node(d, f"cand-{i}")) for i in range(3)]
    check(boxes[0][3] <= boxes[1][1] + 2 and boxes[1][3] <= boxes[2][1] + 2, f"候选没有一个在另一个下面：{boxes}")
    check(boxes[0][3] - boxes[0][1] > 80, f"字号没变大：候选高 {boxes[0][3] - boxes[0][1]} px")
    window, field = hm_box(hm_node(d, "hw-window")), hm_box(hm_node(d, d.field))
    check(window[1] >= (field[1] + field[3]) // 2 or window[3] <= field[1],
          f"小窗盖住了光标那一行：小窗 {window}，框 {field}")
    d.kb("key", "EQUAL")
    time.sleep(0.8)
    second = d.cands()
    check(len(second) == 3 and second != first, f"= 后 {second}，原来 {first}")
    d.kb("key", "ESC")
    d.hard_settings(orientation="自动", page_size="7")
    return f"竖排一页 3 个 {first} → {second}；小窗在光标行下面"


@case("HK-58", mutates="learn", platforms="harmony", needs=HM_HARD)
def hk58(d):
    d.kb("type", "ni ")
    d.expect_field("你")
    d.kb("type", "ni")
    time.sleep(0.8)
    check(d.cands()[0].split(".", 1)[-1] == "你", f"n i 的候选 {d.cands()[:4]}")
    d.kb("combo", "SHIFT", "DEL")
    time.sleep(0.8)
    said = d.preedit()
    check(said == "已忘掉「你」学到的", f"小窗上说「{said}」")
    check(hm_node(d, "hw-undo") is not None, "没有撤销")
    d._tap_node("hw-undo")
    d.expect_field("你")
    d.kb("key", "ESC")
    d.kb("type", "shi")
    time.sleep(0.8)
    d.kb("combo", "SHIFT", "DEL")
    time.sleep(0.8)
    check(d.preedit().replace(" ", "") == "shi", f"没学过的 shi 上 Shift+Delete 后码行「{d.preedit()}」")
    t = d.expect_field("你")
    d.kb("key", "ESC")
    return f"忘掉「你」带撤销；没学过的什么也不做；框里「{t}」"


@case("HK-59", mutates="learn", platforms="harmony", needs=HM_HARD)
def hk59(d):
    d.kb("type", "ni ")
    d.expect_field("你")
    d.kb("key", "ESC")
    time.sleep(0.8)
    icon = hm_window(d, "上屏后")
    window, field = hm_box(hm_node(d, "hw-window")), hm_box(hm_node(d, d.field))
    check(window[2] - window[0] < 250, f"没打字时小窗没缩成图标：{window}")
    check(field[1] - 20 <= window[1] and window[3] <= field[3] + 20, f"图标不在光标那一行：图标 {window}，框 {field}")
    x, y = _hm_middle(icon)
    d.hdc.sh(f"uinput -T -m {x} {y} 640 1400 800")
    time.sleep(1.0)
    dropped = hm_box(hm_node(d, "hw-window"))
    icon2, touch = d.hard_window()
    check(icon2 is not None and not touch, "拖完叫回了屏幕键盘")
    check(abs((dropped[1] + dropped[3]) // 2 - 1400) < 120, f"松手后图标在 {dropped}，不在手指那里")
    d.kb("type", "hao")
    time.sleep(0.8)
    typing = hm_box(hm_node(d, "hw-window"))
    check(typing[2] - typing[0] > 250, f"打字时小窗没回来：{typing}")
    d.kb("key", "SPACE")
    d.expect_field("你好")
    d.kb("key", "ESC")
    time.sleep(0.8)
    after = hm_box(hm_node(d, "hw-window"))
    check(abs(after[1] - dropped[1]) < 120, f"上屏后图标没留在拖过去的地方：{after}，拖到 {dropped}")
    return f"图标在光标右边 {window}，拖到 {dropped}，上屏后 {after}"


case("HK-60", platforms="harmony", needs="manual:鸿蒙实体键盘的小键盘和单独的 @、+ 键（uinput -K 按键码 2113–2118、2120–2122、2065、2066）；字符由 youmo-engine-ohos 的 hard_keys 测试断言")(lambda d: None)


def _hm_middle(node):
    x1, y1, x2, y2 = hm_box(node)
    return (x1 + x2) // 2, (y1 + y2) // 2


@case("HK-73", mutates=True, platforms="harmony", needs=HM_HARD)
def hk73(d):
    d.settings(**{"engine/CandidateReading": "Zhuyin"})
    d.kb("type", "nihao")
    time.sleep(1.0)
    hm_window(d, "按 n i h a o 后")
    d.shot("full", "小窗里的注音")
    texts = str(d.hdc.layout())
    check("ㄋ" in texts and "ㄏ" in texts, "小窗的候选没有注音")
    low = hm_box(hm_node(d, "hw-window"))
    lines = d.hold_node("cand-0")
    d.shot("full", "长按候选的菜单")
    high = hm_box(hm_node(d, "hw-window"))
    check(hm_node(d, "hw-menu") is not None and lines, f"长按候选没有菜单：{lines}")
    check(high[3] - high[1] > low[3] - low[1], f"小窗没变高：{low} → {high}")
    d.kb("type", "m")
    time.sleep(1.0)
    after = hm_box(hm_node(d, "hw-window"))
    check(hm_node(d, "hw-menu") is None and after[3] - after[1] == low[3] - low[1], f"接着打字，菜单还在或小窗没变回去：{after}")
    d.kb("key", "ESC")
    d.settings(input_methods='["engine-wubi"]')
    d.kb("type", "gg")
    time.sleep(1.0)
    hm_window(d, "五笔按 g g 后")
    d.shot("full", "小窗里的编码提示")
    hinted = d.cands()
    check(any(re.search(r" [a-y]+$", c) for c in hinted), f"五笔的候选后面没有编码：{hinted}")
    d.kb("key", "ESC")
    # on its side the menu has less room: the system refuses a window higher than 0.7 of the screen
    seen = {}
    for lie in ("自动", "纵向"):
        d.hard_settings(orientation=lie)
        d.turn(True)
        d.kb("type", "gg")
        time.sleep(1.0)
        hm_window(d, f"横屏{lie}按 g g 后")
        low = hm_box(hm_node(d, "hw-window"))
        lines = d.hold_node("cand-0")
        time.sleep(0.6)
        d.shot("full", f"横屏{lie}的菜单")
        high, menu = hm_box(hm_node(d, "hw-window")), hm_node(d, "hw-menu")
        check(menu is not None and lines, f"横屏{lie}长按候选没有菜单")
        check(high[3] - high[1] >= low[3] - low[1] and hm_box(menu)[3] <= high[3] + 2, f"横屏{lie}小窗没变高或菜单出了小窗：{low} → {high}，菜单 {hm_box(menu)}")
        seen[lie] = (low, high)
        d.kb("key", "ESC")
        d.turn(False)
    d.hard_settings(orientation="自动")
    return f"有注音，菜单 {lines}，五笔 {hinted[:3]}，横屏 {seen}"


@case("HK-70", base="B0-实体", mutates=True)
def hk70(d):
    """` is 形 while pinyin is typed, its punctuation choice otherwise"""
    home(d, "通用输入")
    choose(d, "辅助码", "自然码")
    d.open_page("text")
    key(d, "GRAVE")
    # the punctuation's choices are drawn unnumbered: the floating window's texts
    plain = [n.text for n in floating(d.screen()) if n.text]
    key(d, "ESC")
    typ(d, "zhen")
    key(d, "GRAVE")
    p0 = fpre(d.screen())
    typ(d, "jv")
    c = fcands(d.screen())
    key(d, "GRAVE")
    p1 = fpre(d.screen())
    check("·" in plain and any(t.startswith("` ") for t in plain), f"没打字时按 ` 浮窗 {plain[:4]}")
    check(p0.endswith("·") and c[:1] == ["镇"] and p1 == "zhen", f"编码行「{p0}」→「{p1}」，jv 候选 {c[:4]}")
    return f"` {plain[:3]}；`jv {c[:3]}"

# the Windows text service and the engine: in the test VM, by hand
for _n in (*range(1, 13), *range(31, 101), *range(102, 144), *range(151, 169)):
    case(f"HK-W{_n:02}", needs="manual:Windows 虚拟机")(lambda d: None)
# the test VM runs no Source 2 game
case("HK-W101", needs="manual:用户的 Windows 电脑")(lambda d: None)

for _n in range(1, 44):
    case(f"HK-M{_n:02}", needs="manual:macOS 虚拟机")(lambda d: None)
# on the computers, by hand too
for _id, _where in (("W150", "Windows"), ("M50", "macOS"), ("M51", "macOS"), ("L60", "Linux")):
    case(f"HK-{_id}", needs=f"manual:{_where} 虚拟机")(lambda d: None)

# fcitx5's addon and the engine: linux/test, in a container
for _n in range(1, 60):
    case(f"HK-L{_n:02}", needs="manual:Linux 容器")(lambda d: None)

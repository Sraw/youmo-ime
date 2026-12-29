"""uat/02-keyboard.md. The .md is the source of truth; each function follows its case's 前提/操作/预期."""
import os
import re
import time

import uat
from uat import REPO, Blocked, app_prefs, case, check, choose, has, home, mark_place, open_url, script, swipe_key, swipe_settings


@case("KB-01")
def kb01(d):
    d.type("ni")
    c = d.cands(want="你")
    s = d.screen()
    t, p = d.field_text(s), d.preedit(s)
    check(not t, f"框里是「{t}」")
    check(p == "ni", f"拼音行 `{p}`")
    check(has(c, "你") and not s.find(desc="展开工具栏", where="ime"), f"候选 {c[:5]}")
    return f"`{p}`，候选 {c[:4]}"


@case("KB-112", mutates="learn")
def kb112(d):
    d.open_page("text")
    d.clear()
    d.type("nihao")
    d.cands(want="你好")
    d.space()
    d.expect_field("你好")
    d.type("nihao")
    d.cands(want="你好")
    bksp = d.keys(refresh=True)["bksp"]
    # 4 s: the pinyin gone in well under a second, then held on past the stop; letting go deletes nothing either
    d.hold(bksp, 4000)
    d.idle()
    s = d.screen()
    p, t = d.preedit(s), d.field_text(s)
    check(not p, f"按住 4 秒后编码行还有「{p}」")
    check(t == "你好", f"打拼音时按住退格（删完后接着按住再松手），框里成了「{t}」")
    d.hold(bksp, 2000)
    d.expect_field("", msg="没在打字时按住退格，框里还剩「{got}」")
    return "第一次按住 4 秒：删光拼音、停住后再松手，框里留着「你好」；第二次按住删空"


@case("KB-31", base="B0-设置", mutates=True, visual=True)
def kb31(d):
    # the reserved row is the embedded code row's; the default (floating, ST-48) has none
    home(d, "外观")
    d.tap_text("大小与样式", scroll=False, after=1.0)
    choose(d, "编码行", "嵌在键盘里")
    d.open_page("chat")

    def where(s):
        f = d.field(s)
        kb = s.find(rid="keyboard_view", where="ime")
        send = next((n for n in s.app() if n.text in ("发送", "Send") or n.desc == "发送"), None)
        return (f.b if f else None, kb.b[1] if kb else None, send.b if send else None)
    w0 = where(d.screen())
    d.shot("full", "没打字时")
    d.type("nihao")
    d.cands()
    s = d.screen()
    w1, p = where(s), d.preedit(s)
    d.shot("full", "打 nihao 时")
    d.bksp(5)
    time.sleep(0.5)
    w2 = where(d.screen())
    check(p == "ni hao", f"拼音行 `{p}`")
    check(w0 == w1 == w2, f"位置变了：没打字 {w0}，打字 {w1}，删光 {w2}")
    check(w0[0] and w0[1] and w0[0][3] <= w0[1], f"聊天框 {w0[0]} 被挡住（键盘顶 {w0[1]}）")
    return f"聊天框 {w0[0]}、键盘顶 {w0[1]} 始终不动；拼音行 `{p}`"




case("KB-33", needs="jvm:HostCasesUatTest.aGlideGoesInWithItsSpaceItsWordChangedOrErasedWholeAMarkTakesTheSpace、KeyboardFieldsUatTest.aGlideDrawsTheFingersTrail、"
     "TextSceneWiringTest.aGlideReadsEachLetterWhereTheKeySendingItIsWhateverItsId")(lambda d: None)


@case("KB-106", mutates="learn", visual=True)
def kb106(d):
    d.open_page("text")
    d.clear()
    check("shift" in d.keys(refresh=True) and "分词" not in d.keys(), "没打字时 ⇧ 的位置不是 ⇧")
    d.type("xi", after=0.6)
    k = d.keys(refresh=True)
    check("分词" in k and "shift" not in k, f"打 xi 后 ⇧ 的位置没变成分词：{sorted(k)}")
    d.shot("kb", "打 xi 时 ⇧ 的位置是分词")
    d.tap(k["分词"], after=0.4)
    d.type("an", after=0.8)
    pre = d.preedit()
    check(pre.replace(" ", "'") == "xi'an", f"xi 分词 an 的编码行是「{pre}」，不是 xi'an")
    d.pick("西安")
    d.expect_field("西安")
    check("shift" in d.keys(refresh=True), "上屏后没变回 ⇧")
    return f"编码行「{pre}」，上屏「西安」"


@case("KB-104", mutates=True)
def kb104(d):
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    d.open_page("text")
    d.clear()
    dp = d.dpx()
    d.type("hao", after=0.6)
    q = d.keys(refresh=True)["q"]
    # 15dp sideways in 150ms: short of 筛选灵敏度 (中, 0.48 of a key's height, never under 16dp), the q key's tap
    d.swipe(q, (q[0] + int(15 * dp), q[1]), 150, after=0.8)
    short = d.preedit()
    d.clear()
    d.type("hao", after=0.6)
    q = d.keys(refresh=True)["q"]
    # 80dp: past it at any key height (held to 64dp), a 横
    d.swipe(q, (q[0] + int(80 * dp), q[1]), 150, after=0.8)
    long = d.preedit()
    d.clear()
    check(short.replace(" ", "").replace("'", "") == "haoq", f"打 hao 后在 q 上横滑 15dp，编码行是「{short}」，不是 haoq")
    check(long.endswith("一") and "q" not in long, f"打 hao 后在 q 上横划 80dp，编码行是「{long}」，末尾不是一笔横")
    return f"15dp：「{short}」；80dp：「{long}」"


@case("KB-351", mutates=True)
def kb351(d):
    d.open_page("text")
    d.clear()
    dp = d.dpx()

    def down(key, after=0.3):
        k = d.keys(refresh=True)[key]
        d.swipe(k, (k[0], k[1] + int(60 * dp)), 150, after=after)

    # 前提's clipboard: 你好 typed, then a's 全选 and c's 复制 straight after the pick
    d.type("nihao", after=0.6)
    d.space()
    down("a", 0.6)
    down("c", 0.6)
    d.clear()
    d.type("hao", after=0.6)

    # no notice: counted by the line each notice logs, from none (a count before would be off by the lines the ring
    # buffer drops meanwhile)
    def says():
        return int(d.sh("logcat -d | grep -cE 'BaseInputView: say *$'").strip() or 0)
    d.sh("logcat -c")
    # v's 粘贴 while typing, no 笔画筛选: nothing, not the first candidate committed and pasted
    down("v", 0.1)
    d.shot("field", "打着 hao 下划 v：什么也不出，没有提示")
    said = says()
    pre, text = d.preedit(), d.field_text()
    check(pre.replace(" ", "").replace("'", "") == "hao" and not text, f"打着 hao 在 v 上下划，编码行「{pre}」、输入框「{text}」，应该不变")
    check(said == 0, f"打着 hao 在 v 上下划，提示条说了 {said} 次（应不说）")
    d.space()
    first = d.field_text()
    down("v", 0.8)
    pasted = d.field_text()
    check(pasted == first + "你好", f"上屏「{first}」后马上下划 v，框里「{pasted}」")
    app_prefs(d, {"swipe_guard_typing": False})
    d.open_page("text")
    d.clear()
    d.type("hao", after=0.6)
    down("v", 0.8)
    off, off_pre = d.field_text(), d.preedit()
    check(not off_pre and off.endswith("你好") and len(off) > 2, f"开关关掉后打着 hao 下划 v，编码行「{off_pre}」、框里「{off}」，应先上屏首选再粘贴")
    return f"打着 hao：编码行「{pre}」；上屏后马上「{pasted}」；开关关掉「{off}」"


case("KB-105", needs="jvm:SwipePopupScreenshotTest.uprightOnTheCanvas、SwipePopupScreenshotTest.compactOnTheCanvas、SwipePopupScreenshotTest.floatingOnTheCanvas、"
     "SwipePopupScreenshotTest.turnedOnTheCanvas、KeyShortcutsScreenshotTest.theEditMenuOverTheSpace、youmo-scene 的 the_menus_cell_in_focus_stands_out_in_every_built_in_theme、"
     "a_menus_cell_in_focus_is_larger_and_returns_colour_one_disabled_faded、a_menus_cell_in_focus_that_is_disabled_keeps_returns_colour_faded")(lambda d: None)


def testbed_field(d, rid, page="types"):
    """the testbed's [page], its field [rid] tapped: the keyboard up on it"""
    from uat import TESTBED
    d.sh(f"am force-stop {TESTBED}")
    d.testbed(page)
    def field(s):
        n = next((x for x in s.app() if x.rid == rid and x.pkg == TESTBED), None)
        # the date and later fields are below the first screen
        if not n and any(x.pkg == TESTBED for x in s.app()):
            d.scroll(s)
        return n
    n = d.wait(field, 15, what=f"the testbed's {rid} field")
    d.tap(n.c, 1.5)
    d.page = None
    d.host = None
    d._keys = None


@case("KB-85", mutates=True, visual=True)
def kb85(d):
    st = script("14-settings")
    st.slots_tab(d, "全键盘")
    st.key_dialog(d, "q")
    st.dialog_way(d, "上滑", "命令")
    if not d.screen().find(text="滑选", where="all"):
        st.command_change(d, "上滑")
        st.command_tab(d, "滑选")
    d.tap_text("滑选", where="all", scroll=False, after=0.6)
    st.dialog_ok(d)
    d.step("多行框折成几行")
    testbed_field(d, "multiline")
    # one paragraph, no newline: the field wraps it into screen lines (a chunk's enter commits its letters)
    for _ in range(24):
        d.type("abcdefghij")
        d.enter()
    time.sleep(0.5)
    ml = lambda: d.testbed_state()["multiline"]
    t = ml()["text"]
    check(len(t) == 240 and "\n" not in t, f"框里是 {t!r}")
    p = d.dpx()
    # the cursor into the middle by the space slide (KB-70): sideways, then four screen lines up
    x, y = d.keys(refresh=True)["space"]
    d.touch(("down", x, y), ("move", x - 8 * p, y), ("move", x - 25 * p, y),
            *[("move", x - 25 * p, y - dy * p) for dy in range(16, 65, 16)], ("up", x - 25 * p, y - 64 * p), ("sleep", 0.3))
    c0 = ml()["selStart"]
    if not 40 < c0 < 200:
        raise Blocked(f"空格滑动没把光标放到中间：{c0}")
    d.shot("app", "光标在中间一行")
    d.step("滑选上下挪")
    qx, qy = d.keys(refresh=True)["q"]
    sel = lambda: (ml()["selStart"], ml()["selEnd"])
    free = lambda a, b: a if b == anchor else b
    # 42 dp up: past the 36 dp swipe threshold; 30 dp fell short
    d.touch(("down", qx, qy), ("move", qx, qy - 21 * p), ("move", qx, qy - 42 * p), ("sleep", 0.2),
            ("move", qx - 10 * p, qy - 42 * p), ("sleep", 0.3))
    s1 = sel()
    check(s1 in ((c0 - 1, c0), (c0, c0 - 1)), f"往左挪一个字后选区 {s1}，起点 {c0}")
    anchor = c0
    for i in range(1, 4):
        d.touch(("move", qx - 10 * p, qy - 42 * p - i * 28 * p), ("sleep", 0.3))
    s2 = sel()
    f2 = free(*s2)
    d.shot("app", "滑选上挪三行：选区跨四行，起点不动")
    # three screen lines: some 15 to 80 letters a line, never the paragraph's start (a logical line up)
    check(anchor in s2 and 45 <= anchor - f2 <= 240 and f2 > 0, f"上挪三行后选区 {s2}，起点 {anchor}")
    for i in range(2, -3, -1):
        d.touch(("move", qx - 10 * p, qy - 42 * p - i * 28 * p), ("sleep", 0.3))
    s3 = sel()
    f3 = free(*s3)
    check(anchor in s3 and 30 <= f3 - anchor <= 160, f"往下挪回五行后选区 {s3}，起点 {anchor}")
    d.touch(("move", qx - 20 * p, qy - 42 * p + 2 * 28 * p), ("sleep", 0.3))
    s4 = sel()
    check(anchor in s4 and free(*s4) == f3 - 1, f"再往左挪一个字后选区 {s4}，之前 {s3}")
    d.touch(("up", qx - 20 * p, qy - 42 * p + 2 * 28 * p), ("sleep", 0.5))
    after = ml()
    check(after["text"] == t and (after["selStart"], after["selEnd"]) == s4, f"松手后框里 {after['text'][:20]!r}…，选区 {(after['selStart'], after['selEnd'])}")
    d.step("单行框")
    testbed_field(d, "text")
    d.type("hello")
    d.enter()
    time.sleep(0.3)
    one = lambda: d.testbed_state()["text"]
    qx, qy = d.keys(refresh=True)["q"]
    d.touch(("down", qx, qy), ("move", qx, qy - 21 * p), ("move", qx, qy - 42 * p), ("sleep", 0.2),
            ("move", qx - 10 * p, qy - 42 * p), ("sleep", 0.3), ("move", qx - 10 * p, qy - 42 * p - 50 * p), ("sleep", 0.3),
            ("up", qx - 10 * p, qy - 42 * p - 50 * p), ("sleep", 0.3))
    o = one()
    check(o["text"] == "hello" and (o["selStart"], o["selEnd"]) == (4, 5), f"单行框：{o['text']!r} 选区 {(o['selStart'], o['selEnd'])}，应只选中 o")
    return f"起点 {anchor}：上挪三行到 {f2}，下挪到 {f3}，左挪到 {free(*s4)}"


def three_lines(d):
    """the testbed's 多行 field holding aaa, bbb, ccc on three lines, the cursor at the end"""
    from uat import TESTBED
    d.sh(f"am force-stop {TESTBED}")
    d.testbed("types")
    n = d.wait(lambda s: next((x for x in s.app() if x.rid == "multiline" and x.pkg == TESTBED), None), 15,
               what="the testbed's 多行 field")
    d.tap(n.c, 1.5)
    d.page = None
    d.host = None
    d._keys = None
    for i, w in enumerate(("aaa", "bbb", "ccc")):
        d.type(w)
        d.enter()          # the letters as typed
        if i < 2:
            d.enter()      # a new line
    time.sleep(0.5)
    st = d.testbed_state()["multiline"]
    t = st["text"]
    check(t == "aaa\nbbb\nccc", f"框里是 {t!r}")
    return t


@case("KB-70", visual=True)
def kb70(d):
    t = three_lines(d)
    line = lambda: t.count("\n", 0, d.testbed_state()["multiline"]["selStart"])
    x, y = d.keys(refresh=True)["space"]
    p = d.dpx()
    seen = []
    d.touch(("down", x, y), ("move", x - 8 * p, y), ("move", x - 16 * p, y), ("move", x - 25 * p, y), ("sleep", 0.3))
    seen.append((d.testbed_state()["multiline"]["selStart"], line()))
    d.touch(("move", x - 25 * p, y - 16 * p), ("move", x - 25 * p, y - 32 * p), ("sleep", 0.3))
    seen.append((d.testbed_state()["multiline"]["selStart"], line()))
    d.touch(("move", x - 25 * p, y - 48 * p), ("move", x - 25 * p, y - 62 * p), ("sleep", 0.3))
    seen.append((d.testbed_state()["multiline"]["selStart"], line()))
    d.shot("app", "横滑后上挪两行")
    d.touch(("move", x - 25 * p, y - 20 * p), ("up", x - 25 * p, y - 20 * p), ("sleep", 0.3))
    seen.append((d.testbed_state()["multiline"]["selStart"], line()))
    lines = [s[1] for s in seen]
    check(seen[0][0] < 11 and lines == [2, 1, 0, 1], f"光标 {seen}")
    check(d.testbed_state()["multiline"]["text"] == t, "没有打出字")
    return f"光标（位置, 行）{seen}"


@case("KB-71", visual=True)
def kb71(d):
    t = three_lines(d)
    ml = lambda: d.testbed_state()["multiline"]
    x, y = d.keys(refresh=True)["space"]
    p = d.dpx()
    d.touch(("down", x, y), ("move", x - 8 * p, y), ("move", x - 16 * p, y), ("move", x - 25 * p, y), ("sleep", 0.3))
    for dy in range(30, 181, 30):
        d.touch(("move", x - 25 * p, y - dy * p))
    d.touch(("sleep", 0.3))
    top = ml()
    d.shot("app", "上挪过头")
    for dy in range(150, -21, -30):
        d.touch(("move", x - 25 * p, y - dy * p))
    d.touch(("up", x - 25 * p, y + 20 * p), ("sleep", 0.3))
    end = ml()
    check(top["focused"] and top["selStart"] == 0, f"上挪过头：{top['selStart']} focused={top['focused']}")
    check(end["focused"] and end["selStart"] == len(t), f"下挪过头：{end['selStart']} focused={end['focused']}")
    t = three_lines(d)
    first = t.index("\n")
    x, y = d.keys(refresh=True)["space"]
    # one 60 dp move: two of the space's 28 dp line steps in one sample, a rush
    d.touch(("down", x, y), ("move", x - 8 * p, y), ("move", x - 16 * p, y), ("move", x - 25 * p, y), ("sleep", 0.3),
            ("move", x - 25 * p, y - 60 * p), ("up", x - 25 * p, y - 60 * p), ("sleep", 0.3))
    two = ml()
    d.shot("app", "快挪两行")
    check(two["focused"] and 0 < two["selStart"] <= first, f"快挪两行：{two['selStart']}（第一行是 1..{first}）")
    return f"上到 {top['selStart']}，下到 {end['selStart']}，焦点一直在多行框"




case("KB-84", needs="manual:18 键 L 的弹出在微软双拼和拼音下各看一次；规则由 lib/engine-rs 的 parity/keys 金样查")(lambda d: None)


@case("KB-80", base="B0-注音全键盘", mutates=True, visual=True)
def kb80(d):
    st = script("14-settings")
    d.open_page("text")
    d.clear()
    b = d.face("ㄅ")
    before = d.held(b)
    check("1" not in before and b.desc in ("", "ㄅ"), f"改之前 ㄅ 长按弹出 {before}，读作「{b.desc}」")
    d.clear()
    st.slots_tab(d, "注音全键盘")
    st.key_dialog(d, "ㄅ")
    st.dialog_add_digits(d, "1")
    st.dialog_way(d, "上滑", "长按首选")
    st.dialog_ok(d)
    d.open_page("text")
    d.clear()
    b = d.face("ㄅ")
    d.shot("kb", "ㄅ 的键角画 1")
    corner = b.desc
    after = d.held(b)
    let_go = d.field_text()
    d.clear()
    d.swipe(b.c, (b.c[0], b.c[1] - 130), 150, after=0.8)
    up = d.field_text()
    check("1" in after, f"改之后 ㄅ 长按弹出 {after}")
    check(corner.endswith("1"), f"ㄅ 的键角读作「{corner}」")
    check(let_go == "1" and up == "1", f"长按松手打出「{let_go}」，上滑打出「{up}」")
    return f"改前长按无弹窗；改后弹出 1、键角 1，松手「{let_go}」，上滑「{up}」"


@case("KB-81", mutates=True, visual=True)
def kb81(d):
    st = script("14-settings")
    st.slots_tab(d, "功能键")
    st.key_dialog(d, "，键")
    st.dialog_pick(d, '"')
    d.tap_text("设为首选", scroll=False, after=0.5)
    st.dialog_way(d, "上滑", "长按首选")
    st.dialog_ok(d)
    d.open_page("text")
    d.clear()
    c = d.face("，", ",")
    corner = c.desc
    # swiped first: the engine's “ ” alternation is its own state, which a clear does not reset
    d.swipe(c.c, (c.c[0], c.c[1] - 130), 150, after=1.0)
    one = d.field_text()
    d.swipe(c.c, (c.c[0], c.c[1] - 130), 150, after=1.0)
    two = d.field_text()
    d.clear()
    d.touch(("down", *c.c), ("sleep", 0.9))
    d.shot("kb", "长按 ，：“ 带框；键角 “")
    shown = [n.text for n in d.screen().nodes if n.text in ("“", '"')]
    d.touch(("up", *c.c))
    time.sleep(0.5)
    d.clear()
    check("“" in shown and '"' not in shown, f"长按弹窗里是 {shown}")
    check(corner.endswith("“"), f"， 的键角读作「{corner}」")
    # 成对符号 (KB-26) on by default: the first “ comes with its ”, the second (the engine's ”) steps over it
    check(one == "“”" and two == "“”", f"上滑一次「{one}」，两次「{two}」")
    return f"弹窗 {shown}、键角「{corner}」；上滑一次「{one}」，两次「{two}」"


@case("KB-72", mutates=True, visual=True)
def kb72(d):
    st = script("14-settings")
    tb = script("05-toolbar")
    d.sh("wm density 480")
    time.sleep(1.5)
    for key in ("j", "k"):
        st.slots_tab(d, "全键盘")
        st.key_dialog(d, key)
        st.dialog_text(d, "下滑", "xianzaizenmeyangle", "现在怎么样了")
        st.dialog_ok(d)
    d.open_page("text")
    d.clear()
    d.shot("kb", "下滑图标默认左上：j、k 画「现在…」「现…」或两条横线的图标，别的键不缩小")
    j = d.keys(refresh=True)["j"]
    d.swipe(j, (j[0], j[1] + 130), 150, after=0.8)
    typed = d.field_text()
    d.clear()
    home(d, "按键")
    mark_place(d, "下滑", "底部")
    d.open_page("text")
    d.shot("kb", "下滑图标在底部：j、k")
    st.appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    d.shot("kb", "紧凑：j、k")
    tb.status_panel(d)
    tb.ime(d, text="单手", contains=True, after=1.2)
    d.shot("kb", "紧凑、单手：j、k")
    tb.status_panel(d)
    tb.ime(d, text="单手", contains=True, after=1.2)
    tb.floating(d)
    d.shot("kb", "紧凑、悬浮：j、k")
    # docked while a's text is typed: floating, the keyboard lies over the dialog's text box and the tap meant for it hits a key
    _, dock = tb.handle(d)
    d.tap(dock.c, 1.2)
    st.slots_tab(d, "全键盘")
    st.key_dialog(d, "a")
    st.dialog_text(d, "下滑", "nihao", "你好")
    st.dialog_ok(d)
    home(d, "按键")
    mark_place(d, "上滑", "左下")
    d.open_page("text")
    tb.floating(d)
    d.clear()
    d.shot("kb", "a：上滑左下、下滑底部，碰上时省的是 @，你好照画")
    a = d.keys(refresh=True)["a"]
    d.swipe(a, (a[0], a[1] + 130), 150, after=0.8)
    hello = d.field_text()
    check(typed == "现在怎么样了", f"j 下滑打出「{typed}」")
    check(hello == "你好", f"a 下滑打出「{hello}」")
    return f"j 下滑「{typed}」，a 下滑「{hello}」"


@case("KB-87", base="B0-设置", mutates=True, visual=True)
def kb87(d):
    st = script("14-settings")
    long = "13895801474"
    st.slots_tab(d, "全键盘")
    st.key_dialog(d, "q")
    st.dialog_add_digits(d, long)
    st.dialog_pick(d, long)
    d.tap_text("设为首选", scroll=False, after=0.4)
    st.dialog_ok(d)
    d.shot("app", "页面上 q 的键角画 13…")
    d.open_page("text")
    d.clear()
    q = d.face("q", "Q")
    d.shot("kb", "q 的键角画 13…，不伸出键外")
    # the node gives the corner whole (as said and typed), not as drawn: 「13…」 is checked on the screenshot
    corner = q.alt or q.desc
    d.swipe(q.c, (q.c[0], q.c[1] - 130), 150, after=0.8)
    up = d.field_text()
    check(long in corner, f"q 的键角读作「{corner}」，应读整串 {long}")
    check(up == long, f"上滑 q 打出「{up}」")
    return f"键角「{corner}」，上滑「{up}」"


case("KB-88", needs="manual:输入测试台 null_before 框里退格上滑清除、下滑恢复，光标留在原处；还没写成脚本，在模拟器上手工跑")(lambda d: None)
case("KB-142", needs="manual:乱序17 页和全键盘页互改 H/HP 不串、删 D 的 U 后长按 D 没有 U、恢复此键默认 U 回来；还没写成脚本，在模拟器上手工跑")(lambda d: None)
case("KB-348", needs="manual:经设置页把 q 的下滑设成 “”，在测试页「普通文本」框下滑 q，看光标在两个中间、⌫ 一起删；整个键盘里的由 TypedPairsUatTest 查")(lambda d: None)


def board_keys(d, need=False):
    """the canvas's keys on the screen by their scene id (Dumper's key=): {id: (bounds, text or description)};
    need: none is Blocked, saying whether the keyboard is down or Dumper is missing"""
    out = {}
    nodes = d.screen().ime()
    for n in nodes:
        if n.key and n.key not in out:
            out[n.key] = (n.b, n.text or n.desc)
    if need and not out:
        raise Blocked("没有 Dumper：读不到键盘上各键的 id（`uiautomator dump` 不给），看截图" if nodes
                      else "键盘没有弹出：屏幕上没有输入法的窗口，看截图")
    return out


def tap_key(d, id, after=0.6):
    """a canvas key by its scene id"""
    keys = board_keys(d, need=True)
    k = keys.get(id)
    if not k:
        raise Blocked(f"键盘上没有 {id}")
    b = k[0]
    d.tap(((b[0] + b[2]) // 2, (b[1] + b[3]) // 2), after)


@case("KB-90", base="B0-九键", visual=True)
def kb90(d):
    ids = [str(i) for i in range(1, 10)] + ["backspace", "enter", "symbols", "numbers"]
    nine = board_keys(d)
    if any(i not in nine for i in ids):
        raise Blocked(f"九键上缺 {[i for i in ids if i not in nine]}")
    d.shot("kb", "九键")
    tap_key(d, "numbers")
    pad = board_keys(d)
    d.shot("kb", "九键点 123 后的数字键盘")
    pairs = [(i, i) for i in ids[:-1]]
    moved = [f"{p}{pad.get(p, (None,))[0]}≠{nine[t][0]}" for p, t in pairs if pad.get(p, (None,))[0] != nine[t][0]]
    check(not moved, f"不在九键的位置：{moved}")
    # 返回 starts where 123 was and fills 1's column; 0 under 8, . under 9 (a pixel of rounding between rows)
    back, n123 = pad["back"][0], nine["numbers"][0]
    check(back[0] == n123[0] and back[1] == n123[1] and back[3] == n123[3], f"返回 {back} 不是从 123 {n123} 的位置起")
    under = [(k, a) for k, a in (("back", "1"), ("0", "8"), (".", "9"))
             if k not in pad or abs(pad[k][0][0] - pad[a][0][0]) > 2 or abs(pad[k][0][2] - pad[a][0][2]) > 2]
    check(not under, f"底排没对齐上面的数字：{[(k, pad.get(k, (None,))[0], a, pad[a][0]) for k, a in under]}")
    check(pad["symbols"][1] == "符" and pad["back"][1] == "返回", f"符、返回 写的是「{pad['symbols'][1]}」「{pad['back'][1]}」")
    tap_key(d, "back")
    again = board_keys(d)
    check(all(again.get(i, (None,))[0] == nine[i][0] for i in ids), "返回 后九键的键挪了")
    return "1–9、⌫、回车、符 原位，返回 从 123 的位置起、占 1 那一列，0 对 8、. 对 9；返回 后九键不变"


@case("KB-91", visual=True)
def kb91(d):
    tap_key(d, "symbols")
    keys = board_keys(d)
    row = ["back", "numbers", "lock", "space", "backspace", "enter"]
    order = sorted((k for k in row if k in keys), key=lambda k: keys[k][0][0])
    d.shot("kb", "符号面板")
    check(order == row, f"底排 {order}")
    check(keys["numbers"][1] == "123" and keys["back"][1] == "返回", f"返回、123 写的是「{keys['back'][1]}」「{keys['numbers'][1]}」")
    tap_key(d, "numbers")
    pad = board_keys(d)
    check("=" in pad and "back" in pad, f"123 后不是数字键盘：{sorted(pad)[:8]}")
    tap_key(d, "symbols")
    check("lock" in board_keys(d), "数字键盘的 符 没打开符号面板")
    tap_key(d, "back")
    check("=" in board_keys(d), "符号面板的 返回 没回到数字键盘")
    return "返回、123、锁…；123 进数字键盘，符 进面板，返回 回到数字键盘"


@case("KB-92", page="tel", visual=True)
def kb92(d):
    pad = board_keys(d)
    d.shot("kb", "电话框的数字键盘")
    check(pad.get("back", (None, ""))[1] == "返回", f"电话框数字键盘的返回键写「{pad.get('back', (None, ''))[1]}」")
    tap_key(d, "back")
    letters = board_keys(d)
    check("numbers" in letters and "back" not in letters, "返回 后不是字母键盘")
    s = d.screen()
    emoji = s.find(text="表情", where="ime") or s.find(desc="表情", where="ime")
    if not emoji:
        raise Blocked("工具栏上没有表情")
    d.tap(emoji.c, 0.8)
    said = {"表情": board_keys(d).get("back", (None, ""))[1]}
    d.shot("kb", "表情面板")
    tap_key(d, "emoticon")
    said["颜文字"] = board_keys(d).get("back", (None, ""))[1]
    d.shot("kb", "颜文字面板")
    check(all(v == "返回" for v in said.values()), f"返回键写的是 {said}")
    return "电话框数字键盘、表情、颜文字的返回键都写「返回」"


def hold_pick(d, xy, text, shot=None):
    """[xy] held: its long press's cell reading [text] picked, the popup's texts as they were. The focus follows the
    finger's way from where the popup opened, a step each 0.6 of a cell (PopupFocus), not the cell under it: the
    finger moved from the cell in focus by the cells between them, at that rate, and lifted"""
    x, y = xy
    d.touch(("down", x, y), ("sleep", 0.9), ("move", x, y))
    s = d.screen()
    if shot:
        d.shot("full", shot)
    cells = [n for n in s.nodes if n.text and not n.clickable and n.b[3] <= y]
    texts = s.texts(where="all")
    # the popup's own: the one in focus and the one reading [text] nearest it
    focused = next((n for n in cells if n.selected), None)
    cell = min((n for n in cells if n.text == text), default=None,
               key=lambda n: (n.c[0] - (focused or n).c[0]) ** 2 + (n.c[1] - (focused or n).c[1]) ** 2)
    if not cell or not focused:
        d.touch(("up", x, y))
        raise Blocked(f"长按弹出里没有「{text}」或没有选中的格：{texts[-16:]}")
    w, h = focused.b[2] - focused.b[0], focused.b[3] - focused.b[1]
    cols = round((cell.c[0] - focused.c[0]) / w)
    rows = round((cell.c[1] - focused.c[1]) / h)
    tx, ty = x + int(cols * 0.6 * w), y + int(rows * 0.6 * h)
    d.touch(("move", (x + tx) // 2, (y + ty) // 2), ("move", tx, ty), ("sleep", 0.2), ("up", tx, ty))
    time.sleep(0.5)
    return texts


def checked_box(d, text):
    """the first check box reading [text] (the one by the field: the ways' come after it) ticked"""
    s = d.screen()
    box = min((n for n in s.app() if n.text == text and n.cls.endswith("CheckBox")), key=lambda n: n.b[1], default=None)
    if not box:
        raise Blocked(f"对话框里没有勾选框「{text}」")
    d.tap(box.c, 0.5)


def row_toggle(d, text):
    """the button row's toggle reading [text] (not the check box by the field)"""
    n = next((n for n in d.screen().app() if n.text == text and n.clickable and not n.cls.endswith("CheckBox")), None)
    if not n:
        raise Blocked(f"按钮排里没有「{text}」")
    return n


@case("KB-93", base="B0-设置", mutates=True, visual=True)
def kb93(d):
    st = script("14-settings")
    st.slots_tab(d, "全键盘")
    st.key_dialog(d, "q")
    checked_box(d, "使用变量")
    d.tap_text("插入变量", scroll=False, after=0.8)
    d.tap_text("${weekday_cn}", contains=True, after=0.6)
    s = d.screen()
    now = next((n.text for n in s.app() if n.text.startswith("现在打出：")), None)
    check(now, f"框下没有「现在打出：」：{s.texts()[-12:]}")
    value = now.removeprefix("现在打出：")
    d.tap_text("添加", scroll=False, after=0.6)
    d.shot("app", "q 的对话框：加了一项「变量」")
    marked = any((n.desc or "").startswith((f"{value}, 变量, ", "${weekday_cn}, 变量, ")) for n in d.screen().app())
    st.dialog_ok(d)
    d.open_page("text")
    d.clear()
    q = d.face("q", "Q")
    shown = hold_pick(d, q.c, value, shot=f"长按 q：弹出里是今天的「{value}」")
    got = d.expect_field(value, msg="选了打出「{got}」，应打出 " + value)
    check(marked, "对话框里那一项读屏没念「…，变量」")
    check("${weekday_cn}" not in shown, "弹出里画着 ${weekday_cn}，不是它的值")
    return f"预览「{now}」，弹出有「{value}」，选了打出「{got}」"


case("KB-96", needs="manual:键盘开着等到下一分钟再选带变量的项，打出新时间；JVM 见 "
                     "TextVariablesUatTest.rowsCountedInANewMinuteLeaveTheCatchUpToDrawIt")(lambda d: None)


def comma_as_is(d):
    """，键's `.` marked 不转中文标点 on the settings page"""
    st = script("14-settings")
    st.slots_tab(d, "功能键")
    st.key_dialog(d, "，键")
    st.dialog_pick(d, ".")
    t = row_toggle(d, "不转中文标点")
    d.tap(t.c, 0.5)
    n = row_toggle(d, "不转中文标点")
    # its name the words, on or off its state (read 「不转中文标点，已开」)
    said = f"{n.desc}，{'已开' if n.checked else '已关'}"
    d.shot("app", "，键的对话框：`.` 开了不转中文标点，键帽下写「原样」")
    st.dialog_ok(d)
    return said


@case("KB-98", base="B0-设置", mutates=True, visual=True)
def kb98(d):
    said = comma_as_is(d)
    d.open_page("text")
    d.clear()
    comma = board_keys(d).get("comma")
    if not comma:
        raise Blocked(f"键盘上没有，键：{sorted(board_keys(d))[:20]}")
    b = comma[0]
    xy = ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)
    shown = hold_pick(d, xy, ".", shot="长按，键：`.` 画成 `.`，别的照旧是中文标点")
    got = d.expect_field(".", msg="选 `.` 打出「{got}」，应是 `.`")
    d.clear()
    d.type("ni")
    first = (d.cands() or [""])[0]
    hold_pick(d, xy, ".")
    then = d.expect_field(first + ".", msg=f"打着 ni 选 `.` 打出「{{got}}」，应是「{first}.」")
    check(said == "不转中文标点，已开", f"按钮排的开关读作「{said}」")
    return f"开关读作「{said}」；弹出 {[t for t in shown if t in ('.', '。', '，', '？', '！')]}；打出「{got}」，打着 ni「{then}」"


def q_up_command(d, command, note, way="上滑", key="q"):
    """[key]'s [way] set to [command] from the commands' list, the list shot where it shows"""
    st = script("14-settings")
    st.slots_tab(d, "全键盘")
    st.key_dialog(d, key)
    st.dialog_way(d, way, "命令")
    st.command_change(d, way)
    st.command_tab(d, command)
    s = d.wait(lambda s: s if any(n.text == command for n in s.app()) else None, 5, what=f"命令列表里的{command}")
    listed = [n.text for n in s.app() if n.text]
    d.shot("app", note)
    d.tap(next(n for n in s.app() if n.text == command).c, 0.6)
    st.dialog_ok(d)
    return listed


def im_name(d):
    return d.im_label().split("，", 1)[-1]


@case("KB-113", mutates=True, visual=True)
def kb113(d):
    home(d, "按键")
    d.tap_text("显示语言切换键", after=0.8)
    listed = q_up_command(d, "切输入法", "命令列表：切键盘后面是切输入法、选输入法")
    at = listed.index("切键盘") if "切键盘" in listed else -1
    check(at >= 0 and listed[at + 1:at + 3] == ["切输入法", "选输入法"], f"命令列表 {listed}")
    d.open_page("text")
    d.clear()
    k = d.keys(refresh=True)
    d.shot("kb", "没有地球键，q 右上角是地球图标")
    check("globe" not in k and "lang" not in k, f"底排还有地球键：{sorted(k)}")
    was = im_name(d)
    q = k["q"]
    p = d.dpx()
    d.swipe(q, (q[0], q[1] - 60 * p), 150, after=1.0)
    one = im_name(d)
    d.shot("kb", "q 上滑一次")
    d.swipe(q, (q[0], q[1] - 60 * p), 150, after=1.0)
    two = im_name(d)
    typed = d.field_text() or ""
    check(was == "拼音" and one == "英文" and two == "拼音", f"上滑前「{was}」，一次「{one}」，两次「{two}」")
    check(typed == "", f"框里打出了「{typed}」")
    return f"无地球键；上滑 {was} → {one} → {two}"


def finger(d, *steps):
    """Device.touch for a finger that slides at once: `input` is a process a step, and on a busy machine its key's long
    press comes before the slide is far enough, so an emulator's touchscreen is written to"""
    if not d.serial.startswith("emulator-"):
        d.touch(*steps)
        return
    run = []
    for st in (*steps, ("sleep", 0)):
        if st[0] != "sleep":
            run.append((st[0][0], round(st[1]), round(st[2])))
            continue
        if run:
            script("03-t9").fast_touch(d, run)
            run = []
        time.sleep(st[1])


def im_menu_held(d, dx_dp=0.0, back=False):
    """q slid up past the threshold and held, then [dx_dp] sideways (or [back] down onto q): the menu's
    texts as the screen reads them, and the lift's point"""
    q = d.keys(refresh=True)["q"]
    p = d.dpx()
    top = q[1] - 60 * p
    finger(d, ("down", *q), *[("move", q[0], q[1] - dy * p) for dy in (15, 30, 45, 60)], ("sleep", 0.2),
            ("move", q[0] + dx_dp * p, top), ("sleep", 0.3))
    if back:
        finger(d, ("move", q[0], q[1]), ("sleep", 0.2))
    return d.screen(), ((q[0], q[1]) if back else (q[0] + dx_dp * p, top))


def menu_cells(s):
    names = ("拼音", "英文", "双拼", "更多…")
    return [n.text for n in sorted(s.nodes, key=lambda n: n.c[0]) if n.text in names and not n.key and not n.desc.startswith("空格")]


def back_to_pinyin(d):
    """pinyin again by the globe as a user who pauses: within 1.5 s of a switch the globe goes on down the list,
    and the menu's finger starts where the globe would go, so a pause before the switch and after it"""
    time.sleep(1.6)
    d.switch_im("拼音")
    time.sleep(1.6)


@case("KB-114", mutates=True, visual=True)
def kb114(d):
    from uat import add_im
    add_im(d, "双拼")
    q_up_command(d, "选输入法", "命令列表：选输入法")
    d.open_page("text")
    d.clear()
    back_to_pinyin(d)
    s, at = im_menu_held(d)
    cells = menu_cells(s)
    d.shot("full", "q 上滑不松手：输入法菜单，拼音灰、手指对着下一个")
    finger(d, ("up", *at))
    time.sleep(1.0)
    first = im_name(d)
    check(cells[:1] == ["拼音"] and cells[-1:] == ["更多…"] and len(cells) == 4, f"菜单格子 {cells}")
    check(first == cells[1], f"直接松开换到「{first}」，菜单 {cells}")

    back_to_pinyin(d)
    s, at = im_menu_held(d, dx_dp=60)
    d.shot("full", "右挪一格")
    finger(d, ("up", *at))
    time.sleep(1.0)
    moved = im_name(d)
    check(moved == cells[2], f"右挪一格松开换到「{moved}」，菜单 {cells}")

    s, at = im_menu_held(d, back=True)
    finger(d, ("up", *at))
    time.sleep(1.0)
    kept, typed = im_name(d), d.field_text() or ""
    check(kept == moved and typed == "", f"滑回键上松开后是「{kept}」，框里「{typed}」")

    s, at = im_menu_held(d, dx_dp=400)
    finger(d, ("up", *at))
    time.sleep(1.0)
    s = d.screen()
    picker = s.find(text="选择输入法", where="all")
    d.shot("full", "挪到更多…松开：输入法选择框")
    check(picker is not None, f"更多… 松开后没有输入法选择框：{s.texts('all')[:10]}")
    d.sh("input keyevent KEYCODE_BACK")
    time.sleep(0.8)

    tb = script("05-toolbar")
    d.open_page("text")
    tb.floating(d)
    s, at = im_menu_held(d)
    floating_cells = menu_cells(s)
    d.shot("full", "悬浮键盘：输入法菜单在键盘朝屏幕中间那侧")
    finger(d, ("up", *at))
    time.sleep(1.0)
    after = im_name(d)
    # a row as wide as the floating keyboard: fewer cells, the current one first and 更多… last
    check(floating_cells[:1] == [kept] and floating_cells[-1:] == ["更多…"] and after == floating_cells[1], f"悬浮时菜单 {floating_cells}，松开后「{after}」")
    return f"菜单 {cells}；松开 {first}，右挪 {moved}，滑回不变，更多… 弹出选择框；悬浮 {floating_cells} → {after}"


def down_menu(d, *moves):
    """q slid down to where a swipe opens its menu (45 dp: the 36 dp threshold passed), then each (dx, dy) in dp
    from q's middle in one jump, as a quick finger: the screen at the end and the last point"""
    q = d.keys(refresh=True)["q"]
    p = d.dpx()
    at = lambda dx, dy: (q[0] + dx * p, q[1] + dy * p)
    finger(d, ("down", *q), *[("move", *at(0, dy)) for dy in (15, 30, 45)], ("sleep", 0.3),
            *[step for m in moves for step in (("move", *at(*m)), ("sleep", 0.25))])
    return d.screen(), at(*moves[-1]) if moves else at(0, 45)


@case("KB-115", mutates=True, visual=True)
def kb115(d):
    from uat import add_im
    add_im(d, "双拼")
    q_up_command(d, "编辑菜单", "命令列表：编辑菜单", way="下滑")
    d.open_page("text")
    d.clear()
    edit = ("全选", "剪切", "复制", "粘贴", "撤销")
    s, at = down_menu(d, (0, 160))
    d.shot("full", "下滑出编辑菜单，接着往下走：菜单还在")
    on = [n.text for n in s.nodes if n.text in edit and not n.key]
    finger(d, ("up", *at))
    time.sleep(0.8)
    s, at = down_menu(d, (0, 0))
    d.shot("full", "下滑出编辑菜单，一下滑回 q 上：菜单还在，没有一项亮着")
    back_on = [n.text for n in s.nodes if n.text in edit and not n.key]
    finger(d, ("up", *at))
    time.sleep(0.8)
    closed = not [n.text for n in d.screen().nodes if n.text in edit and not n.key]
    check(len(on) == 5 and back_on == on and closed, f"编辑菜单往下走 {on}，滑回 q 上 {back_on}，松开后{'收起' if closed else '还在'}")

    q_up_command(d, "选输入法", "命令列表：选输入法", way="下滑")
    d.open_page("text")
    d.clear()
    back_to_pinyin(d)
    s, at = down_menu(d)
    cells = menu_cells(s)
    finger(d, ("up", *at))
    time.sleep(1.0)
    first = im_name(d)
    check(len(cells) == 4 and first == cells[1], f"下滑直接松开换到「{first}」，菜单 {cells}")

    back_to_pinyin(d)
    s, at = down_menu(d, (0, 80), (0, 160))
    d.shot("full", "下滑出输入法菜单后手指接着往下走：菜单还在")
    kept_open = len(menu_cells(s)) == 4
    finger(d, ("up", *at))
    time.sleep(1.0)
    drift = im_name(d)
    check(kept_open and drift == cells[1], f"接着往下走后菜单 {menu_cells(s)}，松开换到「{drift}」")

    back_to_pinyin(d)
    s, at = down_menu(d, (60, 80))
    d.shot("full", "下滑后右挪一格")
    finger(d, ("up", *at))
    time.sleep(1.0)
    side = im_name(d)
    check(side == cells[2], f"右挪一格松开换到「{side}」，菜单 {cells}")

    s, at = down_menu(d, (0, 0))
    d.shot("full", "下滑出输入法菜单后一下滑回 q 上：菜单还在，没有一项亮着")
    stays = menu_cells(s)
    finger(d, ("up", *at))
    time.sleep(1.0)
    back, typed = im_name(d), d.field_text() or ""
    closed = not menu_cells(d.screen())
    check(len(stays) == 4 and closed and back == side and typed == "", f"滑回键上：菜单 {stays}，松开后{'收起' if closed else '还在'}、「{back}」，框里「{typed}」")
    return f"编辑菜单往下走 {len(on)} 格还在、滑回也在、松开收起；下滑菜单 {cells}：松开 {first}，往下走仍 {drift}，右挪 {side}，滑回不变"


@case("KB-145", mutates=True, visual=True)
def kb145(d):
    d.open_page("text")
    d.hold(d.keys(refresh=True)["globe"], 900)
    time.sleep(1.0)
    s = d.screen()
    check(s.find(text="选择输入法", where="all"), f"长按地球键后屏幕上 {s.texts('all')[:10]}")
    ours, sys_ = s.find(text="输入法", where="all"), s.find(text="系统输入法设置", where="all")
    d.shot("full", "长按地球键：框下面 输入法 和 系统输入法设置")
    check(ours and sys_, f"框下面的按钮：{s.texts('all')[-6:]}")
    d.tap(sys_.c, 1.5)
    top = d.top_activity()
    d.shot("full", "点 系统输入法设置：系统的输入法设置页")
    check("settings" in top.lower(), f"点了以后是 {top}，不是系统设置")
    d.back(1.5)
    d.open_page("text")
    check("globe" in d.keys(refresh=True), "回来后键盘没弹出")
    return f"框下面 输入法、系统输入法设置；点了打开 {top}"


@case("KB-116", mutates=True, visual=True)
def kb116(d):
    listed = q_up_command(d, "选中至文首", "命令列表：光标到结尾后面是选中至文首、选中至文尾", way="下滑")
    at = listed.index("光标到结尾") if "光标到结尾" in listed else -1
    check(at >= 0 and listed[at + 1:at + 3] == ["选中至文首", "选中至文尾"], f"命令列表 {listed}")
    q_up_command(d, "选中至文尾", "w 下滑设成选中至文尾", way="下滑", key="w")
    # 打着拼音时 Q 下滑的那一步：开关开着（默认）什么也不做，见 KB-351
    home(d, "按键")
    d.switch("打字时不触发编辑类滑动", False)
    d.step("多行框")
    testbed_field(d, "multiline")
    d.type("hello")
    d.enter()
    d.enter()
    d.type("world")
    d.enter()
    time.sleep(0.5)
    ml = lambda: d.testbed_state()["multiline"]
    t = ml()["text"]
    check(t == "hello\nworld", f"框里是 {t!r}")
    for _ in range(3):
        d.sh("input keyevent KEYCODE_DPAD_LEFT")
    time.sleep(0.5)
    sel = lambda: (lambda f: (min(f["selStart"], f["selEnd"]), max(f["selStart"], f["selEnd"])))(ml())
    if sel() != (8, 8):
        raise Blocked(f"光标没放到 wo 后面：{sel()}")
    p = d.dpx()

    def down(key):
        x, y = d.keys(refresh=True)[key]
        d.swipe((x, y), (x, y + 60 * p), 150, after=0.8)

    down("q")
    s1 = sel()
    d.shot("app", "Q 下滑：从开头选到 wo 后面")
    check(s1 == (0, 8), f"选中至文首后选区 {s1}")
    down("w")
    s2 = sel()
    d.shot("app", "W 下滑：开头不动，选到末尾")
    check(s2 == (0, 11), f"接着选中至文尾后选区 {s2}")
    d.sh("input keyevent KEYCODE_MOVE_END")
    time.sleep(0.4)
    if sel() != (11, 11):
        raise Blocked(f"光标没放到末尾：{sel()}")
    d.type("nihao")
    d.cands()
    down("q")
    time.sleep(0.5)
    f = ml()
    s3 = sel()
    check(f["text"] == "hello\nworld你好" and s3 == (0, 13), f"打着拼音选中至文首后框里 {f['text']!r}，选区 {s3}")
    d.step("网页框")
    open_url(d, "text")
    d.type("hello")
    d.enter()
    time.sleep(0.5)
    web = lambda: d.field_text()
    check(web() == "hello", f"网页框里 {web()!r}")
    for _ in range(2):
        d.sh("input keyevent KEYCODE_DPAD_LEFT")
    time.sleep(0.3)
    # 选到 hel，再选中至文尾：先把光标放到开头再发键，顺序乱了或没放光标，退格后剩 hello 或 hel
    down("q")
    down("w")
    d.shot("app", "网页框：Q 下滑再 W 下滑，整段选中")
    d.sh("input keyevent KEYCODE_DEL")
    time.sleep(0.5)
    w = web()
    check(w == "", f"网页框选中至文首、文尾后退格，框里 {w!r}")
    d.step("终端框")
    testbed_field(d, "terminal", page="behavior")
    d.type("ls")
    d.enter()
    time.sleep(0.5)
    t = d.testbed_state()["terminal"]["text"]
    if t != "ls":
        raise Blocked(f"终端框没打进 ls：{t!r}")
    told = "这个输入框不能选中文字"
    down("q")
    d.wait(lambda s: s.find(contains=told, where="all"), 5, step=0.2, what=f"提示条「{told}」")
    d.shot("ime", "终端框 Q 下滑：提示条说不能选中，什么也没发")
    term = d.testbed_state()["terminal"]
    check(term["text"] == "ls" and term["focused"], f"终端框里 {term['text']!r}，焦点 {term['focused']}")
    return f"多行框 {s1} → {s2}；打着拼音 {s3}；网页框整段选中；终端框只提示"


@case("KB-117", base="B0-九键", mutates=True, visual=True)
def kb117(d):
    p, st = script("04-panels"), script("14-settings")
    d.open_page("text")
    d.clear()
    before = p.column_texts(d)
    dp = d.dpx()

    def undo(what):
        u = d.wait(lambda s: s.find(text="撤销", where="all"), 5, step=0.2, what=f"{what}后提示条的撤销")
        d.tap(u.c, 0.8)

    q = p.item_of(d, "？", "?")
    menu = p.hold_item(d, q)
    d.shot("kb", "1. 长按 ? 松开：菜单留着，三项有图标和字，? 显示按下的底色")
    check({"移到最前", "编辑这一列…"} <= set(menu) and p.menu_pick(menu, p.REMOVE), f"长按 ? 的菜单是 {sorted(menu)}")
    check(not (d.field_text() or ""), f"长按松开后框里有「{d.field_text()}」")
    d.tap(menu["移到最前"].c, 0.8)
    now = p.column_texts(d)
    check(now and now[0] in ("？", "?"), f"移到最前后左列是 {now}（之前 {before}）")
    check(d.screen().find(text="已移到最前", where="all"), "没有提示「已移到最前」")
    undo("移到最前")
    time.sleep(0.5)
    check(p.column_texts(d)[:3] == before[:3], f"撤销后左列 {p.column_texts(d)}（之前 {before}）")
    p.hold_item(d, p.item_of(d, "？", "?"), pick="移到最前")
    q = p.item_of(d, "？", "?")
    # a key away from the menu: the tap only puts the menu away
    kb = d.screen().find(rid="keyboard_view", where="ime")
    shown, bar = p.column_texts(d), d.candidates()
    menu = p.hold_item(d, q)
    check("移到最前" not in menu and "编辑这一列…" in menu, f"已在最前，菜单 {sorted(menu)}")
    d.tap((kb.b[2] - (kb.b[2] - kb.b[0]) // 3, (kb.b[1] + kb.b[3]) // 2), 0.8)
    check(not p.menu_nodes(d.screen()) and not (d.field_text() or ""), f"点菜单外面后：菜单 {sorted(p.menu_nodes(d.screen()))}，框里「{d.field_text()}」")
    # the tap lands on the 3 6 9 keys: leaked through it would start a pinyin, not commit
    check(not d.preedit() and d.candidates() == bar and p.column_texts(d) == shown,
          f"点菜单外面后：编码「{d.preedit()}」，候选 {d.candidates()[:4]}，左列 {p.column_texts(d)}（之前 {shown}）")
    # the menu takes no focus: a tap on the app closes it and goes on to the field
    menu = p.hold_item(d, p.item_of(d, "？", "?"))
    f = d.field()
    check(menu and f, f"再长按 ? 后：菜单 {sorted(menu)}，焦点框 {f}")
    d.tap(f.c, 0.8)
    s = d.screen()
    check(not p.menu_nodes(s) and s.find(rid="keyboard_view", where="ime") and not (d.field_text(s) or ""),
          f"点框后：菜单 {sorted(p.menu_nodes(s))}，键盘在 {bool(s.find(rid='keyboard_view', where='ime'))}，框里「{d.field_text(s)}」")
    held = p.column_all(d)
    t = p.item_of(d, "～", "~")
    x, y = t.c
    d.touch(("down", x, y), ("sleep", 0.9), ("move", x + int(21 * dp), y - int(27 * dp)), ("up", x + int(21 * dp), y - int(27 * dp)))
    time.sleep(0.6)
    menu = p.menu_nodes(d.screen())
    remove = p.menu_pick(menu, p.REMOVE)
    check(remove and remove.text in ("删除「～」", "删除「~」") and not (d.field_text() or ""), f"漂移后松开：菜单 {sorted(menu)}，框里「{d.field_text()}」")
    d.tap(remove.c, 0.8)
    # read before any scrolling, which would put the notice away
    shown = p.column_texts(d)
    check(d.screen().find(contains="已删除「", where="all"), "没有提示「已删除「～」」")
    check("～" not in shown and "~" not in shown, f"删了 ~ 后左列还有：{shown}")
    undo("删除")
    time.sleep(0.5)
    check(p.column_all(d) == held, f"撤销删除后左列 {p.column_all(d)}（之前 {held}）")
    p.hold_item(d, p.item_of(d, "～", "~"), pick=p.REMOVE)
    nine = p.column_all(d)
    d.open_page("url")
    url = p.item_of(d, ".com")
    p.hold_item(d, url, pick=p.REMOVE)
    urls = p.column_all(d)
    check(".com" not in urls, f"网址框删了 .com 后：{urls}")
    d.open_page("text")
    again = p.column_all(d)
    check(again == nine, f"普通框的九键左列变了：{again}（之前 {nine}）")
    n = p.column(d)[0][1]
    p.hold_item(d, n, pick="编辑这一列…")
    d.wait(lambda s: s.find(text="确定"), 10, what="滑动列的编辑框")
    d.shot("app", "5. 编辑这一列…：滑动列卡片上九键的编辑框")
    s = d.screen()
    check(s.find(text="九键") or s.find(contains="九键"), f"编辑框不是九键的：{s.texts()[:12]}")
    # a command for step 9: its menu and notice name it
    d.tap_text("加命令…", where="all", scroll=False, after=0.8)
    st.command_tab(d, "复制")
    d.tap_text("复制", where="all", scroll=False, after=0.8)
    st.dialog_ok(d)
    d.open_page("text")
    added = p.column_all(d)
    check(added[-1:] == ["复制"], f"加了复制后九键左列最后不是复制：{added}")
    v = p.column_node(d)
    x0, y0, x1, y1 = v.b
    cx = (x0 + x1) // 2
    d.touch(("down", cx, y1 - 20), *[("move", cx, y1 - 20 - (y1 - y0) * i // 12) for i in range(1, 6)], ("sleep", 1.0))
    held = p.menu_nodes(d.screen())
    d.touch(("up", cx, y1 - 20 - (y1 - y0) * 5 // 12))
    time.sleep(0.5)
    check(not held and not p.menu_nodes(d.screen()), f"滑到一半停住弹了菜单：{sorted(held)}")
    d.step("7. 菜单开着按返回")
    shown = p.column_texts(d)
    menu = p.hold_item(d, p.column(d)[0][1])
    check(menu, "长按第一项没弹出菜单")
    d.back(0.8)
    s = d.screen()
    check(not p.menu_nodes(s) and s.find(rid="keyboard_view", where="ime") and not (d.field_text(s) or ""),
          f"按返回后：菜单 {sorted(p.menu_nodes(s))}，键盘在 {bool(s.find(rid='keyboard_view', where='ime'))}，框里「{d.field_text(s)}」")
    check(p.column_texts(d) == shown, f"按返回后左列 {p.column_texts(d)}（之前 {shown}）")
    d.step("8. 菜单开着回桌面")
    menu = p.hold_item(d, p.column(d)[0][1])
    check(menu, "长按第一项没弹出菜单")
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(1.5)
    s = d.screen()
    check(not p.menu_nodes(s), f"回桌面后还有菜单 {sorted(p.menu_nodes(s))}")
    d.open_page("text")
    s = d.screen()
    check(not p.menu_nodes(s), f"回来点框后还有菜单 {sorted(p.menu_nodes(s))}")
    d.step("9. 删掉第 5 步加的复制，等 4 秒")
    menu = p.hold_item(d, p.item_of(d, "复制"))
    remove = p.menu_pick(menu, p.REMOVE)
    check(remove and remove.text == "删除「复制」", f"复制的菜单是 {sorted(menu)}")
    d.tap(remove.c, 0.8)
    check(d.screen().find(contains="已删除「复制」", where="all"), "没有提示「已删除「复制」」")
    time.sleep(4.0)
    check(not d.screen().find(text="撤销", where="all"), "4 秒后提示条的撤销还在")
    left = p.column_all(d)
    check("复制" not in left, f"删了复制后左列还有：{left}")
    return f"移到最前后 {now[:3]}、撤销；漂移松开不选；删 ~ 撤销；网址删 .com 后 {urls}；编辑框九键；滑停不弹；返回、回桌面关菜单；删除「复制」3 秒后不能撤销"


@case("KB-118", mutates=True, visual=True)
def kb118(d):
    st, p = script("14-settings"), script("04-panels")
    command = "选中至文首"
    st.scroll_list_edit(d, "数字键盘")
    d.tap_text("加命令…", where="all", scroll=False, after=0.8)
    st.command_tab(d, command)
    d.tap_text(command, where="all", scroll=False, after=0.8)
    d.shot("app", "数字键盘那一类最后多了选中至文首的图标")
    st.dialog_ok(d)
    d.step("多行框")
    testbed_field(d, "multiline")
    d.type("hello")
    d.enter()
    d.enter()
    d.type("world")
    d.enter()
    time.sleep(0.5)
    ml = lambda: d.testbed_state()["multiline"]
    t = ml()["text"]
    if t != "hello\nworld":
        raise Blocked(f"多行框里是 {t!r}")
    for _ in range(3):
        d.sh("input keyevent KEYCODE_DPAD_LEFT")
    time.sleep(0.5)
    sel = lambda: (lambda f: (min(f["selStart"], f["selEnd"]), max(f["selStart"], f["selEnd"])))(ml())
    if sel() != (8, 8):
        raise Blocked(f"光标没放到 wo 后面：{sel()}")
    p.key(d, "numbers")
    p.column_tap(d, command, after=0.8)
    s1, t1 = sel(), ml()["text"]
    d.shot("app", "多行框点列里的选中至文首：从开头选到 wo 后面，字没变")
    check(s1 == (0, 8) and t1 == t, f"点列里的选中至文首后选区 {s1}，框里 {t1!r}")
    d.step("终端框")
    testbed_field(d, "terminal", page="behavior")
    d.type("ls")
    d.enter()
    time.sleep(0.5)
    term = lambda: d.testbed_state()["terminal"]
    if term()["text"] != "ls":
        raise Blocked(f"终端框没打进 ls：{term()['text']!r}")
    p.key(d, "numbers")
    told = "这个输入框不能选中文字"
    p.column_tap(d, command, after=0.3)
    d.wait(lambda s: s.find(contains=told, where="all"), 5, step=0.2, what=f"提示条「{told}」")
    d.shot("ime", "终端框点列里的选中至文首：提示条说不能选中，什么也没发")
    f = term()
    check(f["text"] == "ls" and f["focused"], f"终端框里 {f['text']!r}，焦点 {f['focused']}")
    return f"多行框选区 {s1}；终端框只提示，框里 {f['text']!r}"


SIDE = ("backspace", "page-up", "page-down", "enter")


def side_order(d):
    """展开候选's right column, top to bottom, by scene id"""
    keys = board_keys(d, need=True)
    if any(i not in keys for i in SIDE):
        raise Blocked(f"展开候选右边一列缺 {[i for i in SIDE if i not in keys]}")
    return sorted(SIDE, key=lambda i: keys[i][0][1])


case("KB-132",
     needs="jvm,iosunit,harmonyunit:ExpandedBackspaceUatTest 的 overTheNineKeysTheColumnHasBackspaceOnTopAndItDeletes，iOS harness 的 NineColumnHarnessTests.testTheSideFollowsTheKeyboardsBackspace，鸿蒙 harness 的 BoardsHarness 的 sideFollowsTheKeyboardsBackspace")(lambda d: None)
case("KB-133",
     needs="jvm,iosunit,harmonyunit:ExpandedBackspaceUatTest 的 overTheOtherKeyboardsTheColumnIsAsBefore，iOS harness 的 NineColumnHarnessTests.testTheSideFollowsTheKeyboardsBackspace，鸿蒙 harness 的 BoardsHarness 的 sideFollowsTheKeyboardsBackspace")(lambda d: None)
case("KB-134",
     needs="jvm,iosunit,harmonyunit:ExpandedBackspaceUatTest 的 floatingAndOneHandedAlike、turnedAlike、splitAlike，iOS harness 的 NineColumnHarnessTests.testTheSideOneHanded，鸿蒙 harness 的 BoardsHarness 的 sideAlikeInEveryStyle")(lambda d: None)
case("KB-135",
     needs="jvm,iosunit,harmonyunit:ExpandedBackspaceUatTest 的 anOwnLayoutIsFollowedWhereItsBackspaceIs，iOS harness 的 NineColumnHarnessTests.testTheSideFollowsAnOwnLayout，鸿蒙 harness 的 BoardsHarness 的 sideFollowsAnOwnLayout")(lambda d: None)


def nine_expanded(d):
    """ni on the nine keys, the candidates expanded; the board's ⌫ before it, as bounds"""
    keys = board_keys(d, need=True)
    bk = keys.get("backspace")
    if not bk:
        raise Blocked("九键上没有 ⌫")
    # by their letters: turned, the number area beside the keyboard has a 6 and a 4 of the same ids
    d.press("mno", after=0.3)
    d.press("ghi", after=0.6)
    script("05-toolbar").ime(d, desc="展开候选词列表")
    time.sleep(0.6)
    return bk[0]


@case("KB-136", base="B0-九键", visual=True)
def kb136(d):
    out = []

    def look(turned):
        board = nine_expanded(d)
        d.shot("kb", ("横屏" if turned else "竖屏") + "九键展开候选：右边一列 ⌫ 在最上")
        order = side_order(d)
        check(order == ["backspace", "page-up", "page-down", "enter"], f"右边一列是 {order}")
        col = board_keys(d)["backspace"][0]
        # the same corner: the column's right edge is the board's ⌫'s, give or take the panel's gaps
        check(abs(col[2] - board[2]) <= board[2] * 0.05, f"⌫ 不在右边：{col}，键盘上的在 {board}")
        out.append(f"{'横' if turned else '竖'}屏 ⌫ {col}（键盘上 {board}）")

    d.step("竖屏")
    look(False)
    d.step("横屏")
    d.rotate(1)
    try:
        d.open_page("text")
        d.clear()
        look(True)
    finally:
        d.rotate(0)
    return "；".join(out)


@case("KB-137", base="B0-笔画", visual=True)
def kb137(d):
    keys = board_keys(d, need=True)
    bk = keys.get("backspace")
    if not bk:
        raise Blocked("笔画键盘上没有 ⌫")
    d.shot("kb", "笔画键盘：乛 丶 在键的上下正中")
    for f in "丨乛一":
        d.press(f)
    script("05-toolbar").ime(d, desc="展开候选词列表")
    time.sleep(0.6)
    d.shot("kb", "笔画展开候选：右边一列 ⌫ 在最上")
    order = side_order(d)
    check(order == ["backspace", "page-up", "page-down", "enter"], f"右边一列是 {order}")
    col = board_keys(d)["backspace"][0]
    check(abs(col[2] - bk[0][2]) <= bk[0][2] * 0.05, f"⌫ 不在右边：{col}，键盘上的在 {bk[0]}")
    return f"⌫ {col}（键盘上 {bk[0]}）"


def blocks(d):
    """for each candidate on the bar, left to right: whether a block is drawn behind it (首选加底色), read off the
    screen: the step at its top edge (the block is inset 5 dp top and bottom), just inside its left edge; a picture
    behind the bar shades from top to bottom too, never in a step"""
    s = d.screen()
    bar = s.find(rid="candidate_view", where="ime")
    check(bar, "没有候选栏")
    im, px = d.png(), d.dpx()
    out = []
    for item in sorted(bar.kids, key=lambda n: n.b[0]):
        x = int(item.b[0] + 3 * px)
        column = [im.getpixel((x, y))[:3] for y in range(item.b[1] + 2, int(item.b[1] + 16 * px))]
        out.append(max(sum(abs(a - b) for a, b in zip(p, q)) for p, q in zip(column, column[4:])) >= 12)
    return out


def first_block(d, on):
    """首选加底色 under 外观 → 大小与样式 (off on a fresh install); whether it was changed"""
    home(d, "外观")
    d.tap_text("大小与样式", scroll=False, after=1.0)
    return d.switch("首选加底色", on)


def first_only(d, note):
    d.open_page("text")
    d.clear()
    d.type("nihao")
    c = d.cands(want="你好")
    b = blocks(d)
    d.shot("kb", note)
    check(b[:1] == [True] and not any(b[1:]), f"{note}：底色 {b[:6]}（候选 {c[:6]}）")
    return b


@case("KB-127", mutates=True, visual=True)
def kb127(d):
    st, seen = script("14-settings"), []
    first_block(d, True)
    try:
        # a release build starts with Pixel
        st.pick_theme(d, "Material")
        first_only(d, "Material 浅色：第一个候选「你好」垫着青绿调淡的圆角底色，别的没有")
        seen.append("Material 浅色")
        more = d.screen().find(desc="展开候选词列表", where="ime")
        check(more, "候选栏上没有展开按钮")
        d.tap(more.c, 0.8)
        d.shot("kb", "展开候选：第一个还在上面的候选栏里带底色，表格里的都没有底色")
        less = d.screen().find(desc="隐藏候选词列表", where="ime")
        check(less, "展开后没有收起按钮")
        d.tap(less.c, 0.8)
        d.sh("cmd uimode night yes")
        time.sleep(1.5)
        first_only(d, "Material 深色：第一个候选垫着调淡的主题色")
        seen.append("Material 深色")
        d.sh("cmd uimode night no")
        time.sleep(1.5)
        for name, note in (("Pixel", "蓝色调淡"), ("动态取色", "系统取色调淡"), ("墨灰", "主题色和黑底太近，白色调淡"),
                           ("液态玻璃", "主题色调淡，垫在图片背景上也看得出"), ("霓虹赛博", "主题色调淡，垫在图片背景上也看得出"),
                           ("国风·天青", "主题色调淡，垫在图片背景上也看得出")):
            st.pick_theme(d, name)
            first_only(d, f"{name}：第一个候选垫着{note}的底色")
            seen.append(name)
    finally:
        d.sh("cmd uimode night no")
        st.pick_theme(d, "Material")
        first_block(d, False)
    return f"{'、'.join(seen)}：只有第一个候选有底色；展开时表格里没有"


@case("KB-128", base="B0-设置", mutates=True, visual=True)
def kb128(d):
    def after_space(note):
        d.open_page("text")
        d.clear()
        d.type("nihao")
        d.cands(want="你好")
        d.space()
        d.expect_field("你好")
        time.sleep(1.0)
        c = d.cands()
        check(c, "「你好」后没有联想")
        b = blocks(d)
        d.shot("kb", note)
        return c, b
    first_block(d, True)
    try:
        c_off, off = after_space("关着空格上屏联想词：联想词都没有底色")
        check(not any(off), f"关着时联想词有底色：{off[:6]}（{c_off[:6]}）")
        d.open_settings()
        d.goto("通用输入")
        d.switch("空格上屏联想词", True)
        c, on = after_space("开着空格上屏联想词：空格会上屏的那个联想词有底色")
        check(sum(on) == 1 and on.index(True) <= 1, f"开着时底色 {on[:6]}（{c[:6]}）")
    finally:
        d.open_settings()
        d.goto("通用输入")
        d.switch("空格上屏联想词", False)
        first_block(d, False)
    return f"关着：联想 {c_off[:3]} 都没有底色；开着：第 {on.index(True) + 1} 个有"


@case("KB-129", base="B0-设置", mutates=True, visual=True)
def kb129(d):
    def none(note):
        d.open_page("text")
        d.clear()
        d.type("nihao")
        d.cands(want="你好")
        b = blocks(d)
        d.shot("kb", note)
        check(not any(b), f"{note}：底色 {b[:6]}")
    none("新装：第一个候选和别的一样没有底色")
    check(not first_block(d, False), "新装时首选加底色是开着的")
    row = d.row("首选加底色")
    told = [n.text for n in row.walk() if n.text] if row else []
    check(any("按空格会上屏的那个候选" in t for t in told), f"说明是 {told}")
    d.shot("full", "大小与样式：首选加底色默认关着")
    try:
        first_block(d, True)
        first_only(d, "打开首选加底色：第一个候选有底色")
    finally:
        first_block(d, False)
    none("又关掉：第一个候选没有底色")
    return f"新装没有底色、开关关着，说明「{told[-1]}」；打开有底色，关掉又没有"


case("KB-130", needs="jvm:BarLookTest.theBlockTakesTheCandidatesOwnShape、youmo-scene 的 the_sample_bar_draws_the_block")(lambda d: None)


@case("KB-131", base="B0-实体", visual=True)
def kb131(d):
    hk = script("17-hardware-keyboard")
    hk.typ(d, "nihao")
    s = d.screen()
    c = hk.fcands(s)
    check(c[:1] == ["你好"], f"小窗的候选 {c[:4]}")
    d.shot("full", "实体键盘 nihao：小窗里第一个候选高亮，别的候选都没有底色")
    hk.key(d, "ESC")
    return f"小窗 {c[:3]}，第一个高亮（看图）"


def roll_across(d, b, keys):
    """from the key's middle, keys of its width across (left when negative), in one shell of input motionevent"""
    x, y = (b[0] + b[2]) // 2, (b[1] + b[3]) // 2
    w = b[2] - b[0]
    d.touch(("down", x, y), ("move", int(x + w * keys / 2), y), ("up", int(x + w * keys), y))
    time.sleep(0.6)


@case("KB-140")
def kb140(d):
    d.open_page("text")
    d.clear()
    d.type("ag")
    want = d.preedit()
    d.clear()
    kb = d.need_keyboard()
    nodes = {n.key: n.b for n in kb.walk() if n.clickable and n.key in ("g", "enter")}
    if set(nodes) != {"g", "enter"}:
        raise Blocked(f"键盘上找到的键 {sorted(nodes)}，要 g 和 enter")
    d.type("a")
    roll_across(d, nodes["g"], 0.9)
    near = d.preedit()
    check(near == want, f"g 往右滑 0.9 个键，拼音行「{near}」，打 ag 是「{want}」")
    d.clear()
    d.type("a")
    roll_across(d, nodes["g"], 1.2)
    far = d.preedit()
    check(far == "a", f"g 往右滑 1.2 个键，拼音行「{far}」")
    roll_across(d, nodes["enter"], -1.0)
    s = d.screen()
    p, t = d.preedit(s), d.field_text(s)
    check(p == "a" and not t, f"回车往左滑出半个键：拼音行「{p}」，框里「{t}」")
    d.clear()
    return f"0.9 个键「{near}」（同 ag），1.2 个键「{far}」，回车滑出后拼音行「{p}」、框里「{t}」"


def as_text(d, st, key):
    """[key]'s 下滑 (its preset command) set 显示成文字 in its dialog"""
    _, box = st.as_text_box(d, key)
    # a run again finds it ticked: a tap would untick it
    if not box.checked:
        d.tap(box.c, 0.4)
    st.dialog_ok(d)


@case("KB-119", mutates=True, visual=True)
def kb119(d):
    from uat import pinyin_keyboard
    st = script("14-settings")
    st.slots_tab(d, "全键盘")
    for key in ("c", "v", "z", "x", "a"):
        as_text(d, st, key)
    d.shot("full", "按键字符和快捷键的全键盘：c v z x a 下滑画短名，y 照旧是图标")
    d.open_page("text")
    d.shot("kb", "26 键：c v z x a 画复制 粘贴 撤销 剪切 全选，y 是重做的图标；字清楚、不叠")
    d.step("九键")
    st.slots_tab(d, "九键")
    for key in ("2", "8"):
        as_text(d, st, key)
    pinyin_keyboard(d, "九键")
    d.open_page("text")
    d.switch_im("拼音")
    d.shot("kb", "九键：2 画复制、8 画粘贴，9 是撤销的图标")
    d.step("紧凑")
    pinyin_keyboard(d, "全键盘")
    st.appearance_tab(d, "大小与样式")
    choose(d, "键盘高度", "紧凑")
    d.open_page("text")
    d.switch_im("拼音")
    d.shot("kb", "紧凑 26 键：短名小一号或画回图标，不叠")
    return "26 键、九键、紧凑各截一张，看图"


def alias(d, field, words=(), english=None):
    """[field] (a 显示为) typed: [english] on 英文 with its first letter shifted, else each (pinyin, word) picked"""
    d.tap(field.c, 0.8)
    if english:
        d.switch_im("英文")
        d.press("shift", after=0.4)
        d.type(english)
        d.type(" ")
        d.switch_im("拼音")
    for pinyin, word in words:
        d.type(pinyin)
        d.cands(want=word)
        d.pick(word)
    d.hide_keyboard()


def labelled(d, st, key, words=(), english=None, text=None):
    """[key]'s 下滑 set 显示成文字 (or to the text [text], a (pinyin, word)) and its 显示为 typed as alias() does
    (nothing given: left empty)"""
    if text:
        st.key_dialog(d, key)
        st.dialog_text(d, "下滑", *text)
        field = d.wait(lambda s: s.find(rid="swipe_slot_text_label"), 5, what="文字的显示为")
    else:
        _, box = st.as_text_box(d, key)
        if not box.checked:
            d.tap(box.c, 0.4)
        field = d.wait(lambda s: s.find(rid="swipe_slot_label"), 5, what="显示为")
        check(field.enabled, f"{key}：勾了显示成文字，显示为还是灰的")
    if words or english:
        alias(d, field, words, english)
    st.dialog_ok(d)


@case("KB-141", mutates=True, visual=True)
def kb141(d):
    st = script("14-settings")
    st.slots_tab(d, "全键盘")
    labelled(d, st, "c", english="copy")
    labelled(d, st, "x", [("jianxia", "剪下"), ("lai", "来")])
    labelled(d, st, "v", [("dakai", "打开"), ("jiantieban", "剪贴板")])
    labelled(d, st, "m", [("youxiang", "邮箱")], text=("dianziyoujian", "电子邮件"))
    labelled(d, st, "z")
    d.open_page("text")
    d.switch_im("拼音")
    d.shot("kb", "c 画整个「Copy」，x 画「剪下来」，v 画「打开…」，m 画「邮箱」（不是「电子…」），z 画「撤销」；都没有图标、不叠")
    for key, said in (("c", "气泡写「复制」，不是「Copy」"), ("m", "气泡是「电子邮件」，不是「邮箱」")):
        k = d.keys(refresh=True)[key]
        d.touch(("down", k[0], k[1]), ("move", k[0], k[1] + 40), ("move", k[0], k[1] + 130), ("sleep", 0.6))
        try:
            d.shot("kb", f"按住 {key} 下滑：{said}", png=d.adb("exec-out", "screencap", "-p", binary=True))
        finally:
            d.touch(("up", k[0], k[1] + 130))
    d.clear()
    return "键盘一张、两个气泡，看图"


case("KB-146", platforms="harmony", needs="harmonyunit:SwipesHarness 的 spaceSlideMovesTheCursorAndSelects")(lambda d: None)


case("KB-147", platforms="harmony", needs="harmonyunit:SwipesHarness 的 backspaceTapSlideAndHold")(lambda d: None)


@case("KB-346", mutates="learn", platforms="harmony", needs="harmony:UAT 包的网页框")
def kb346(d):
    shown = script("08-english").harmony_web(d, "q")
    d.type("nihao women ")
    time.sleep(1)
    typed = shown()
    d.slide("backspace", -1)
    said = (d._node("said") or {}).get("text", "")
    time.sleep(1)
    kept = shown()
    d.shot("ime", "网页框里 ⌫ 左滑后")
    d.bksp()
    time.sleep(1)
    one = shown()
    check(typed == "你好我们|", f"打完后网页框里是「{typed}」")
    check(kept == typed, f"⌫ 左滑后网页框里是「{kept}」")
    check(said == "这个页面不能滑动选字", f"提示「{said}」")
    check(one == "你好我|", f"再点 ⌫ 后是「{one}」")
    return f"「{typed}」左滑后「{kept}」，提示「{said}」，点 ⌫ 后「{one}」"


case("KB-148", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 letterSwipesHoldAndQuickTaps")(lambda d: None)


case("KB-150", platforms="harmony", needs="harmonyunit:SwipesHarness 的 backspaceUpClearsDownRestores")(lambda d: None)


case("KB-151", platforms="harmony", needs="harmonyunit:SwipesHarness 的 spaceSlideMovesInThePreedit")(lambda d: None)


@case("KB-160", mutates="learn", platforms="harmony", needs="harmony:画的键盘上滑动")
def kb160(d):
    # the typing guard off, as the case's 前提 says
    d.settings(key_swipes="@1\tfirst-up\nfull/g.down\tswipe_select\nfull/s.down\tchoose_input_method\nfull/d.up\ttext:好的\nfull/h.up\tclipboard",
               swipe_guard_typing=False)
    d.type("nihao women ")
    # one straight line (uinput draws no bend): down past 滑选's 36 dp, then less than a line's 28 dp more, as each
    # step down after the first sideways one moves the free end a line. 0.9 of a row is that on a phone and unfolded
    width, row = d.key_size()
    d.slide("g", -4, 0.9 * row / width)
    kept = d.field_text()
    d.bksp()
    check(kept == "你好我们" and d.field_text() == "", f"滑选后「{kept}」，删后「{d.field_text()}」")
    d.slide("d", 0, -1.5)
    check(d.field_text() == "好的", f"d 上滑后「{d.field_text()}」")
    d.slide("s", 0, 1.5)
    d.type("ok")
    check(d.field_text() == "好的ok", f"s 下滑换到英文后打 ok「{d.field_text()}」")
    d.slide("h", 0, -1.5)
    check(d._node("clipboard"), "h 上滑没打开剪贴板")
    return f"「{d.field_text()}」"


case("KB-161", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 strokeFilterOnTheLetters")(lambda d: None)


case("KB-162", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 hiddenWhileBackspaceHeldStopsDeleting")(lambda d: None)


case("KB-163", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 swipeSelectUpALine")(lambda d: None)


@case("KB-149", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def kb149(d):
    d.slide("w", 7)
    check(not d.preedit() and d.field_text() == "", f"关着时划出「{d.preedit()}」「{d.field_text()}」")
    d.settings(key_drawing="Glide")
    d.slide("w", 7)
    c = d.cands()
    check("我" in c, f"候选 {c[:5]}")
    d.pick("我")
    d.type("ni")
    p = d.preedit()
    check(p == "ni", f"点按后拼音行「{p}」")
    return f"候选 {c[:3]}，拼音行「{p}」"

case("KB-169", platforms="harmony", needs="harmonyunit:BoardsHarness 的 pinyinOnFourteenEighteenAndZhuyinNine")(lambda d: None)


case("KB-170", base="B0-英文", platforms="harmony", needs="harmonyunit:BoardsHarness 的 englishNinePredicts")(lambda d: None)


case("KB-171", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 bracketsInPairs")(lambda d: None)


@case("KB-172", base="B0-双拼", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def kb172(d):
    said = []
    for name, keys in (("14 键", "r3c3 r1c4 r2c3 r3c2"), ("18 键", "r3c4 r1c6 r2c4 r3c2"), ("九键", "6 4 4 2")):
        d.choose_keyboard("shuangpin", name)
        # the keyboard's process ended while the settings were open: it starts with 拼音
        if keys.split()[0] not in d._keys:
            d.press("lang", 2, after=2)
        for k in keys.split():
            d.press(k)
        c = d.cands()
        check("你好" in c, f"{name}的候选 {c}")
        d.pick("你好")
        check(d.field_text() == "你好", f"{name}框里是「{d.field_text()}」")
        d.keep("backspace", 800)
        said.append(f"{name} {c[:2]}")
    return "；".join(said)


case("KB-173", platforms="harmony", needs="harmonyunit:BoardsHarness 的 zhuyinFullThenNineMultiTap")(lambda d: None)


case("KB-174", base="B0-英文", platforms="harmony", needs="harmonyunit:BoardsHarness 的 englishNineMultiTap")(lambda d: None)


@case("KB-175", mutates=True, platforms="harmony", needs="harmony:布局页")
def kb175(d):
    said = d.import_layout(os.path.join(REPO, "web/theme-maker/examples/layouts/k17.layout"))
    # the tables' keyboards are listed after them (N44)
    check("能用在：拼音、双拼" in said, said)
    for k in ("r3c4", "r1c6", "hjk", "r2c1", "r1c6"):
        d.press(k)
    c = d.cands()
    check("你好" in c[:5], f"候选 {c[:5]}")
    d.pick("你好")
    check(d.field_text() == "你好", f"框里是「{d.field_text()}」")
    return f"候选 {c[:3]}"


case("KB-301", platforms="harmony", needs="harmonyunit:KeySwipesHarness 的 swipeCommandsToTheEnds")(lambda d: None)


def _canvas(d):
    n = d._node("keyboard")
    check(n, "找不到键盘画布")
    return [int(v) for v in re.findall(r"-?\d+", n["bounds"])[:4]]


@case("KB-302", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb302(d):
    d.type("a")
    d.press("bksp")
    x0, y0, x1, y1 = _canvas(d)
    d.settings(keyboard_height_follow_theme=False, keyboard_height_percent=38, keyboard_height_percent_landscape=60,
               keyboard_side_padding_follow_theme=False, keyboard_side_padding=24, keyboard_side_padding_landscape=120,
               keyboard_bottom_padding_follow_theme=False, keyboard_bottom_padding=65, keyboard_bottom_padding_landscape=57,
               keyboard_bottom_flush=1)
    d.type("a")
    d.press("bksp")
    a0, b0, a1, b1 = _canvas(d)
    check(b1 - b0 > y1 - y0, f"键盘没变高：{y1 - y0} → {b1 - b0}")
    # dp as px on any of the emulators' densities (2 to 4)
    check(a0 - x0 >= 48 and x1 - a1 >= 48, f"左右没缩进：{x0}..{x1} → {a0}..{a1}")
    check(y1 - b1 >= 40, f"底边没抬高：{y1} → {b1}")
    d.type("nihao")
    check("你好" in d.cands(), "改了大小后打不出「你好」")
    return f"高 {y1 - y0}→{b1 - b0} px，左 {x0}→{a0}，底 {y1}→{b1}"


@case("KB-303", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb303(d):
    d.settings(letter_case="Upper", key_border_choice="Off", key_radius_choice="Round", popup_on_key_press=False)
    d.type("a")
    d.press("bksp")
    d.shot("kb", "字母大写、无边框、大圆角")
    d.type("nihao")
    check("你好" in d.cands(), "大写显示时打不出「你好」")
    return "截图看大写和无边框"


def _height(d, id):
    n = d._node(id)
    check(n, f"找不到 {id}")
    v = [int(x) for x in re.findall(r"-?\d+", n["bounds"])[:4]]
    return v[3] - v[1]


@case("KB-311", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb311(d):
    d.type("nihao")
    check("你好" in d.cands(), "打不出「你好」")
    plain, bar = _height(d, "cand-0"), _height(d, "expand")
    d.clear()
    d.settings(candidate_text_size=28)
    d.type("nihao")
    check("你好" in d.cands(), "候选字号 28 时打不出「你好」")
    big, tall = _height(d, "cand-0"), _height(d, "expand")
    check(big > plain * 1.2, f"候选字没变大：{plain} → {big} px")
    check(tall > bar, f"候选栏没变高：{bar} → {tall} px")
    d.shot("bar", "候选字号 28")
    return f"候选字高 {plain}→{big} px，栏高 {bar}→{tall} px"


@case("KB-312", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb312(d):
    from uat import _layout_texts
    d.type("nihao")
    bar = _height(d, "expand")
    d.clear()
    d.settings(**{"engine/CandidateReading": "Pinyin"})
    d.type("nihao")
    check("你好" in d.cands(), "注音时打不出「你好」")
    texts = _layout_texts(d.hdc.layout())
    check("nǐ" in texts and "hǎo" in texts, f"拼音注音没画出 nǐ hǎo：{[t for t in texts if t][:30]}")
    tall = _height(d, "expand")
    check(tall > bar, f"拼音注音时候选栏没变高：{bar} → {tall}")
    d.shot("bar", "候选词注音：拼音")
    d.pick("你好")
    d.expect_field("你好")
    d.clear()
    d.settings(**{"engine/CandidateReading": "Zhuyin"})
    d.type("nihao")
    check("你好" in d.cands(), "注音符号时打不出「你好」")
    texts = _layout_texts(d.hdc.layout())
    check("ㄋ" in texts and "ˇ" in texts, f"注音符号没画出来：{[t for t in texts if t][:30]}")
    check(_height(d, "expand") == bar, "注音符号时候选栏不该变高")
    d.shot("bar", "候选词注音：注音符号")
    return f"拼音栏高 {bar}→{tall} px，注音符号不变高"


@case("KB-313", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb313(d):
    d.settings(candidate_first_block=True)
    d.type("nihao")
    check("你好" in d.cands(), "首选词加底色时打不出「你好」")
    d.shot("bar", "首选词加底色")
    return "截图看第一个候选的底色"


@case("KB-314", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb314(d):
    d.settings(code_row_style="Embedded")
    d.type("nihao")
    check("你好" in d.cands(), "编码行嵌在键盘里时打不出「你好」")
    strip, bar = d._node("preedit"), d._node("expand")
    check(strip and "ni" in strip.get("text", ""), f"编码行里没有拼音：{strip}")
    s = [int(v) for v in re.findall(r"-?\d+", strip["bounds"])[:4]]
    b = [int(v) for v in re.findall(r"-?\d+", bar["bounds"])[:4]]
    check(abs(s[3] - b[1]) <= 4, f"编码行不在候选栏正上方：{s} / {b}")
    d.shot("kb", "编码行嵌在键盘里")
    d.clear()
    after = d._node("preedit")
    check(after and after["bounds"] == strip["bounds"], f"删完编码行没了或挪了：{after}")
    return f"编码行 {s[3] - s[1]} px 高，紧贴候选栏"


@case("KB-316", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb316(d):
    d.settings(code_row_style="InField")
    d.type("nihao")
    check("你好" in d.cands(), "编码在输入框里时打不出「你好」")
    bare = lambda t: re.sub(r"[' ]", "", t)
    shown = d.expect_field(lambda t: bare(t) == "nihao", msg="拼音没进输入框：框里是「{got}」")
    strip = d._node("preedit")
    check(not strip or "ni" not in strip.get("text", ""), f"编码进框了，键盘上方还浮着：{strip}")
    d.shot("kb", "编码在输入框里")
    d.pick("你好")
    d.expect_field("你好", msg="点「你好」后框里是「{got}」")
    d.type("zai")
    d.expect_field(lambda t: bare(t) == "你好zai", msg="再打的拼音没进框：「{got}」")
    d.bksp(3)
    d.expect_field("你好", msg="删完拼音框里是「{got}」")
    return f"打字时框里是「{shown}」"



case("KB-317", base="B0-英文", platforms="harmony", needs="harmonyunit:BoardsHarness 的 nineLettersOfAKey")(lambda d: None)


def _column(d, layout=None):
    """the number pad column's labels in view, top first"""
    nodes = uat._layout_nodes(layout or d.hdc.layout(), "side-")
    top = lambda n: int(re.findall(r"-?\d+", n["bounds"])[1])
    return [k[5:] for k, n in sorted(nodes.items(), key=lambda kn: top(kn[1]))]


def _column_undo(d):
    """the column, the line said and 撤销 tapped, from one reading: the line goes after 3 s"""
    time.sleep(0.5)
    layout = d.hdc.layout()
    said, undo = (d._node("said", layout) or {}).get("text", ""), d._node("undo-act", layout)
    if undo:
        d._click(*uat._middle(undo["bounds"]))
        time.sleep(1)
    return _column(d, layout), said, undo is not None


@case("KB-315", mutates="settings", platforms="harmony", needs="harmony:画的键盘")
def kb315(d):
    d.press("numbers", after=1)
    d._keys = None
    before = _column(d)
    d.hold_node("side--")
    second = [op for op in ("front", "edit", "remove") if d._node(f"column-menu-{op}")]
    removing = (d._node("column-menu-remove") or {}).get("text", "")
    d._tap_node("column-menu-front")
    moved, said, undid = _column_undo(d)
    undone = _column(d)
    d.hold_node("side-+")
    first = [op for op in ("front", "edit", "remove") if d._node(f"column-menu-{op}")]
    d._tap_node("column-menu-remove")
    removed, said2, undid2 = _column_undo(d)
    back = _column(d)
    d.hold_node("side-+")
    d._tap_node("column-menu-edit")
    time.sleep(3)
    page = [t for t in uat._layout_texts(d.hdc.layout()) if t]
    d.back_to_field()
    check(before[:2] == ["+", "-"], f"数字列开头：{before}")
    check(second == ["front", "edit", "remove"] and removing == "删除「-」", f"第二项的菜单：{second}，{removing}")
    check(moved[:2] == ["-", "+"] and said == "已移到最前", f"移到最前后：{moved}，提示「{said}」")
    check(undid and undid2, f"提示没有撤销：移到最前 {undid}，删除 {undid2}")
    check(undone[:2] == ["+", "-"], f"撤销后：{undone}")
    check(first == ["edit", "remove"], f"第一项的菜单：{first}")
    check("+" not in removed and said2 == "已删除「+」", f"删除后：{removed}，提示「{said2}」")
    check(back[:2] == ["+", "-"], f"删除撤销后：{back}")
    check(any(t.startswith("共 ") and t.endswith(" 项") for t in page), f"编辑这一列打开的页：{page[:12]}")
    return f"移到最前 {moved[:3]}、删除 {removed[:3]}，撤销都回到 {back[:3]}；编辑这一列打开滑动列编辑页"


case("KB-176", platforms="ios", needs="iosunit:BoardsHarnessTests 的 testGrouped14、testZhuyin、testEnglishNine")(lambda d: None)
case("KB-177", platforms="ios", needs="iosunit:BoardsHarnessTests 的 testSwipeCommands")(lambda d: None)
case("KB-340", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testSizes")(lambda d: None)
case("KB-341", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testCandidateLooks")(lambda d: None)
case("KB-342", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testOneHanded")(lambda d: None)
@case("KB-485", mutates="learn", platforms="harmony", needs="harmony:画出来的面板和返回那一行")
def kb485(d):
    d.settings(key_swipes="@1\tfirst-up\nfull/q.up\tpanel")
    d.type("ni")
    d.slide("q", 0, -1.5)
    d._await("more-panel", "⋯ 的面板")
    d.shot("ime", "打着 ni 打开面板")
    check(d._node("title-back"), "栏上没有返回那一行")
    check(not d._node("cand-0"), "面板开着，候选还在栏上")
    cell = lambda: script("05-toolbar")._cell_seen(d, "trad_simp")
    first = cell()
    check(first == "「繁体」不亮", f"面板里简繁那一格：{first}")
    d._tap_node("more-trad_simp")
    time.sleep(0.8)
    flipped = cell()
    d._tap_node("more-trad_simp")
    time.sleep(0.8)
    back = cell()
    check(flipped == "「繁体」亮" and back == "「繁体」不亮", f"点简繁后：{flipped}，再点：{back}")
    d._tap_node("more-habits")
    time.sleep(0.8)
    d._tap_node("more-habits")
    time.sleep(0.8)
    d._tap_node("title-back")
    time.sleep(0.8)
    check(not d._node("more-panel") and d._node("cand-0"), "返回后面板还在，或候选不见了")
    check(d.preedit() == "ni" and d.field_text() == "", f"返回后编码行「{d.preedit()}」，框里「{d.field_text()}」")
    d.type("hao")
    d.space()
    d.expect_field("你好")
    return "你好"


case("KB-343", platforms="ios", needs="manual:iOS 真机看振动长短；读设置见 ios/UnitTests/BuzzLengthTests")(lambda d: None)
case("KB-345", platforms="ios", needs="manual:iOS 的 18 键、双拼九键还没有 XCUITest")(lambda d: None)


@case("KB-344", base="B0-九键", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的九键左边那一列")
def kb344(d):
    side = lambda: d._node("nine-side") is not None
    check(side(), "九键左边没有那一列")
    # ⋯ is on the bar once the toolbar is open, or alone where none of its buttons shows
    if not d._node("bar-more"):
        d._tap_node("bar-menu")
    d._tap_node("bar-more")
    time.sleep(0.8)
    d.shot("kb", "⋯ 的面板")
    under_more = side()
    d._tap_node("bar-more")
    time.sleep(0.8)
    for c in "42":
        d.type(c)
        time.sleep(0.35)
    time.sleep(0.6)
    d._tap_node("expand")
    time.sleep(0.8)
    d.shot("kb", "展开的候选")
    under_grid = side()
    d._tap_node("expand")
    time.sleep(0.8)
    back = side()
    check(not under_more, "⋯ 的面板上还有左边那一列")
    check(not under_grid, "展开的候选上还有左边那一列")
    check(back, "收起候选后左边那一列没回来")
    return "⋯ 的面板和展开的候选上没有左边那一列，收起后回来"
case("KB-347", platforms="ios", needs="manual:iOS Safari 地址栏当网址框；.webSearch 算网址由 FieldTests testAFieldIsAsItSays 断言")(lambda d: None)
case("KB-472", platforms="ios", needs="ios,iosunit:ExtrasHarnessTests 的 testNumbersAndPunctuation；TypingUITests 的 testWebNumberField（网页）")(lambda d: None)
case("KB-481", platforms="ios,harmony", needs="iosunit,harmonyunit,manual:PendingInputHarnessTests；BoardsHarness 的 aDigitOnThePadPicksWithAWordHalfTyped；鸿蒙其余手工")(lambda d: None)
case("KB-488", needs="manual:导入带地球键的数字布局后点、长按地球键；鸿蒙、iPhone 的规则由 harness 断言")(lambda d: None)
case("KB-489", needs="jvm,iosunit,harmonyunit:PressAndRepeatHostTest.aDigitSwipedOrPickedGoesInAfterTheFirstCandidate，iOS harness 的 BoardsUatHarnessTests.testASwipeAsAnothersTapAndOneOfADigit，鸿蒙 harness 的 KeySwipesHarness 的 aSwipeAsAnothersTapAndOneOfADigit；每种输入法由 youmo-typist 的 what_a_swipe_or_a_long_press_picks_is_no_code_of_any_methods 查")(lambda d: None)
case("KB-490", needs="jvm:youmo-typist 的 what_a_swipe_or_a_long_press_picks_is_no_code_of_any_methods")(lambda d: None)
case("KB-491", needs="jvm,iosunit,harmonyunit:PressAndRepeatHostTest.aSwipeAsAnothersTapGoesOnWithWhatIsTyped、aSwipeAsZLooksUpByPinyinInWubi，iOS harness 的 BoardsUatHarnessTests.testASwipeAsAnothersTapAndOneOfADigit，鸿蒙 harness 的 KeySwipesHarness 的 aSwipeAsAnothersTapAndOneOfADigit")(lambda d: None)
case("KB-492", needs="jvm,iosunit,harmonyunit:PressAndRepeatHostTest 的 theLastWordIsTypedAgainAndNothingWhileTyping、whatIsHiddenIsNotRepeatedAndPuttingAwayForgets、aPasteIsRepeatedButNotAClipShownAsDots、aTalkIsRepeatedWhole，iOS harness 的 BoardsUatHarnessTests.testTheLastWordAgain，鸿蒙 harness 的 KeySwipesHarness 的 theLastWordAgain")(lambda d: None)
case("KB-493", needs="jvm,iosunit,harmonyunit:PressAndRepeatHostTest.theCursorMovesOneStepAndTheFirstCandidateGoesInBeforeItUnguarded，iOS harness 的 BoardsUatHarnessTests.testTheCursorAStepASwipe，鸿蒙 harness 的 KeySwipesHarness 的 theCursorAStepASwipe")(lambda d: None)
case("KB-495", needs="jvm:youmo-scene 的 a_letters_board_is_told_which_key_of_which_table_it_lacks；youmo-board 的 a_layout_without_a_letter_of_every_table_lists_the_tables_greyed_with_why")(lambda d: None)
case("KB-496", needs="manual:先后装 0.8.0 和这一版，导出、恢复要手工")(lambda d: None)
case("KB-482", platforms="ios", needs="ios,iosunit:ColumnListsHarnessTests")(lambda d: None)
case("KB-518", platforms="ios,harmony", needs="ios,iosunit,harmonyunit,manual:TypingHarnessTests；KeyboardActs 的 goingAwayPutsTheFirstCandidateIn；字进了别的 App 的框，鸿蒙手工看")(lambda d: None)


def sideways(d, prefs):
    """[prefs] written (the app stopped first), the test page's keyboard up; (the keys, a key's width)"""
    app_prefs(d, prefs)
    d.open_page("text")
    d.clear()
    k = d.keys(refresh=True)
    return k, k["w"][0] - k["q"][0]


def swipe_across(d, xy, width, right=True):
    d.swipe(xy, (xy[0] + round((1.3 if right else -1.3) * width), xy[1]), 200, after=0.8)


RIGHT_TEXT = "@1\tfirst-up\nfull/i.right\ttext:右"


case("KB-371", needs="manual:两下空格要在 0.3 秒内，adb 每次点按起一个进程，不一定赶得上；规则由 DoubleSpaceUatTest、DoubleSpacePinyinUatTest 断言")(lambda d: None)


@case("KB-373", mutates=True, visual=True, platforms="android,ios,harmony")
def kb373(d):
    swipe_settings(d, swipe_right=True, key_swipes=RIGHT_TEXT)
    d.shot("kb", "右滑开着：i 的右边中间画「右」，小字照旧在右上")
    swipe_key(d, "i", 1.3)
    right = d.field_text()
    check(right == "右", f"i 右滑后框里「{right}」")
    d.clear()
    swipe_key(d, "i", -1.3)
    left = d.preedit().replace(" ", "")
    check(left == "i", f"i 左滑（左关着）后拼音行「{left}」")
    d.clear()
    swipe_settings(d, swipe_right=False, key_swipes=RIGHT_TEXT)
    d.shot("kb", "右滑关着：i 上不画「右」")
    swipe_key(d, "i", 1.3)
    off = (d.field_text(), d.preedit())
    check(off == ("", ""), f"右关着时往右滑出 i：框里「{off[0]}」拼音行「{off[1]}」")
    return f"右滑「{right}」，左滑拼音行「{left}」，右关着滑出什么也不打"


@case("KB-374", mutates=True, visual=True)
def kb374(d):
    k, w = sideways(d, {"swipe_right": True, "key_drawing": "Glide", "key_swipes": RIGHT_TEXT})
    d.shot("kb", "滑行输入开着：i 上不画「右」")
    swipe_across(d, k["i"], w)
    typed = (d.field_text(), d.preedit())
    check("右" not in typed[0], f"滑行输入时 i 右滑打出了「{typed[0]}」")
    d.clear()
    d.hide_keyboard()
    d.open_settings()
    home(d, "按键")
    said = d.summary("滑动方向") or ""
    d.shot("app", "按键：滑动方向写上滑、下滑、右滑和不能左右滑")
    check("右滑" in said and "滑行输入时不能左右滑" in said, f"滑动方向的摘要「{said}」")
    d.tap_text("滑动方向", after=1.0)
    d.shot("app", "滑动方向的对话框：左、右灰掉，右勾着")
    s = d.screen()
    boxes = {n.text: n for n in s.app() if n.text in ("上滑", "下滑", "左滑", "右滑")}
    check(set(boxes) == {"上滑", "下滑", "左滑", "右滑"}, f"对话框里的方向 {sorted(boxes)}")
    check(not boxes["右滑"].enabled and not boxes["左滑"].enabled and boxes["右滑"].checked,
          f"右滑 enabled={boxes['右滑'].enabled} checked={boxes['右滑'].checked}，左滑 enabled={boxes['左滑'].enabled}")
    d.back(0.8)
    return f"右滑后「{typed[0]}」「{typed[1]}」；摘要「{said}」"


@case("KB-375", mutates=True, platforms="android,ios,harmony")
def kb375(d):
    swipe_settings(d, swipe_up=False, swipe_down=False, swipe_right=True, key_swipes=RIGHT_TEXT)
    d.type("nihao ")
    d.type("women ")
    was = d.field_text()
    check(was == "你好我们", f"上屏后框里「{was}」")
    # ⌫ first: the space slide leaves the cursor near the start, where ⌫'s swipe has little before it
    swipe_key(d, "backspace", -4, ms=500)
    swept = d.field_text()
    check(len(swept) < len(was), f"⌫ 左滑后「{swept}」（之前「{was}」）")
    d.clear()
    # a character key's right swipe with up and down off: past a key's width it still types its text. Before any pinyin:
    # a text's swipe right after the pinyin is deleted is the typing guard's
    swipe_key(d, "i", 1.6)
    right = d.field_text()
    check(right == "右", f"上下关着时 i 右滑一个半键宽后框里「{right}」")
    d.clear()
    swipe_key(d, "q", 0, -1.3)
    up = d.preedit().replace(" ", "")
    check(up == "q", f"q 上滑（上关着）后拼音行「{up}」")
    d.clear()
    # last: the cursor it leaves mid-text is one a clear by ⌫ cannot empty the field from
    d.type("nihao ")
    d.type("women ")
    # a short slide, as KB-70's 25 dp
    swipe_key(d, "space", -0.65)
    d.bksp()
    moved = d.field_text()
    check(len(moved) == 3 and moved != "你好我", f"空格左滑后点 ⌫：「{moved}」")
    return f"「{was}」⌫ 左滑「{swept}」；i 右滑「{right}」；q 上滑打 q；空格左滑后 ⌫「{moved}」"


@case("KB-376", mutates=True)
def kb376(d):
    k, w = sideways(d, {"swipe_right": True, "key_drawing": "StrokeFilter",
                        "key_swipes": "@1\tfirst-up\nfull/i.right\tstroke_s"})
    d.type("shi")
    was = d.cands()
    swipe_across(d, k["o"], w)
    heng = d.cands()
    p = d.preedit()
    check("十" in heng[:6] and heng != was, f"o 横划前 {was[:5]}，后 {heng[:5]}")
    d.bksp()
    swipe_across(d, k["i"], w)
    shu = d.cands()
    check(shu != heng and "十" not in shu[:6], f"i 右滑（竖）后 {shu[:5]}，横的是 {heng[:5]}")
    check("o" not in p and "i" not in d.preedit().replace("shi", ""), f"拼音行「{p}」「{d.preedit()}」打进了字母")
    return f"{was[:3]} → 横 {heng[:3]}；i 右滑竖 {shu[:3]}"


case("KB-377", platforms="harmony", needs="manual:鸿蒙报多行（MULTILINE）、回车是完成的框，ArkUI 的 TextArea、TextInput 都报 -1，要临时改测试台的自绘框（见用例）；规则由 youmo-engine-ohos newline 的测试断言")(lambda d: None)


@case("KB-378", mutates=True)
def kb378(d):
    # the keyboard made anew; n tapped before typing, i h a o while typing: the guard looks over every key shown
    swipe_settings(d, key_swipes="@1\tfirst-up\nfull/j.down\ttext:好的", swipe_guard_typing=True)
    d.type("nihao ")
    swipe_key(d, "j", 0, 1.5)
    typed = d.field_text()
    check(typed == "你好好的", f"j 下滑后「{typed}」")
    swipe_key(d, "a", 0, 1.5)
    swipe_key(d, "x", 0, 1.5)
    cut = d.field_text()
    swipe_key(d, "v", 0, 1.5)
    check(cut == "" and d.field_text() == typed, f"a、x 下滑后「{cut}」，v 下滑后「{d.field_text()}」")
    return f"「{d.field_text()}」"


@case("KB-379", mutates=True, visual=True)
def kb379(d):
    from uat import pinyin_keyboard
    pinyin_keyboard(d, "九键")
    swipe_settings(d, swipe_left=True, swipe_down_position="Bottom",
                   key_swipes="@1\tfirst-up\nt9/9.down\ttext:10时01分\nt9/9.left\ttext:可以左右滑")
    d.switch_im("拼音")
    d.shot("kb", "9 键：「可…」或「可」在左边中间，不在左上角，不压着 WXYZ、右上的 9 和底部的「10时01分」")
    return "看图"


case("KB-380", needs="manual:新开的键盘打 han 后在没碰过的 v 上下划，录屏逐帧看气泡不闪「粘贴」；规则由 RustKeySwipesTest 的气泡测试断言")(lambda d: None)


case("KB-523", platforms="ios", needs="iosunit:KeysUatHarnessTests 的 testAUsersLayoutsKeys")(lambda d: None)


case("KB-519", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 withNothingSelectedTheWholeFieldIsCopiedOrCut、"
     "whateverComesAfterACopyOrCutTheTextIsInTheFieldOrOnThePasteboard、"
     "aCopyAskedForBeforeTheFieldTellsWhatWasTypedTakesItAll")(lambda d: None)
case("KB-520", platforms="ios",
     needs="iosunit:iOS harness 的 EditingHarnessTests.testTheWholeFieldIsTaken、testNoTextIsLostInAnyOrder，"
     "FieldGesturesTests.testTheWholeFieldIsTakenOnceThePasteboardHasIt、testWhatIsNotKnownWholeIsLeftAlone")(lambda d: None)
case("KB-471", needs="manual:工具栏按钮一个都不勾，横扫看栏变不变；规则由 idle_bar.rs 的测试断言")(lambda d: None)
case("KB-473", needs="manual:设了字母密码的锁屏，重启后第一次解锁前两指上滑")(lambda d: None)
case("KB-381", platforms="harmony", needs="manual:鸿蒙设置页的排版，窄屏和大字体看一眼")(lambda d: None)
case("KB-531", platforms="harmony",
     needs="harmonyunit:KeyboardActs 的 aLongBubbleFitsAndTheMenuIsIcons；iPhone：ThemeBoardsHarnessTests")(lambda d: None)
case("KB-388", platforms="harmony", needs="harmonyunit:FieldHarness 的 addressFieldsTypeChinese")(lambda d: None)
case("KB-386", platforms="harmony", needs="harmonyunit:FieldHarness 的 arkUiEmailStartsInEnglish")(lambda d: None)
case("KB-387", platforms="harmony", needs="harmonyunit:FieldHarness 的 addressFieldsTypeMarksAndDigitsAsTheyAre")(lambda d: None)


# the HarmonyOS testbed's fields (uat/TESTBED-harmony.md): what each input method types there, and the keys that commit
KB382_FIELDS = [("types", "text"), ("types", "url"), ("types", "user_name"), ("limits", "han_only"), ("limits", "max10"),
                ("behavior", "upper"), ("behavior", "address"), ("behavior", "settext_echo"), ("chat", "chat_clear"),
                ("enter", "ime_search")]
KB382_METHODS = [("B0", "nihao", "你好"), ("B0-双拼", "nihc", "你好"), ("B0-五笔", "wqvb", "你好"), ("B0-笔画", "pspzspn", "你")]


@case("KB-382", mutates=True, platforms="harmony")
def kb382(d):
    wrong = []
    for base, keys, want in KB382_METHODS:
        d.reach(base, None)
        for page, field in KB382_FIELDS:
            d.testbed(page, field)
            d.type(keys)
            in_field = d.field_text()
            d.type(" ")
            time.sleep(0.6)
            got = d.field_text()
            if in_field != "" or got != want:
                wrong.append(f"{base} {field}: 码行时框里「{in_field}」，空格后「{got}」")
    check(not wrong, "；".join(wrong))


@case("KB-383", base="B0-英文", platforms="harmony")
def kb383(d):
    d.testbed("behavior", "address")
    seen = []
    for k in "www.b":
        d.type(k)
        time.sleep(1)
        sel = [e for e in d.testbed_log("address") if e.get("event") == "selection"]
        seen.append((d.field_text(), (sel[-1]["selStart"], sel[-1]["selEnd"]) if sel else None))
    check(all(t == "www.baidu.com" and s == (i + 1, 13) for i, (t, s) in enumerate(seen)),
          f"每个字后的框和选区：{seen}")
    d.type("i")
    d.expect_field("www.bilibili.com", timeout=2)
    d.press("backspace")
    d.expect_field("www.bi", timeout=2)


@case("KB-384", platforms="harmony")
def kb384(d):
    for f in ("w_text", "w_url", "w_email", "w_search", "w_textarea", "w_editable", "w_rewrite"):
        d.testbed("web", f)
        d.type("nihao ")
        d.expect_field("你好", msg=f"{f} 里是「{{got}}」，不是「你好」")
    d.press("lang")
    d.type("abc")
    d.expect_field("你好ABC")
    d.press("lang")
    d.testbed("web", "w_form_input")
    d.type("nihao ")
    d.press("enter")
    d.type("women")
    d.press("enter")
    d.expect_field("women")
    d.press("enter")
    sent = [e.get("value") for e in d.testbed_log("w_form_input") if e.get("event") == "web_submit"]
    check(sent == ["你好", "women"], f"表单提交的是 {sent}")
    d.testbed("web", "w_search")
    d.type("nihao ")
    d.press("enter")
    time.sleep(1)
    check(any(e.get("key") == "Enter" for e in d.testbed_log("w_search") if e.get("event") == "web_key"), "搜索框回车网页没收到 Enter")
    d.testbed("web", "w_number")
    check("1" in d._key_places() and "q" not in d._key_places(), "w_number 没出数字键盘")


@case("KB-385", platforms="harmony")
def kb385(d):
    d.testbed("custom", "terminal")
    attached = [e.get("text") for e in d.testbed_log("terminal") if e.get("event") == "app"]
    check(attached == ["attach"], f"自绘框 attach：{attached}")
    d.type("nihao ")
    d.expect_field("你好")
    d.press("backspace")
    d.expect_field("你")
    d.press("enter")
    time.sleep(0.8)
    check(any(e.get("event") == "action" for e in d.testbed_log("terminal")), "回车没到 sendFunctionKey")


@case("KB-530", base="B0", mutates=True, platforms="harmony")
def kb530(d):
    seen = {}
    for ms in (200, 450):
        d.settings(keyboard_long_press_delay=ms)
        d.type("ni")
        node = d._node("cand-0")
        x, y = uat._middle(node["bounds"])
        d.hdc.sh(f"uinput -T -d {x} {y} -i 350 -u {x} {y}")
        time.sleep(0.8)
        seen[ms] = bool(d.menu_lines()), d.field_text()
        d.clear()
    check(seen[200] == (True, "") and not seen[450][0] and seen[450][1], f"按住 0.35 秒（有没有菜单，框里）：{seen}")
    return f"{seen}"


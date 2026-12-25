"""uat/18-lifecycle.md. The .md is the source of truth; each function follows its case's
前提/操作/预期. A turn of the device is the display resized to landscape (Device.rotate)."""
import re
import time

import uat
from uat import BROWSER, IME, PKG, TESTBED, Blocked, add_im, case, check, choose, home, open_url, script


def fields(d, s=None):
    s = s or d.screen()
    return [n for n in s.app() if n.cls == "EditText" and n.pkg == "org.chromium.webview_shell"
            and n.rid != "url_field"]


def tap_field(d, i=0, after=1.2):
    f = fields(d)
    if len(f) <= i:
        raise Blocked(f"页面上没有第 {i + 1} 个框")
    d.tap(f[i].c, after)
    d._keys = None


def keyboard_up(d):
    return bool(d.screen().find(rid="keyboard_view", where="ime"))


@case("LC-01", mutates=True)
def lc01(d):
    d.type("nihao")
    d.cands()
    t0 = d.field_text()
    d.rotate(1)
    s = d.screen()
    t1 = d.field_text(s) if d.field(s) else (fields(d, s)[0].text if fields(d, s) else None)
    if not keyboard_up(d):
        tap_field(d)
    d.shot("full", "转成横屏后")
    d.space()
    t = d.field_text()
    d.rotate(0)
    check(not t0, f"转屏前框里「{t0}」")
    check(not t1, f"转屏后框里「{t1}」")
    check(t == "你好", f"最后框里「{t}」")
    return f"转屏前后框里都空；最后「{t}」"


@case("LC-01b", mutates=True)
def lc01b(d):
    nav = "cmd overlay enable-exclusive --category com.android.internal.systemui.navbar."
    d.sh(nav + "gestural")
    time.sleep(3)
    try:
        d.open_page("text")
        d.type("nihao")
        d.cands()
        d.rotate(1)
        s = d.screen()
        t1 = d.field_text(s) if d.field(s) else (fields(d, s)[0].text if fields(d, s) else None)
        up = keyboard_up(d)
        d.shot("full", "手势导航，打 nihao 时转成横屏")
        check(not t1, f"转屏后框里「{t1}」")
        check(up, "手势导航下转屏后键盘收起了")
        d.space()
        t = d.field_text()
        check(t == "你好", f"最后框里「{t}」")
        return f"转屏后框里空、键盘还在；最后「{t}」"
    finally:
        d.rotate(0)
        d.sh(nav + "threebutton")
        time.sleep(3)


@case("LC-02", page="long", mutates=True)
def lc02(d):
    f = d.field()
    d.tap((f.b[0] + 18, f.b[1] + 55), 0.6)   # the very start of the text
    d.expand_toolbar()
    d.tap_text("文本编辑", where="ime", scroll=False, after=0.8)
    s = d.screen()
    sel = s.find(desc="选择", where="ime") or s.find(text="选择", where="ime")
    right = s.find(desc="向右移动光标", where="ime") or s.find(text="向右移动光标", where="ime")
    d.tap(sel.c, 0.3)
    d.taps([right.c] * 4, gap=0.1, after=0.4)
    d.rotate(1)
    s = d.screen()
    if not keyboard_up(d):
        raise Blocked("横屏后键盘收起了")
    # rebuilt for landscape on the letters; the selection is the field's, so the edit panel's 复制 copies it
    cp = s.find(desc="复制", where="ime") or s.find(text="复制", where="ime")
    if not cp and keyboard_up(d):
        d.expand_toolbar()
        d.tap_text("文本编辑", where="ime", scroll=False, after=0.8)
        s = d.screen()
        cp = s.find(desc="复制", where="ime") or s.find(text="复制", where="ime")
    if not cp:
        raise Blocked(f"横屏后没有文本编辑面板：{[n.desc or n.text for n in s.ime() if n.desc or n.text][:10]}")
    d.tap(cp.c, 0.6)
    d.rotate(0)
    open_url(d, "text")
    d.expand_toolbar()
    d.tap_text("文本编辑", where="ime", scroll=False, after=0.8)
    s = d.screen()
    ps = s.find(desc="粘贴", where="ime") or s.find(text="粘贴", where="ime")
    d.tap(ps.c, 0.8)
    t = d.field_text()
    check(t == "今天天气", f"粘贴出「{t}」")
    return f"粘贴出「{t}」"


@case("LC-03", mutates="learn")
def lc03(d):
    d.type("ni")
    d.cands()
    d.sh("input keyevent KEYCODE_APP_SWITCH")
    time.sleep(1.2)
    d.sh("am start -n com.android.settings/.Settings")
    time.sleep(1.5)
    d.sh(f"am start -n {BROWSER} -f 0x20000")   # REORDER_TO_FRONT: the page as it was, like 最近任务
    time.sleep(1.5)
    s = d.screen()
    t0 = fields(d, s)[0].text if fields(d, s) else None
    tap_field(d)
    s = d.screen()
    p, c = d.preedit(s), d.candidates(s)
    d.type("hao")
    d.cands()
    d.space()
    t = d.field_text()
    check(not t0 or t0 == "", f"回来后框里「{t0}」")
    check(not p and not c, f"键盘上残留 `{p}` {c[:3]}")
    check(t == "好", f"最后「{t}」")
    return f"没有残留；「{t}」"


@case("LC-08", mutates="learn")
def lc08(d):
    d.type("ni")
    d.cands()
    d.sh("input keyevent KEYCODE_SLEEP")
    time.sleep(1.5)
    d.sh("input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard")
    time.sleep(1.5)
    tap_field(d)
    up = keyboard_up(d)
    d.clear()
    d.type("nihao")
    c = d.cands()
    d.space()
    t = d.field_text()
    check(up, "解锁点框后键盘没出来")
    check(t == "你好", f"接着打出「{t}」（候选 {c[:2]}）")
    return f"键盘正常；「{t}」"


@case("LC-10", base="B0-设置", mutates=True)
def lc10(d):
    home(d, "更多选项")
    d.goto("开发者", "重启 Fcitx 实例")
    confirm_restart(d)
    d.reload_n += 1
    d.sh(f"am start -a android.intent.action.VIEW -d 'http://127.0.0.1:8000/fields.html?r={d.reload_n}#text' -n {BROWSER}")
    time.sleep(1.0)
    tap_field(d, 0, after=0.3)
    if keyboard_up(d):
        d.type("nihao", after=0.2)
    for _ in range(30):
        if keyboard_up(d) and "不可用" not in d.im_label():
            break
        time.sleep(1.0)
    d.clear()
    d.type("nihao")
    c = d.cands(timeout=20, want="你好")
    d.space()
    t = d.field_text()
    alive = d.sh(f"pidof {PKG}").strip()
    check(alive, "应用崩了")
    check(t == "你好", f"打出「{t}」（候选 {c[:2]}）")
    return f"「{t}」"


@case("LC-11", mutates="learn")
def lc11(d):
    pid = d.sh(f"pidof {PKG}").strip()
    if not pid:
        raise Blocked("输入法进程没在跑")
    d.root(f"kill -9 {pid}")
    time.sleep(1.0)
    open_url(d, "text")
    for _ in range(30):
        if keyboard_up(d) and "不可用" not in d.im_label():
            break
        time.sleep(1.0)
    d.type("nihao")
    c = d.cands(timeout=30, want="你好")
    d.space()
    t = d.field_text()
    check(t == "你好", f"打出「{t}」（候选 {c[:2]}）")
    return f"「{t}」"


@case("LC-13", mutates=True)
def lc13(d):
    tb = script("05-toolbar")
    trad = tb.status_toggle(d, "简体")
    punc = tb.status_toggle(d, "中文标点")
    # killed at once: the settings must already be on disk, not waiting for a later save
    pid = d.sh(f"pidof {PKG}").strip()
    if not pid:
        raise Blocked("输入法进程没在跑")
    d.root(f"kill -9 {pid}")
    time.sleep(1.0)
    open_url(d, "text")
    for _ in range(30):
        if keyboard_up(d) and "不可用" not in d.im_label():
            break
        time.sleep(1.0)
    d.type("guojia")
    d.cands(timeout=30, want="國家")
    d.space()
    d.type(",")
    t = d.field_text()
    check(t == "國家,", f"切到「{trad}」「{punc}」后杀掉，打出「{t}」")
    tb.status_panel(d)
    check(tb.status_find(d, "繁體", "繁体"), "⋯ 里不是繁體")
    check(tb.status_find(d, "英文标点"), "⋯ 里不是英文标点")
    tb.back_to_keys(d)
    return f"「{t}」"




def in_field(d, page="text"):
    """B-IF: 编码行 set to 输入框里 (its note agreed to), then the test page's field tapped"""
    home(d, "外观")
    d.tap_text("大小与样式", scroll=False, after=1.0)
    choose(d, "编码行", "输入框里")

    # the note's 确定 shows a moment after the option is tapped: waited for, as one look missed it on a loaded machine
    def chosen(s):
        ok = s.find(text="确定")
        if ok:
            d.tap(ok.c, 0.3)
            return None
        return next((n for n in s.app() if n.rid == "summary" and n.text.startswith("输入框里")), None)
    d.wait(chosen, 10, step=0.3, what="编码行 是 输入框里")
    if page is not None:   # "": the page of every field
        d.open_page(page)


def testbed_in_field(d, page, rid):
    """B-IF on the testbed's [page], its field [rid] tapped: the keyboard up on it"""
    in_field(d, page=None)
    d.sh(f"am force-stop {TESTBED}")
    d.testbed(page)
    def there(s):
        # a field with no id (no_id_a) by its contentDescription, "<name>：…"
        n = next((x for x in s.app() if x.pkg == TESTBED and (x.rid == rid or x.desc.startswith(rid + "："))), None)
        # a field further down the page is listed behind the button 事件记录 or below it, where a tap misses it
        log = next((x for x in s.app() if x.pkg == TESTBED and x.text.startswith("事件记录")), None)
        return n if n and not (log and n.c[1] >= log.b[1]) else None
    d.wait(lambda s: any(x.pkg == TESTBED for x in s.app()), 15, what="the testbed")
    # the page is still laid out as the last keyboard goes, and a tap can miss the field: only one that has not taken
    # the focus is looked for again, never a keyboard that did not come
    for _ in range(3):
        for _ in range(12):   # further down the page: scrolled to
            s = d.screen()
            n = there(s)
            if n or not d.scroll(s):
                break
        if not n:
            raise Blocked(f"测试台 {page} 页上找不到 {rid} 框")
        d.tap(n.c, 1.5)
        # a field with no state of its own (the web page's) is taken as tapped
        if tb(d, rid).get("focused", True):
            break
    d.page = None
    d.host = None
    d._keys = None


def tb(d, rid):
    return d.testbed_state().get(rid) or {}


@case("LC-21", mutates=True)
def lc21(d):
    in_field(d)
    d.type("nihao")
    d.cands()
    s = d.screen()
    t0, row = d.field_text(s), d.preedit(s)
    d.shot("full", "输入框里打 nihao")
    d.space()
    time.sleep(0.6)
    t1 = d.field_text()
    d.type("ni")
    d.cands()
    # the system's back (the toolbar's 收起键盘 is under the candidates while a code is typed)
    d.back(1.0)
    up = keyboard_up(d)
    t2 = fields(d)[0].text if fields(d) else None
    check(t0 == "ni hao", f"打字时框里「{t0}」")
    check(not row, f"键盘上方还有拼音 `{row}`")
    check(t1 == "你好", f"空格后框里「{t1}」")
    check(not up, "按返回后键盘还在")
    check(t2 == "你好", f"收起键盘后框里「{t2}」")
    return f"「{t0}」→「{t1}」，收起后「{t2}」"


@case("LC-22", mutates=True)
def lc22(d):
    testbed_in_field(d, "ime", "preselected")
    # `input keycombination` is API 31's, so on youmo29 a long press selects a word instead
    sdk = int(d.sh("getprop ro.build.version.sdk").strip() or 0)
    if sdk >= 31:
        for _ in range(2):
            d.sh("input keycombination KEYCODE_SHIFT_LEFT KEYCODE_DPAD_LEFT")
            time.sleep(0.4)
    else:
        n = next((x for x in d.screen().app() if x.rid == "preselected" and x.pkg == TESTBED), None)
        if n:
            d.sh("input swipe %d %d %d %d 900" % (*n.c, *n.c))
            time.sleep(0.8)
    st = tb(d, "preselected")
    if st.get("selStart") == st.get("selEnd"):
        how = "Shift+←" if sdk >= 31 else "长按"
        raise Blocked(f"框里选不出一段（API {sdk}，用{how}选；选区 {st.get('selStart')}–{st.get('selEnd')}）")
    text0, sel0 = st.get("text"), (st.get("selStart"), st.get("selEnd"))
    d.type("ni")
    d.cands()
    s = d.screen()
    row = d.preedit(s)
    st1 = tb(d, "preselected")
    # backspace swiped up: the code cleared
    bk = d.keys(refresh=True)["bksp"]
    d.swipe(bk, (bk[0], bk[1] - 150), ms=250, after=0.8)
    st_clear = tb(d, "preselected")
    d.type("ni")
    d.cands()
    # a tap elsewhere in the field: its left end
    n = next((x for x in d.screen().app() if x.rid == "preselected" and x.pkg == TESTBED), None)
    if n:
        d.tap((n.b[0] + 8, n.c[1]), 1.0)
    st_tap = tb(d, "preselected")
    d.back(1.0)
    time.sleep(1.0)
    st2 = tb(d, "preselected")
    check(st1.get("text") == text0 and (st1.get("selStart"), st1.get("selEnd")) == sel0, f"打字时框「{st1.get('text')}」选区 {st1.get('selStart')}–{st1.get('selEnd')}")
    check(row == "ni", f"小条上「{row}」")
    check(st_clear.get("text") == text0 and (st_clear.get("selStart"), st_clear.get("selEnd")) == sel0,
          f"清除后框「{st_clear.get('text')}」选区 {st_clear.get('selStart')}–{st_clear.get('selEnd')}")
    check(st_tap.get("text") == text0, f"点别处后框「{st_tap.get('text')}」")
    check(st2.get("text") == text0, f"收起后框「{st2.get('text')}」")
    return f"选区 {sel0} 不动，拼音在小条「{row}」"


@case("LC-23", page="", mutates=True)
def lc23(d):
    in_field(d, page="")
    d.type("ni")
    d.cands()
    tap_field(d, 1)
    d.type("hao")
    d.cands()
    d.space()
    time.sleep(0.6)
    f = fields(d)
    t0, t1 = (f[0].text if f else None), (f[1].text if len(f) > 1 else None)
    check(t1 == "好", f"「句子」框「{t1}」")
    check(t0 in ("", "ni", None), f"「普通文本」框「{t0}」")
    return f"「普通文本」「{t0}」（留下与否按设计都可以），「句子」「{t1}」"


@case("LC-24", mutates=True)
def lc24(d):
    in_field(d)
    d.type("nihao")
    d.cands()
    d.rotate(1)
    # the keyboard laid out anew after the turn: looked for a few seconds, not once
    try:
        d.wait(lambda s: s.find(rid="keyboard_view", where="ime"), 12, step=0.3, what="the keyboard back")
    except Blocked:
        tap_field(d)
    d.type("hao")
    d.cands()
    d.space()
    # a commit is judged 800 ms after it; turning back sooner restarts input and ends the wait unjudged
    try:
        d.wait(lambda s: s.find(contains="没写进去", where="ime"), 1.5, step=0.3, what="没写进去")
    except Blocked:
        pass
    # read back in portrait: in landscape the field is often under the keyboard and so not in the dump
    d.rotate(0)
    # the web view may lose focus as the screen turns and drop the writes; the keyboard then says so, and a tap on that line writes the text
    kept = None
    try:
        kept = d.wait(lambda s: s.find(contains="没写进去", where="ime"), 2.5, step=0.3, what="没写进去")
    except Blocked:
        pass
    if kept:
        check("好" in kept.text, f"键盘上留着的是「{kept.text}」")
        tap_field(d)
        time.sleep(1.0)
        line = d.wait(lambda s: s.find(contains="没写进去", where="ime"), 5, step=0.3, what="点了框以后那一行还在")
        d.tap(line.c, 1.0)
    want = ("好", "ni hao好")
    end = time.time() + 5
    while True:
        s = d.screen()
        f = fields(d, s)
        f0 = f[0].text if f else None
        t = d.field_text(s) if d.field(s) else f0
        if t in want or time.time() > end:
            break
        time.sleep(0.3)
    check(t in want, f"最后框里「{t}」，页上第一个框「{f0}」")
    gone = not d.screen().find(contains="没写进去", where="ime")
    check(gone, "写进去以后那一行还在")
    return f"最后「{t}」" + ("（框丢了焦点，留在键盘上，点那一行写进去的）" if kept else "")


case("LC-36", needs="jvm:CommitKeptUatTest.withTheCodeOnTheStripOrInTheBarWhatADeafFieldDroppedIsKeptTheSame、"
                     "CommitKeptUatTest.aFieldThatTakesTheTextIsNeverSaidToHaveDroppedItHoweverLateItReports、"
                     "CommitKeptUatTest.whatIsKeptGoesWithTheKeyboardAnotherFieldOrSomethingElseTypedAndStaysThroughATurnAndARestart、"
                     "CommitKeptUatTest.aCommitMadeJustBeforeTheWaitForAnEarlierOneIsUpWaitsItsOwnTime、"
                     "CommitKeptUatTest.aCommitFollowedByADeletionASendOrInputStartedAnewIsNotSaidToBeLostInAFieldThatReportsLate、"
                     "CommitKeptUatTest.theKeptLineTappedWhileAnotherCommitWaitsWritesBothInTheOrderTyped、"
                     "CommitKeptUatTest.theKeptLineTappedWhileACommitWaitsThatThenReportsIsStillWritten、"
                     "CommitKeptUatTest.theKeptLineAskedForIsWrittenWhenTheWaitEndsHoweverItEnds、"
                     "CommitKeptUatTest.theKeptLineGoesBeforeAuxBelowWhichKeepsItsFormatting")(lambda d: None)


@case("LC-37", mutates=True)
def lc37(d):
    in_field(d)
    # the floating window's button, anywhere on the screen (it came up at the top left, over the app)
    button = lambda: d.screen().find(desc="显示屏幕键盘", where="all")
    seen = {}
    seen["空框"] = button()
    d.type("nihao")
    d.cands()
    seen["打字时"] = button()
    d.space()
    time.sleep(1.0)   # past the commit's check (CommitCheck.WAIT_MS)
    seen["上屏后"] = button()
    d.shot("full", "上屏后整屏")
    d.rotate(1)
    time.sleep(1.5)
    seen["横屏"] = button()
    # back in portrait to tap the field if the keyboard went: in landscape it may be under the keyboard, not in the dump
    d.rotate(0)
    try:
        d.wait(lambda s: s.find(rid="keyboard_view", where="ime"), 8, step=0.3, what="the keyboard back")
    except Blocked:
        tap_field(d)
    seen["转回竖屏"] = button()
    # to the settings and back with recents pressed twice (the last app; an `am start` of the browser opens a blank one)
    d.sh(f"am start -W -n {PKG}/org.fcitx.fcitx5.android.ui.main.MainActivity")
    time.sleep(1.5)
    d.sh("input keyevent KEYCODE_APP_SWITCH")
    time.sleep(0.4)
    d.sh("input keyevent KEYCODE_APP_SWITCH")
    time.sleep(2.0)
    if not keyboard_up(d):
        tap_field(d)
    d.type("ni")
    d.cands()
    d.space()
    time.sleep(1.0)
    seen["切走再回来"] = button()
    shown = [k for k, n in seen.items() if n]
    check(not shown, f"屏幕上出现了「显示屏幕键盘」按钮：{'、'.join(shown)}（{[seen[k].b for k in shown]}）")
    return "空框、打字、上屏、转屏、切走再回来都没有那个按钮"


case("LC-25", needs="manual:切到别的应用再回来、用输入法选择器换输入法：留下与否随系统，设备上手工看（设计页 M3、M6）")(lambda d: None)


@case("LC-26", mutates=True)
def lc26(d):
    testbed_in_field(d, "behavior", "settext_echo")
    d.type("n")
    time.sleep(0.8)
    t0, row0 = tb(d, "settext_echo"), d.preedit()
    d.type("nihao")
    d.cands()
    row = d.preedit()
    t1 = tb(d, "settext_echo").get("text")
    d.space()
    time.sleep(0.8)
    t = tb(d, "settext_echo").get("text")
    check(t0.get("text") == "n" and t0.get("compStart") == -1, f"第一个字母后框里「{t0.get('text')}」composing {t0.get('compStart')}")
    check(not row0, f"重启后键盘上还有「{row0}」")
    check(row == "ni hao" and t1 == "n", f"再打时小条「{row}」框「{t1}」")
    check(t == "n你好", f"最后框里「{t}」")
    return f"小条「{row}」，框「{t}」"


@case("LC-27", mutates=True)
def lc27(d):
    testbed_in_field(d, "behavior", "upper")
    d.type("n")
    time.sleep(0.8)
    t0 = tb(d, "upper").get("text")
    d.type("ihao")
    d.cands()
    row = d.preedit()
    d.space()
    time.sleep(0.8)
    t = tb(d, "upper").get("text")
    check(t0 == "N", f"第一个字母后框里「{t0}」")
    check(row == "ni hao", f"小条上「{row}」")
    check(t == "N你好", f"最后框里「{t}」")
    return f"「{t0}」→ 小条「{row}」→「{t}」"


@case("LC-28", mutates=True)
def lc28(d):
    testbed_in_field(d, "behavior", "null_before")
    d.type("nihao")
    d.cands()
    t0, row = tb(d, "null_before").get("text"), d.preedit()
    d.space()
    time.sleep(0.8)
    t = tb(d, "null_before").get("text")
    check(not t0, f"打字时框里「{t0}」")
    check(row == "ni hao", f"小条上「{row}」")
    check(t == "你好", f"最后框里「{t}」")
    return f"框里一直没有拼音；「{t}」"


@case("LC-29", mutates=True)
def lc29(d):
    testbed_in_field(d, "ime", "max10")
    d.type("nihaozhongguo")
    d.cands()
    t, row = tb(d, "max10"), d.preedit()
    # the code as shown, syllables apart: its first ten characters what the field took
    check(t.get("text") == "ni hao zho" and t.get("compStart") == -1, f"框里「{t.get('text')}」composing {t.get('compStart')}")
    check(row == "ni hao zhong guo", f"小条上「{row}」")
    return f"框「{t.get('text')}」，小条「{row}」"


def clears_composing(d, rid):
    testbed_in_field(d, "behavior", rid)
    d.type("nihao")
    d.cands()
    time.sleep(0.8)
    t, row = tb(d, rid).get("text"), d.preedit()
    d.space()
    time.sleep(0.8)
    return t, row, tb(d, rid).get("text")


@case("LC-30", mutates=True)
def lc30(d):
    out = []
    for rid in ("finish_composing", "finish_composing_async"):
        t, row, end = clears_composing(d, rid)
        # the app's posted clear is not reported: the next letter goes in beside it, one letter left at most
        left = ("", "nni") if rid.endswith("async") else ("",)
        check((t or "") in left, f"{rid}：打字时框里「{t}」")
        check(row == "ni hao", f"{rid}：小条上「{row}」")
        check(end in tuple(x + "你好" for x in left), f"{rid}：最后框里「{end}」")
        out.append(f"{rid}「{end}」")
    return "，".join(out)


@case("LC-31", mutates=True)
def lc31(d):
    testbed_in_field(d, "behavior", "terminal")
    d.type("nihao")
    d.cands()
    t0, row = tb(d, "terminal").get("text"), d.preedit()
    d.space()
    time.sleep(0.8)
    t = tb(d, "terminal").get("text")
    check(not t0, f"打字时框里「{t0}」")
    check(row == "ni hao", f"小条上「{row}」")
    check(t == "你好", f"最后框里「{t}」")
    return f"框里一直没有拼音；「{t}」"


@case("LC-32", mutates=True)
def lc32(d):
    testbed_in_field(d, "behavior", "no_id_a")
    d.type("ni")
    d.cands()
    n = next((x for x in d.screen().app() if x.desc.startswith("no_id_b") and x.pkg == TESTBED), None)
    if not n:
        raise Blocked("找不到 no_id_b 框")
    d.tap(n.c, 1.5)
    d._keys = None
    d.type("hao")
    d.cands()
    d.space()
    time.sleep(0.8)
    a, b = tb(d, "no_id_a").get("text"), tb(d, "no_id_b").get("text")
    check(b == "好", f"no_id_b「{b}」")
    check(a in ("", "ni"), f"no_id_a「{a}」")
    return f"no_id_a「{a}」（留下与否按设计都可以），no_id_b「{b}」"


case("LC-33", needs="manual:测试台 webview 页的 w_rewrite 在网页下方，脚本的滚动找不到它（网页里的框不随列表滚动报告）；同 LC-27，在模拟器上手工跑")(lambda d: None)


@case("LC-34", mutates=True)
def lc34(d):
    testbed_in_field(d, "behavior", "chat_settext")
    d.type("nihao")
    d.cands()
    d.space()
    time.sleep(0.6)
    before = tb(d, "chat_settext").get("text")
    d.enter()
    # the framework's own restart after setText: deferred from API 30
    time.sleep(1.2)
    sent = tb(d, "chat_settext").get("text")
    d.type("ni")
    d.cands()
    time.sleep(0.6)
    t, row = tb(d, "chat_settext"), d.preedit()
    d.space()
    time.sleep(0.8)
    end = tb(d, "chat_settext").get("text")
    check(before == "你好", f"发送前框里「{before}」")
    check(not sent, f"发送后框里「{sent}」")
    check(t.get("text") == "ni" and t.get("compStart") == 0, f"再打时框里「{t.get('text')}」composing {t.get('compStart')}")
    check(not row, f"键盘上方还有「{row}」")
    check(end == "你", f"最后框里「{end}」")
    return f"「{before}」发出，再打「{t.get('text')}」→「{end}」"


def confirm_restart(d):
    """the row asks first: unconfirmed, leaving the page dismisses it and no host restarts"""
    d.tap_text("确定", where="all", scroll=False, after=1.0)


def restart_host(d):
    """⋮ → 开发者 → 重启 Fcitx 实例, then its first key once READY taken whole (LC-38)"""
    home(d, "更多选项")
    d.goto("开发者", "重启 Fcitx 实例")
    confirm_restart(d)
    d.open_page("text")
    for _ in range(30):
        if keyboard_up(d) and "不可用" not in d.im_label():
            break
        time.sleep(1.0)
    d.type("ni")
    c, row = d.cands(), d.preedit()
    d.clear()
    check(c and row.replace(" ", "") == "ni", f"重启好后的第一个 n i：编码行「{row}」候选 {c[:3]}")


def queue_backup(d):
    """a write queued just before a restart: this install's automatic backup deleted (学习备份 → 删除), then a commit
    makes it again, in the background and slowed by `slow` (LC-38)"""
    backup = script("15-privacy-backup")
    rows = backup.backups(d)
    check(any("这次安装存的" in r for r in rows), f"学习备份里没有这次安装的自动备份：{rows}")
    d.tap_text("这次安装存的", contains=True, after=0.8)
    d.tap_text("删除", where="all", scroll=False, after=0.8)
    d.tap_text("确定", where="all", scroll=False, after=1.0)
    rows = backup.backups(d)
    check(not any("这次安装存的" in r for r in rows), f"删除后还在：{rows}")
    d.open_page("text")
    d.type("ni")
    d.cands()
    d.space()


def learned_probe(d):
    """what LC-38 looks at after a restart: each code's first candidates"""
    out = {}
    for code in ("wangxiaoming", "lanjinghuayuan", "shi", "ta", "nihao"):
        d.type(code)
        out[code] = d.cands()
        d.clear()
    return out


@case("LC-38", mutates=True)
def lc38(d):
    import uat
    if uat.BUILD != "debug":
        raise Blocked("要 debug 包：拖慢写入的开关在 RustEngineProbe 里")
    # writes queued at a restart are waited for, not lost: the edits' writes slowed past the way to the developer
    # page, and one queued at the restart (G8, 200 restarts under load, is pending: not written yet)
    uat.engine_probe(d, "slow", "8000")
    try:
        return lc38_steps(d)
    finally:
        uat.engine_probe(d, "slow", "0")


def lc38_steps(d):
    import uat
    script("06-pinyin").learn_sentence(d)
    script("13-words").add_word(d, "澜境花园", "lan jing hua yuan")
    d.open_page("text")
    d.type("shi")
    pinned = d.cands()[2]
    d.long_pick(3)
    d.tap_text("固定首位", where="all", scroll=False, after=0.8)
    d.clear()
    d.type("ta")
    demoted = d.cands()[0]
    d.long_pick(1)
    d.tap_text("往后排", where="all", scroll=False, after=0.8)
    d.clear()
    d.type("nihao")
    blocked = d.cands()[1]
    uat.block_candidate(d, 2, "屏蔽")
    d.clear()
    # one write surely still to do at the first restart: the backup made again, held 8 s
    queue_backup(d)
    # the check below proves a wait only if the write is still pending as the restart begins
    out = d.sh(f"content query --uri content://{PKG}.uat.idle")
    m = re.search(r"background=(\d+)", out)
    check(m and int(m.group(1)) > 0, f"重启前自动备份已经写完（{out.strip()[:120]}），这次没测到等待")
    seen = []
    for n in (1, 2):
        restart_host(d)
        if n == 1:
            rows = script("15-privacy-backup").backups(d)
            check(any("这次安装存的" in r for r in rows), f"重启时排着的自动备份没有写成：{rows}")
            d.open_page("text")
        p = learned_probe(d)
        seen.append(f"第 {n} 次重启后：{ {k: v[:2] for k, v in p.items()} }")
        check(uat.first(p["wangxiaoming"]) == "汪小明", f"{seen[-1]}：汪小明不在第一")
        check(uat.first(p["lanjinghuayuan"]) == "澜境花园", f"{seen[-1]}：澜境花园不在第一")
        check(uat.first(p["shi"]) == pinned, f"{seen[-1]}：固定的「{pinned}」不在第一")
        check(uat.first(p["ta"]) != demoted, f"{seen[-1]}：往后排的「{demoted}」还在第一")
        check(blocked not in p["nihao"], f"{seen[-1]}：屏蔽的「{blocked}」还在")
        got = uat.engine_probe(d)
        check(got.get("failed") == "none", f"{seen[-1]}：引擎没能加载 {got.get('failed')}")
    return "；".join(seen)


case("LC-39", needs="release:0.7.1 的「备份全部」恢复到这一版；发版时手动跑")(lambda d: None)
case("LC-40", needs="manual:要去掉 libyoumo_engine_ffi.so 后用 debug 密钥重签的 APK（check<Variant>EngineLibs 不让 Gradle 打出），手工装上照 .md 跑")(lambda d: None)
case("LC-42", platforms="ios", needs="manual:iOS 拉下控制中心再回来，打括号、看网址框的后缀")(lambda d: None)
case("LC-68", platforms="ios,harmony", needs="iosunit,harmonyunit,manual:TypingHarnessTests；KeyboardActs 的 anotherKeyboardPickedLeavesNothingBehind；从 ⋯ 里点，鸿蒙手工看")(lambda d: None)


@case("LC-43", base="B0", mutates=True, platforms="harmony", needs="harmony:数据组包；hdc 停 App、读 faultlog")
def lc43(d):
    import uat
    b = uat.HARMONY_BUNDLE
    logs = f"ls /data/log/faultlog/faultlogger/ | grep jscrash-{b} || true"
    before = set(d.hdc.sh(logs).split())
    seen, suffixed = [], 0
    for i in range(5):
        d.hdc.sh(f"aa force-stop {b}; ime -s {b}; aa start -a EntryAbility -b {b}")
        # the earlier the taps, the likelier the keyboard is told of a field before its data directory is found
        time.sleep(1 + 0.4 * i)
        try:
            d.open_field("email")
            # the new process's first field gets the suffixes once the data directory is found: drawn on the bar as
            # address-<i>, not as candidates (TB-314)
            end = time.time() + 3
            while time.time() < end:
                if (d._node("address-0") or {}).get("text", "").startswith("@"):
                    suffixed += 1
                    break
                time.sleep(0.3)
            for name in ("url", "text"):
                time.sleep(0.2)
                d.open_field(name)
        except Blocked as e:
            # the page not drawn yet: one more try, not the end of the case
            seen.append(f"第 {i + 1} 次：{e}")
        time.sleep(2)
    # before the keyboard is asked to come up: one that keeps crashing would end the case as Blocked
    new = sorted(set(d.hdc.sh(logs).split()) - before)
    check(not new, f"键盘闪退了：{' '.join(new)}")
    if len(seen) == 5:
        raise Blocked("5 次都没点到框：" + "；".join(seen))
    check(suffixed > 0, f"5 次里首先点的邮箱框栏上一次也没有 @qq.com 这些后缀；{'；'.join(seen)}")
    d._come_up()
    d.type("nihao")
    d.space()
    d.shot("ime", "5 次重启后打的字")
    d.expect_field("你好")
    return f"5 次停掉再马上点框：没有闪退，{suffixed} 次首个邮箱框有后缀，打出「你好」"


def first_im(d, name):
    """the input method [name] dragged to the top of 输入法's list: a host started anew starts in it"""
    d.hide_keyboard()
    d.open_settings()
    d.goto("输入法")
    items = [n for n in d.screen().app() if n.cls == "TextView" and n.clickable and n.text]
    it = next((n for n in items if n.text == name), None)
    if not it:
        raise Blocked(f"输入法页没有「{name}」：{[n.text for n in items]}")
    x, y, top = it.c[0], it.c[1], items[0].b[1] + 10
    d.touch(("down", x, y), ("sleep", 0.8), *[st for i in range(1, 5) for st in (("move", x, y + (top - y) * i // 4), ("sleep", 0.1))],
            ("sleep", 0.5), ("up", x, top))
    time.sleep(1)
    order = [n.text for n in d.screen().app() if n.cls == "TextView" and n.clickable and n.text]
    check(order[:1] == [name], f"拖完输入法的顺序是 {order}")


def record_back(d, seconds=8):
    """switched to another input method, ours killed, then back on the text page while the screen is recorded:
    the frames' keyboard halves from ours coming in, in order"""
    import os
    import shutil
    import subprocess
    import tempfile
    import io
    from PIL import Image, ImageChops, ImageStat
    other = next((l for l in d.sh("ime list -s").split() if l and l != IME), None)
    if not other:
        raise Blocked("没有别的输入法可切")
    d.sh(f"ime set {other}")
    time.sleep(3)
    theirs = Image.open(io.BytesIO(d.adb("exec-out", "screencap", "-p", binary=True))).convert("RGB")
    # on the home screen while recording starts: the keys recorded are ours alone
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(1)
    d.sh(f"am kill {PKG}")
    time.sleep(1)
    if d.sh(f"pidof {PKG}").strip():
        raise Blocked("幽默的进程没结束")
    d.sh("logcat -c")
    if not shutil.which("ffmpeg"):
        raise Blocked("这台电脑没有 ffmpeg，拆不了录屏")
    tmp = tempfile.mkdtemp(prefix="uat-rec-")
    try:
        rec = subprocess.Popen(["adb", "-s", d.serial, "shell", "screenrecord", "--time-limit", str(seconds), "/sdcard/uat-rec.mp4"])
        time.sleep(0.8)
        d.sh(f"ime set {IME}")
        d.open_page("text")
        rec.wait(timeout=seconds + 20)
        d.adb("pull", "/sdcard/uat-rec.mp4", os.path.join(tmp, "r.mp4"))
        subprocess.run(["ffmpeg", "-loglevel", "quiet", "-i", os.path.join(tmp, "r.mp4"), "-vf", "fps=10,scale=360:-1",
                        os.path.join(tmp, "f%04d.png")])
        frames = [Image.open(os.path.join(tmp, f)).convert("RGB") for f in sorted(os.listdir(tmp)) if f.endswith(".png")]
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    if not frames:
        raise Blocked("录屏没有帧")
    w, h = frames[0].size

    # above the navigation bar
    def band(f):
        return f.crop((0, int(h * 0.55), w, int(h * 0.92)))
    def keys(b):
        # a light band (the home screen's is dark), no longer one flat colour
        st = ImageStat.Stat(b.convert("L"))
        return st.mean[0] > 170 and st.stddev[0] > 15
    def like(a, b):
        return ImageStat.Stat(ImageChops.difference(a, b).convert("L")).mean[0] < 8
    halves = [band(f) for f in frames]
    other_keys = band(theirs.resize((w, h)))
    # the field may show the other's keys for a moment first: ours come after the last frame with none or with those
    not_ours = [i for i, b in enumerate(halves) if not keys(b) or like(b, other_keys)]
    return halves[not_ours[-1] + 1 if not_ours else 0:]


@case("LC-44", base="B0", mutates=True, visual=True)
def lc44(d):
    import io
    from PIL import Image
    add_im(d, "双拼")
    script("07-shuangpin").luan17(d)
    first_im(d, "双拼")
    d.open_page("text")
    shown = record_back(d)
    log = d.sh("logcat -d | grep -E 'onStartInputView|input method now'")
    if not shown:
        raise Blocked("录屏里没有我们键盘的帧")
    # record_back dropped the frames before ours
    ours = shown
    fw, fh = ours[0].size
    strip = Image.new("RGB", (fw * 3, fh * 2), "white")
    for i, f in enumerate(ours[:6]):
        strip.paste(f, (i % 3 * fw, i // 3 * fh))
    buf = io.BytesIO()
    strip.save(buf, "PNG")
    d.shot((0, 0, strip.width, strip.height), "结束进程后切回：键盘出来的头几帧都是乱序17、空格写「双拼」，没有 26 键和「（不可用）」", png=buf.getvalue())
    d._keys = None
    keys = d.keys(refresh=True)
    check("hp" in keys and "sh" in keys, f"切回来以后键盘是 {sorted(keys)}")
    # past the window's slide-in (0.3 s at 10 fps) every frame is the settled keyboard: the 26 keys drawn till the engine
    # reported, some 0.5 s, would differ
    from PIL import ImageChops, ImageStat
    last = ours[-1]
    moved = [i for i, f in enumerate(ours[3:], 3) if ImageStat.Stat(ImageChops.difference(f, last).convert("L")).mean[0] >= 8]
    check(not moved, f"键盘出来后第 {moved} 帧和最后的样子不同（{len(ours)} 帧）：先画了别的键盘再换")
    view = log.find("onStartInputView")
    now = log.find("input method now")
    return f"键盘出来 {'在' if 0 <= view < now else '不在'}引擎报输入法之前；头几帧拼在截图里"
case("LC-47", needs="manual:真机开着自动旋转（含倒转）转 180° 看键盘不闪、拼音还在；规则由 FoldableUatTest.turnedOverTheKeyboardAndTheCodeStay 断言")(lambda d: None)


def _testbed_button(d, id):
    n = d._node(id)
    if not n:
        raise Blocked(f"输入测试台上没有 {id}")
    d._click(*uat._middle(n["bounds"]))
    time.sleep(1)


@case("LC-48", platforms="harmony")
def lc48(d):
    for f in ("chat_clear", "chat_delete", "chat_area"):
        d.testbed("chat", f)
        d.type("nihao ")
        d.press("enter")
        d.expect_field("", msg=f"{f} 发出后框里还有「{{got}}」")
        d.type("women")
        d.press("enter")
        d.expect_field("women", msg=f"{f} 码行有字时回车后框里是「{{got}}」")
        d.press("enter")
        d.expect_field("")
        sent = [e.get("text") for e in d.testbed_log(f) if e.get("event") == "send"]
        check(sent == ["你好", "women"], f"{f} 发出的是 {sent}")


@case("LC-49", platforms="harmony")
def lc49(d):
    d.testbed("behavior", "refocus")
    d.type("ni")
    _testbed_button(d, "refocus_go")
    time.sleep(2.5)
    check(d.preedit() == "" and d.field_text() == "", f"失焦后码行「{d.preedit()}」、框里「{d.field_text()}」")
    d._keys = None
    d.type("hao ")
    d.expect_field("好")


@case("LC-50", platforms="harmony")
def lc50(d):
    d.testbed("enter", "ime_next")
    d.type("nihao ")
    d.press("enter")
    time.sleep(1)
    d.field = "ime_previous"
    d._keys = None
    d.type("women ")
    d.expect_field("我们")
    acts = [e.get("enterKey") for e in d.testbed_log("ime_next") if e.get("event") == "action"]
    check(acts == [5], f"ime_next 的回车动作 {acts}")
    d.testbed("enter", "ime_next")
    d.type("nihao")
    d.press("enter")
    d.expect_field("nihao")
    check(not [e for e in d.testbed_log("ime_next") if e.get("event") == "action"], "码行有字时回车触发了 Next")


@case("LC-51", platforms="harmony")
def lc51(d):
    for button, field in (("open_dialog", "dialog_field"), ("open_sheet", "sheet_field")):
        d.hdc.sh(f"aa force-stop {uat.HARMONY_TESTBED}")
        d.testbed("behavior")
        _testbed_button(d, button)
        d.field = field
        n = d._node(field)
        if not n:
            raise Blocked(f"弹层里没有 {field}")
        d._click(*uat._middle(n["bounds"]))
        time.sleep(1)
        d._keys = None
        d.type("nihao ")
        d.expect_field("你好", msg=f"{field} 里是「{{got}}」")


@case("LC-52", mutates=True)
def lc52(d):
    note = "页面没有打开"
    entries = ("主题", "输入法设置", "按键")

    def panel(title):
        d.expand_toolbar()
        d.tap_text("状态区域", where="ime", scroll=False, after=0.8)
        d.tap_text(title, where="ime", scroll=False, after=0)

    def said(s):
        return any(note in t for t in s.texts("all"))

    def opens(title, how):
        d.sh("logcat -c")
        panel(title)
        d.wait(lambda s: PKG in d.top_activity() or None, timeout=8, step=0.3, what=f"{how}，{title} 的页面")
        time.sleep(2)
        # the notice goes with the keyboard, so on the screen it is never seen here
        check("page not opened" not in d.sh("logcat -d"), f"{how}，{title} 打开了还提示没打开")
        d.open_page("text")

    # its tasks gone, the process kept: the keyboard is in use
    def no_page():
        for t in re.findall(r"taskId=(\d+): " + re.escape(PKG) + "/", d.sh("am stack list")):
            d.sh(f"am stack remove {t}")
        time.sleep(1)
        check(PKG + "/" not in d.sh("am stack list"), "App 还有页面开着")
        check(d.sh(f"pidof {PKG}").strip(), "键盘的进程没了")

    d.open_page("text")
    for title in entries:
        no_page()
        opens(title, "App 没有页面开着")
    for title in entries:
        opens(title, "App 有页面开着")
    # screen pinning refuses a new task with no error, as a phone's background pop-up limit does
    task = re.search(r"topResumedActivity=.* t(\d+)", d.sh("dumpsys activity activities"))
    if not task:
        raise Blocked("找不到测试页的 task")
    d.after_case.append(lambda: d.sh("am task lock stop"))
    d.sh(f"am task lock {task.group(1)}")
    time.sleep(1.5)
    for title in entries:
        panel(title)
        d.wait(lambda s: said(s) or None, timeout=5, step=0.3, what=f"{title} 被拦下后键盘上方的提示")
        d.shot("ime", f"{title} 被拦下")
        d.wait(lambda s: not said(s) or None, timeout=10, step=0.3, what="提示自己消失")
    d.sh("am task lock stop")
    time.sleep(1.5)
    opens("主题", "解除后")
    return "没拦时都打开、不提示；拦下时三个都提示了"


case("LC-53", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 aPageTheSystemRefusesIsSaidAboveTheKeys")(lambda d: None)
case("LC-54", needs="jvm:FieldRestartTouchUatTest.aKeyHeldIsTypedAfterItsFieldsRestartAndNotInAnotherField、"
     "FieldRestartTouchUatTest.aBackspaceHeldGoesOnDeletingAfterItsFieldsRestartAndStopsOnItsLift")(lambda d: None)


case("LC-60", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 whatAFieldDoesNotTakeIsKeptAndPutInOnce、"
     "aThrowThatWentInIsNotOfferedAfterMoreIsTyped、aBoxSentByItsOwnButtonOffersNothing、"
     "twoPiecesTakenLateGoOneAtATime、aFieldThatCannotBeReadIsGivenNoCopies、"
     "aFieldHeldUpThatTakesItLateHasItOnce、whatIsKeptGoesWithItsFieldAndIsNoneInAPassword")(lambda d: None)


def _hm_every_key(d):
    """the keys as logged, waited for: none is a log being written, not a keyboard without keys"""
    for _ in range(10):
        if keys := d.every_key():
            return keys
        time.sleep(0.5)
    raise Blocked("读不到按键的日志")


def _hm_halves(keys):
    """a split keyboard's three rows of letters: each half's, the letters' widest less narrowest, and whether the space
    spans the gap between"""
    rows = {}
    for id, (l, t, r, b) in keys:
        rows.setdefault(t, []).append((l, r, id))
    top = [sorted(rows[t]) for t in sorted(rows)]
    left, right, gaps = [], [], []
    for row in top[:3]:
        i = max(range(1, len(row)), key=lambda i: row[i][0] - row[i - 1][1])
        gaps.append((row[i - 1][1], row[i][0]))
        left.append([k for _, _, k in row[:i]])
        right.append([k for _, _, k in row[i:]])
    wide = [r - l for row in top[:3] for l, r, k in row if len(k) == 1]
    space = next(((l, r) for row in top[3:] for l, r, k in row if k == "space"), None)
    check(space, f"横屏的底排没有空格：{top[3:]}")
    a, b = max(g[0] for g in gaps), min(g[1] for g in gaps)
    check(b - a > max(wide) // 2, f"横屏的两半之间没有空白：{gaps}")
    return [left, right, max(wide) - min(wide), space[0] < a and space[1] > b]


@case("LC-80", base="B0", mutates="learn", platforms="harmony", needs="harmony:鸿蒙转屏（UAT 包）",
      covers="LC-01 LS-01")
def lc80(d):
    d.type("nihao")
    before = d.preedit(), d.cands()[:3], d.field_text()
    try:
        d.turn(True)
        after = d.preedit(), d.cands()[:3], d.field_text()
        d.shot("full", "打到一半转成横屏")
        halves = _hm_halves(_hm_every_key(d))
        d.type(" ")
        d.expect_field("你好")
    finally:
        d.turn(False)
    d.type("women ")
    d.expect_field("你好我们")
    # typing, Shift is 分词 in its place
    halves[0][2] = [k if k != "apostrophe" else "shift" for k in halves[0][2]]
    check(halves[0] == [["q", "w", "e", "r", "t"], ["a", "s", "d", "f", "g"], ["shift", "z", "x", "c", "v"]] and
          halves[1] == [["y", "u", "i", "o", "p"], ["g", "h", "j", "k", "l"], ["v", "b", "n", "m", "backspace"]],
          f"横屏的两半：{halves[:2]}")
    check(halves[2] <= 2, f"横屏的字母键宽窄差 {halves[2]} px")
    check(halves[3], "横屏的空格没横跨中间的空白")
    check(before[2] == "" and after[2] == "", f"框里：转前「{before[2]}」、转后「{after[2]}」")
    check(after[0].replace(" ", "") == "nihao" and after[1][:1] == before[1][:1], f"转屏前 {before[:2]}，转屏后 {after[:2]}")
    return f"转屏后拼音「{after[0]}」、候选 {after[1]}，空格上屏"


@case("LC-81", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙停掉键盘的进程",
      covers="LC-11 LC-13")
def lc81(d):
    b = uat.HARMONY_BUNDLE

    def killed():
        """the app's and the keyboard's processes, as the system reclaims them; the keyboard at the field again"""
        d.hdc.sh(f"aa force-stop {b}; ime -s {b}; aa start -a EntryAbility -b {b}")
        time.sleep(2)
        d._keys = None
        d._come_up()
    d.type("shi")
    c = d.cands()
    d.clear()
    word = c[2]
    for _ in range(3):
        d.type("shi")
        d.pick(word)
        d.press("enter")
    d.clear()
    time.sleep(2)
    killed()
    d.type("shi")
    learned = d.cands()[:3]
    d.clear()
    d.type("nihao ")
    d.expect_field("你好")
    d.clear()
    if not d._node("bar-more"):
        d._tap_node("bar-menu")
    d._tap_node("bar-more")
    d._await("more-trad_simp", "⋯ 的面板", 5)
    x = [uat._middle(d._node(k)["bounds"]) for k in ("more-trad_simp", "more-punctuation")]
    # within a second of the taps
    d.hdc.sh("; ".join(f"uitest uiInput click {a} {o}" for a, o in x) + f"; aa force-stop {b}")
    killed()
    d.type("guojia ")
    d.expect_field("國家")
    d.type(",")
    d.expect_field("國家,")
    if not d._node("bar-more"):
        d._tap_node("bar-menu")
    d._tap_node("bar-more")
    d._await("more-trad_simp", "⋯ 的面板", 5)
    said = [(d._node(f"more-{k}") or {}).get("text", "") for k in ("trad_simp", "punctuation")]
    d.shot("kb", "杀掉后 ⋯ 里还是繁体、英文标点")
    check(learned.index(word) < c.index(word) if word in learned else False, f"学到的「{word}」没了：{c[:3]} → {learned}")
    check("繁" in said[0] and "英文" in said[1], f"⋯ 里是 {said}")
    return f"「{word}」学到的还在 {learned}；改的 {said} 马上杀掉也还在"

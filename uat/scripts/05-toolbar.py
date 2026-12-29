"""uat/05-toolbar.md. The .md is the source of truth; each function follows its case's 前提/操作/预期."""
import re
import tempfile
import time

from uat import BAR_BOTTOM, TESTBED, Blocked, _layout_nodes, _layout_text, _layout_texts, _middle, app_prefs, case, check, open_host, open_url, script, wait_for

LONG = "今天天气很好，我们一起去公园散步吧。"


def ime(d, text=None, desc=None, after=0.6, contains=False):
    """a node of the keyboard by its text or description (either matches either)"""
    s = d.screen()
    w = text or desc
    if contains:
        n = next((n for n in s.ime() if w in n.text or w in n.desc), None)
    else:
        n = s.find(text=w, where="ime") or s.find(desc=w, where="ime")
    if not n:
        raise Blocked(f"键盘上没有「{text or desc}」")
    d.tap(n.c, after)
    return n


def edit_panel(d):
    d.expand_toolbar()
    ime(d, desc="文本编辑", after=0.8)


def status_panel(d):
    d.expand_toolbar()
    ime(d, desc="状态区域", after=0.8)


def clip_panel(d):
    d.expand_toolbar()
    ime(d, desc="剪贴板", after=0.8)


def back_to_keys(d):
    ime(d, desc="返回键盘", after=0.6)
    d._keys = None


def copy_range(d, start, n, at_copy=None):
    """in the focused field: the cursor at its very start (a tap before the first character: the
    panel's |< goes to the start of the line only), → start times, 选择, → n times, 复制. [at_copy]:
    called right after 复制, while its notice shows"""
    f = d.field()
    d.tap((f.b[0] + 18, f.b[1] + 55), 0.6)
    edit_panel(d)
    s = d.screen()
    right = s.find(desc="向右移动光标", where="ime") or s.find(text="向右移动光标", where="ime")
    sel = s.find(desc="选择", where="ime") or s.find(text="选择", where="ime")
    if start:
        d.taps([right.c] * start, gap=0.05, after=0.3)
    d.tap(sel.c, 0.3)
    d.taps([right.c] * n, gap=0.05, after=0.3)
    ime(d, desc="复制", after=0.2 if at_copy else 0.6)
    if at_copy:
        at_copy()
    ime(d, desc="把光标移动到结尾", after=0.3)
    back_to_keys(d)


def copy_word(d, word, at_copy=None):
    """copy a word of the 长文本 field (the clipboard as 前提)"""
    d.open_page("long")
    i = LONG.index(word)
    copy_range(d, i, len(word), at_copy)


def clip_items(d):
    s = d.screen()
    # below the panel's bar (its back button: the tabs stand in its title), as the first row's centre is above BAR_BOTTOM
    title = next((n for n in s.ime() if n.desc == "返回键盘"), None)
    top = title.b[3] if title else BAR_BOTTOM
    return [n for n in s.ime() if n.text and n.b[1] >= top and n.text not in ("试着复制些东西",)]


def clip_item(d, text):
    return next((n for n in clip_items(d) if n.text.startswith(text)), None)


@case("TB-08", mutates=True)
def tb08(d):
    copy_word(d, "公园")
    d.open_page("text")
    clip_panel(d)
    items = clip_items(d)
    check(items and items[0].text == "公园", f"剪贴板 {[n.text for n in items][:4]}")
    d.tap(items[0].c, 0.8)
    s = d.screen()
    t = d.field_text(s)
    check(t == "公园", f"框里「{t}」")
    check(d.key_node("q", s), "粘贴后没有回到键盘（还在剪贴板面板）")
    return f"最上面「公园」，点后框里「{t}」，回到键盘"


@case("TB-70", mutates=True, visual=True)
def tb70(d):
    copy_word(d, "公园")
    d.open_page("text")
    shots = []
    try:
        for night in (False, True):
            if night:
                d.sh("cmd uimode night yes")
                time.sleep(1.5)
                d.open_page("text")
            clip_panel(d)
            if not night:
                item = clip_item(d, "公园")
                check(item, f"最近 {[n.text for n in clip_items(d)][:4]}")
                d.hold(item.c, 800)
                time.sleep(0.6)
                # the menu's 收藏, in a window of its own; the tab of the same name is on the bar
                s = d.screen()
                tab = next((n for n in s.ime() if n.text == "收藏" and n.b[1] < BAR_BOTTOM), None)
                pick = next((n for n in s.nodes if n.text == "收藏" and (not tab or n.b != tab.b)), None)
                check(pick, "长按菜单里没有「收藏」")
                d.tap(pick.c, 0.1)
                try:
                    d.wait(lambda s: s.find(text="已收藏", where="all"), timeout=3, step=0.1)
                except Blocked:
                    check(False, f"没有提示「已收藏」：{d.screen().texts('all')[-14:]}")
                time.sleep(3.5)
                check(clip_item(d, "公园"), "收藏后最近里没有「公园」了")
            tab = next((n for n in d.screen().ime() if n.text == "收藏" and n.b[1] < BAR_BOTTOM), None)
            check(tab, "栏上没有「收藏」标签")
            d.tap(tab.c, 0.8)
            check(clip_item(d, "公园"), f"收藏页 {[n.text for n in clip_items(d)][:4]}")
            back = d.screen().find(desc="返回键盘", where="ime")
            wide, high = d.png().size
            d.shot((0, back.b[1], wide, high) if back else "full", ("深色" if night else "浅色") + "：收藏页列出「公园」，标签「收藏」是选中的颜色，栏上没有垃圾桶")
            shots.append(night)
            if night:
                item = clip_item(d, "公园")
                check(item, f"深色收藏页 {[n.text for n in clip_items(d)][:4]}")
                d.tap(item.c, 0.8)
                t = d.field_text(d.screen())
                check(t == "公园", f"框里「{t}」")
            else:
                back_to_keys(d)
    finally:
        d.sh("cmd uimode night no")
    time.sleep(1.5)
    return "收藏后提示「已收藏」、最近里还在；收藏页列出它（浅色、深色各一张图），点了粘贴「公园」"


BKSP = "退格"


def lock_desc(d):
    """the clipboard bar's lock by what a tap does: 粘贴后停留 while open, 粘贴后回到键盘 when locked; None: no lock"""
    s = d.screen()
    return next((n.desc for n in s.ime() if n.desc in ("粘贴后停留", "粘贴后回到键盘")), None)


def search_type(d, letters):
    """the clipboard search's letter keys"""
    for c in letters:
        ime(d, c, after=0.3)
    time.sleep(0.6)


def search_found(d):
    """the query's description: 搜索 gy：找到 1 条"""
    return next((n.desc for n in d.screen().ime() if n.desc.startswith("搜索 ")), "")


@case("TB-77", mutates=True, visual=True)
def tb77(d):
    copy_word(d, "公园")
    copy_word(d, "散步")
    d.open_page("text")
    clip_panel(d)
    check(lock_desc(d) == "粘贴后停留", f"栏上的锁：{lock_desc(d)}")
    back = d.screen().find(desc="返回键盘", where="ime")
    bar = (0, back.b[1] - 20, d.png().size[0], back.b[3] + 20) if back else "kb"
    d.shot(bar, "开着的锁在栏最右边")
    ime(d, desc="粘贴后停留", after=0.6)
    check(lock_desc(d) == "粘贴后回到键盘", f"点了锁后：{lock_desc(d)}")
    d.shot(bar, "锁上的锁")
    for w in ("散步", "公园"):
        item = clip_item(d, w)
        check(item, f"面板里没有「{w}」：{[n.text for n in clip_items(d)][:4]}")
        d.tap(item.c, 0.8)
    t = d.field_text(d.screen())
    check(t == "散步公园", f"锁着连点两条后框里「{t}」")
    check(clip_item(d, "公园"), "锁着粘贴后面板关了")
    ime(d, desc="粘贴后回到键盘", after=0.6)
    item = clip_item(d, "公园")
    check(item, f"解锁后面板里没有「公园」：{[n.text for n in clip_items(d)][:4]}")
    d.tap(item.c, 0.8)
    s = d.screen()
    t2 = d.field_text(s)
    check(t2 == "散步公园公园", f"解锁后框里「{t2}」")
    check(d.key_node("q", s), "解锁后粘贴没有回到键盘")
    return f"锁着连贴两条（{t}），面板开着；解锁后贴一条回到键盘（{t2}）"


@case("TB-352", mutates=True, visual=True)
def tb352(d):
    copy_word(d, "公园")
    copy_word(d, "散步")
    d.open_page("chat")
    clip_panel(d)

    def enter(s=None):
        return (s or d.screen()).find(desc="换行", where="ime")

    check(not enter(), "没锁时栏上有 ⏎")
    places = [n.b for n in d.screen().ime() if n.desc in ("搜索剪贴板", "粘贴后停留")]
    back = d.screen().find(desc="返回键盘", where="ime")
    bar = (0, back.b[1] - 20, d.png().size[0], back.b[3] + 20) if back else "kb"
    d.shot(bar, "没锁：没有 ⏎")
    ime(d, desc="粘贴后停留", after=0.6)
    s = d.screen()
    check(enter(s), "锁上后栏上没有 ⏎")
    moved = [n.b for n in s.ime() if n.desc in ("搜索剪贴板", "粘贴后回到键盘")]
    check(moved == places, f"⏎ 出来后放大镜和锁挪了：{places} → {moved}")
    d.shot(bar, "锁上：放大镜左边有 ⏎")
    d.tap(clip_item(d, "散步").c, 0.8)
    ime(d, desc="换行", after=0.6)
    d.tap(clip_item(d, "公园").c, 0.8)
    t = d.field_text(d.screen())
    check(t == "散步\n公园", f"框里「{t!r}」")
    ime(d, desc="粘贴后回到键盘", after=0.6)
    check(not enter(), "解锁后还有 ⏎")
    back_to_keys(d)
    d.open_page("search")
    clip_panel(d)
    check(not enter(), "搜索框里没锁时栏上有 ⏎")
    ime(d, desc="粘贴后停留", after=0.6)
    check(enter(), "搜索框（只有一行）里锁着没有 ⏎")
    d.tap(clip_item(d, "公园").c, 0.8)
    ime(d, desc="换行", after=1.0)
    # the page's form shows 搜索：<text> once submitted, and lets the field go
    searched = next((w for w in d.screen().texts("all") if w.startswith("搜索：")), "")
    check(searched == "搜索：公园", f"搜索框里点 ⏎ 后：「{searched}」")
    app_prefs(d, {"clipboard_return_after_paste": False})
    d.open_page("chat")
    clip_panel(d)
    check(lock_desc(d) is None, f"粘贴后回到键盘关掉时栏上有锁：{lock_desc(d)}")
    check(enter(), "粘贴后回到键盘关掉时栏上没有 ⏎")
    d.shot(bar, "粘贴后回到键盘关掉：没有锁，有 ⏎")
    return f"锁着时有 ⏎，框里「{t!r}」没发出去，解锁后没有；搜索框里锁着有，点了是{searched}；粘贴后回到键盘关掉时也有"


@case("TB-355", mutates=True, visual=True)
def tb355(d):
    # copied first: copy_word goes by 文本编辑, which the arrows put into ⋯
    copy_word(d, "公园")
    # pinned at the left: on the toolbar a hold is the button's menu (TB-372)
    app_prefs(d, {"toolbar_buttons": "clipboard,undo,redo,cursor_move,|,emoji,handwriting,voice,hide,|,cursor_left,cursor_right"})
    d.open_page("text")

    def paste():
        clip_panel(d)
        d.tap(clip_item(d, "公园").c, 0.8)

    paste()
    d.expect_field("公园")
    d.expand_toolbar()
    s = d.screen()
    left, right = s.find(desc="向左移动光标", where="ime"), s.find(desc="向右移动光标", where="ime")
    check(left and right, "栏左边没有 ← →")
    back = s.find(desc="隐藏工具栏", where="ime")
    d.shot((0, back.b[1] - 20, d.png().size[0], back.b[3] + 20) if back else "kb", "固定在栏左边的 ← →（箭头加光标竖线）")
    d.tap(left.c, 0.6)
    paste()
    first = d.expect_field("公公园园", msg="点 ← 一下后贴进去：「{got}」")
    d.expand_toolbar()
    d.hold(d.screen().find(desc="向右移动光标", where="ime").c, 1500)
    paste()
    held = d.expect_field("公公园园公园", msg="按住 → 后贴进去：「{got}」")
    return f"点 ← 移一个字（{first}），按住 → 一直移到末尾（{held}）"


def open_clip_here(d):
    """the clipboard panel from the toolbar as it is: no back press (expand_toolbar's) to hide the keys between"""
    if not d.screen().find(desc="隐藏工具栏", where="ime"):
        ime(d, desc="展开工具栏", after=0.6)
    ime(d, desc="剪贴板", after=0.8)


@case("TB-78", mutates=True)
def tb78(d):
    copy_word(d, "公园")
    d.open_page("text")
    open_clip_here(d)
    ime(d, desc="粘贴后停留", after=0.6)
    back_to_keys(d)
    open_clip_here(d)
    again = lock_desc(d)
    check(again == "粘贴后回到键盘", f"回到键盘再打开：{again}")
    try:
        d.rotate(1)
        time.sleep(1)
        # the keyboard is made again for the new size: the panel goes, the lock stays
        if not lock_desc(d):
            open_clip_here(d)
        turned = lock_desc(d)
    finally:
        d.rotate(0)
    check(turned == "粘贴后回到键盘", f"转屏后再打开：{turned}")
    time.sleep(1)
    if not lock_desc(d):
        open_clip_here(d)
    before = lock_desc(d)
    check(before == "粘贴后回到键盘", f"收起键盘前：{before}")
    back_to_keys(d)
    d.hide_keyboard()
    time.sleep(0.8)
    # the same field tapped, the page not loaded again: another field would unlock it by itself
    f = d.field()
    check(f, "收起键盘后没有聚焦的输入框")
    d.tap(f.c, 1.0)
    open_clip_here(d)
    hidden = lock_desc(d)
    check(hidden == "粘贴后停留", f"收起键盘再弹出后：{hidden}")
    back_to_keys(d)
    return "回到键盘再打开、转屏后再打开仍锁着；收起键盘再弹出后是开着的锁"


@case("TB-80", mutates=True, visual=True)
def tb80(d):
    copy_word(d, "公园")
    copy_word(d, "散步")
    d.open_page("text")
    clip_panel(d)
    ime(d, desc="搜索剪贴板", after=0.8)
    check(not d.screen().find(desc="删除全部最近条目", where="ime"), "搜索时栏上还有垃圾桶")
    search_type(d, "gy")
    said = search_found(d)
    check(said == "搜索 gy：找到 1 条", f"打 gy 后读：「{said}」")
    d.shot("kb", "gy 找到「公园」：加粗带下划线；下面三排字母键，栏上没有垃圾桶")
    check(d.screen().find(text="公园", where="ime"), "gy 没有列出「公园」")
    ime(d, desc=BKSP, after=0.3)
    ime(d, desc=BKSP, after=0.3)
    search_type(d, "sb")
    hit = d.screen().find(text="散步", where="ime")
    check(hit, f"sb 没有列出「散步」（{search_found(d)}）")
    d.tap(hit.c, 0.8)
    s = d.screen()
    t = d.field_text(s)
    check(t == "散步", f"框里「{t}」")
    check(d.key_node("q", s), "点了结果没有回到键盘")
    return f"gy 找到「公园」（{said}），sb 找到「散步」，点了粘贴「{t}」并回到键盘"


@case("TB-82", mutates=True)
def tb82(d):
    copy_word(d, "今天")
    copy_word(d, "天气")
    d.open_page("text")
    clip_panel(d)
    ime(d, desc="粘贴后停留", after=0.6)
    ime(d, desc="搜索剪贴板", after=0.8)
    search_type(d, "t")
    for w in ("今天", "天气"):
        hit = d.screen().find(text=w, where="ime")
        check(hit, f"t 没有列出「{w}」（{search_found(d)}）")
        d.tap(hit.c, 0.8)
    s = d.screen()
    t = d.field_text(s)
    check(t == "今天天气", f"框里「{t}」")
    said = search_found(d)
    check(said.startswith("搜索 t："), f"连点后搜索不在了：「{said}」")
    check(s.find(text="今天", where="ime") and s.find(text="天气", where="ime"), "连点后结果不在了")
    return f"锁着时连点两个结果，框里「{t}」，搜索还开着（{said}）"


case("TB-76", needs="release:要 0.6.2 装好、置顶两条（一条敏感）后覆盖安装这一版；发版时手动跑")(lambda d: None)


def status_find(d, *texts):
    """the first of [texts] on the open status panel, scrolled to if under the fold; None if none is"""
    def find():
        s = d.screen()
        return next((n for x in texts if (n := s.find(text=x, where="ime"))), None)
    n = find()
    if not n:
        # the learning entries (U-88, U-93) push fcitx's toggles to a third row, under the fold
        d.swipe((540, 2000), (540, 1650), 300, 0.8)
        n = find()
    return n


def status_on(d, label):
    """whether the open panel's toggle of that name is on"""
    n = status_find(d, label)
    check(n, f"状态面板没有「{label}」")
    return any(m.checked and m.b[0] <= n.c[0] <= m.b[2] and m.b[1] <= n.c[1] <= m.b[3] for m in d.screen().ime())


def status_toggle(d, frm):
    status_panel(d)
    n = status_find(d, frm)
    if not n:
        raise Blocked(f"状态面板没有「{frm}」")
    d.tap(n.c, 0.8)
    s = d.screen()
    now = next((m.text for m in s.ime() if abs(m.c[0] - n.c[0]) < 30 and abs(m.c[1] - n.c[1]) < 30 and m.text), "")
    back_to_keys(d)
    return now




def kbox(d, s=None):
    s = s or d.screen()
    kb = s.find(rid="keyboard_view", where="ime")
    return kb.b if kb else None


def floating(d):
    status_panel(d)
    ime(d, text="悬浮键盘", after=1.2)


def handle(d, s=None):
    s = s or d.screen()
    dock = s.find(desc="键盘放回底部", where="ime")
    kb = s.find(rid="keyboard_view", where="ime")
    if not dock or not kb:
        raise Blocked("没有悬浮键盘的横条")
    return ((kb.b[0] + kb.b[2]) // 2, dock.c[1]), dock


def drag(d, a, b):
    steps = [("down", *a), ("sleep", 0.2)] + \
        [("move", a[0] + (b[0] - a[0]) * i // 10, a[1] + (b[1] - a[1]) * i // 10) for i in range(1, 11)] + \
        [("sleep", 0.2), ("up", *b)]
    d.touch(*steps)
    time.sleep(0.8)


@case("TB-22", page="sentence", mutates=True, visual=True)
def tb22(d):
    # the sentence field and the text field both on the page: the full page
    open_url(d, "", field=0)
    s0 = d.screen()
    f0 = [n.b for n in s0.app() if n.cls == "EditText" and n.rid != "url_field"]
    floating(d)
    s = d.screen()
    b1 = kbox(d, s)
    f1 = [n.b for n in s.app() if n.cls == "EditText" and n.rid != "url_field"]
    # the bar in slots a little narrower than docked, the icons as big; the toolbar's with no slot in ⋯'s panel (TB-68)
    menu = s.find(desc="展开工具栏", where="ime")
    if menu:
        d.tap(menu.c, 0.8)
    s = d.screen()
    undo, more = s.find(desc="撤销", where="ime"), s.find(desc="状态区域", where="ime")
    d.shot("kb", "悬浮的工具栏和字母")
    # 28 dp at least, all in view (⋯, the way out of floating, too)
    check(undo is not None and undo.b[2] - undo.b[0] >= 72, f"悬浮时工具栏按钮 {undo.b if undo else None}，窄于 28dp")
    check(more is not None and b1 and more.b[2] <= b1[2], f"悬浮时工具栏的 ⋯ {more.b if more else None} 不在键盘里 {b1}")
    h, _ = handle(d, s)
    drag(d, h, (h[0], 500))
    s = d.screen()
    b2 = kbox(d, s)
    d.shot("full", "拖到上半部分")
    wide = d.png().size[0]
    check(b1 and 0.6 < (b1[2] - b1[0]) / wide < 0.85, f"悬浮键盘 {b1}，屏宽 {wide}")
    check(f0[:2] == f1[:2], f"页面被顶起：{f0[:2]} → {f1[:2]}")
    check(b2 and b2[1] < b1[1] - 400, f"拖后键盘 {b2}（拖前 {b1}）")
    # a field outside the keyboard: the second one (句子) if it shows
    s = d.screen()
    fields = [n for n in s.app() if n.cls == "EditText" and n.rid != "url_field"]
    free = [n for n in fields if n.b[3] < b2[1] or n.b[1] > b2[3]]
    if len(free) >= 2:
        d.tap(free[1].c, 0.8)
        check(d.field() and d.field().b == free[1].b, "点键盘外的框焦点没过去")
    a = d.key_node("a")
    x, y = a.c
    # a moment for the bubble to be drawn: the release build's frame can come after an immediate screencap
    d.sh(f"input motionevent DOWN {x} {y}; sleep 0.1; screencap -p /sdcard/uat-p.png; input motionevent UP {x} {y}")
    png = d.adb("exec-out", "cat", "/sdcard/uat-p.png", binary=True)
    d.shot((max(0, x - 300), max(0, a.b[1] - 330), min(wide, x + 300), a.b[3] + 20), "按住 a", png=png)
    return f"悬浮 {b1} → 拖到 {b2}；页面不动"


@case("TB-23", mutates=True, visual=True)
def tb23(d):
    floating(d)
    h, _ = handle(d)
    drag(d, h, (330, 300))
    b1 = kbox(d)
    d.back(1.0)
    f = next(n for n in d.screen().app() if n.cls == "EditText" and n.rid != "url_field")
    d.tap(f.c, 1.2)
    b2 = kbox(d)
    d.rotate(1)
    s = d.screen()
    if not s.find(rid="keyboard_view", where="ime"):
        f = next((n for n in s.app() if n.cls == "EditText" and n.rid != "url_field"), None)
        if f:
            d.tap(f.c, 1.2)
    # 横屏键盘样式 is its own: floating there at its own spot, the bottom until dragged
    if not d.screen().find(desc="键盘放回底部", where="ime"):
        floating(d)
    b3 = kbox(d)
    h, _ = handle(d)
    drag(d, h, (2000, 150))
    b3r = kbox(d)
    d.shot("full", "横屏")
    d.rotate(0)
    s = d.screen()
    if not s.find(rid="keyboard_view", where="ime"):
        f = next((n for n in s.app() if n.cls == "EditText" and n.rid != "url_field"), None)
        if f:
            d.tap(f.c, 1.2)
    b4 = kbox(d)
    check(b1 and b2 and abs(b1[1] - b2[1]) < 20 and abs(b1[0] - b2[0]) < 20, f"收起再出 {b1} → {b2}")
    check(b3 and b3[1] > 300, f"横屏时 {b3}（没放过，应在底部，不跟竖屏的左上）")
    check(b3r and b3r[1] < 500 and b3r[2] > 1600, f"横屏拖到右上 {b3r}")
    check(b4 and b4[0] < 300 and b4[1] < 900, f"转回竖屏 {b4}（还在左上）")
    return f"左上 {b1}，再出 {b2}，横屏 {b3} → 右上 {b3r}，竖屏 {b4}"




case("TB-53", needs="manual:平面键时悬浮键盘竖屏、横屏的四角，看图")(lambda d: None)
case("TB-90", needs="manual:要装 autofill-dummy 当密码管理器，建议是它那边画的，看划的方向和有没有滚动条")(lambda d: None)
case("TB-88", needs="manual:打到一半在 ⋯ 面板里点单词提示，已打的照原样上屏；还没写成脚本，在模拟器上手工跑")(lambda d: None)
case("TB-89", needs="manual:单词提示只在英文里、网址邮箱密码框里没有；还没写成脚本，在模拟器上手工跑")(lambda d: None)
case("TB-92", needs="manual:栏上和 ⋯ 面板里全角、中英文标点的图（截图）和打出的全角数字、半角逗号；按钮规则由 ToolbarSituationsUatTest 查，还没写成脚本，在模拟器上手工跑")(lambda d: None)


@case("TB-41", mutates=True)
def tb41(d):
    status_toggle(d, "中文标点")
    stale = []
    for i in range(20):
        want = "英文" if i % 2 == 0 else "拼音"
        d.press("globe", after=0.8)
        d._keys = None
        name = d.im_label()
        if want not in name:
            stale.append(f"第 {i + 1} 次「{name}」")
    check(not stale, f"读到的还是上一个：{stale[:3]}（共 {len(stale)} 次）")
    return "20 次都读到新名字"


case("TB-46a", needs="manual:选中块的底色和字在浅色、深色主题下看得清，要人眼看")(lambda d: None)


@case("TB-51", visual=True)
def tb51(d):
    d.type("nihao")
    time.sleep(0.6)
    ime(d, desc="展开候选词列表")
    time.sleep(0.6)
    d.shot("kb", "展开候选：右侧一列")
    kb = script("02-keyboard")
    # the column's keys by scene id come from Dumper alone: under `uiautomator dump` the order is the screenshot's
    order = kb.side_order(d) if kb.board_keys(d) else None
    check(order in (None, ["page-up", "page-down", "backspace", "enter"]), f"26 键时右侧一列是 {order}")
    before = [n.text for n in d.screen().ime() if n.text]
    ime(d, desc="更多候选词", after=0.8)
    after = [n.text for n in d.screen().ime() if n.text]
    check(before != after, f"翻页前后一样 {before[:6]}")
    d.shot("kb", "下一页")
    return f"翻页 {before[:3]} → {after[:3]}" + ("" if order else "（没有 Dumper：右侧一列的顺序看截图）")


# 99 characters, no newline: put on the clipboard 3000 times over by the test host
CLIP_UNIT = "今天天气很好，我们一起去公园散步吧。The quick brown fox jumps over the lazy dog. 第123号文件已经发送到邮箱，请查收。明天见，再会吧朋友们。okay!!"


def testbed_multiline(d):
    """the testbed's 多行 field, empty (the app started afresh) and tapped: the keyboard is up"""
    d.sh(f"am force-stop {TESTBED}")
    d.testbed("types")
    n = d.wait(lambda s: next((x for x in s.app() if x.rid == "multiline" and x.pkg == TESTBED), None), 15,
               what="the testbed's 多行 field")
    d.tap(n.c, 1.5)
    d.page = None
    d.host = None
    d._keys = None


def multiline_length(d, want, timeout=40):
    """the 多行 field's text once it holds want characters or has stopped growing: read from the
    testbed (the screen's text stops at 100 000 characters), the app laying it out for seconds"""
    end = time.time() + timeout
    last, same = -1, 0
    while time.time() < end:
        try:
            t = d.testbed_state()["multiline"]["text"]
        except Blocked:
            t = None   # still inside the IME's batch edit
        if t is not None:
            if len(t) >= want:
                return t
            same = same + 1 if len(t) == last else 0
            last = len(t)
            if same >= 4:
                return t
        time.sleep(1.0)
    raise Blocked(f"等了 {timeout} 秒框里还在变（{last} 字）")


@case("TB-54", mutates=True)
def tb54(d):
    times = 3000
    want = len(CLIP_UNIT) * times
    got = []
    for way in ("候选栏的建议", "剪贴板面板"):
        d.step(way)
        open_host(d, clip=CLIP_UNIT, clipTimes=times)
        testbed_multiline(d)
        if way == "候选栏的建议":
            ime(d, text=CLIP_UNIT[:6], contains=True, after=1.0)
        else:
            clip_panel(d)
            item = clip_item(d, CLIP_UNIT[:6])
            if not item:
                raise Blocked(f"剪贴板面板里没有这一条：{[n.text[:10] for n in clip_items(d)][:4]}")
            d.tap(item.c, 1.0)
        t = multiline_length(d, want)
        check(len(t) == want and t.startswith(CLIP_UNIT) and t.endswith(CLIP_UNIT),
              f"{way}：框里 {len(t)} 字，应有 {want} 字")
        got.append(len(t))
        d.shot("kb", f"{way}粘贴后")
    return f"候选栏 {got[0]} 字、面板 {got[1]} 字，都整段"


@case("TB-351", mutates=True)
def tb351(d):
    got = []
    for clip, way in (("（）", "剪贴板面板"), ("（", "候选栏的提示")):
        d.step(f"{way}贴「{clip}」")
        open_host(d, clip=clip)
        testbed_multiline(d)
        if way == "剪贴板面板":
            clip_panel(d)
            item = next((n for n in clip_items(d) if n.text == clip), None)
            if not item:
                raise Blocked(f"剪贴板面板里没有「{clip}」：{[n.text[:10] for n in clip_items(d)][:4]}")
            d.tap(item.c, 1.0)
        else:
            ime(d, text=clip, after=1.0)
        st = d.testbed_state()["multiline"]
        check(st["text"] == clip and st["selStart"] == len(clip),
              f"{way}贴「{clip}」后框里「{st['text']}」，光标在 {st['selStart']}")
        got.append(f"{way}「{st['text']}」光标 {st['selStart']}")
        d.shot("kb", f"{way}粘贴后")
    return "；".join(got) + "，都照原样"


def resizer(d, s=None):
    s = s or d.screen()
    r = s.find(desc="调整悬浮键盘大小", where="ime")
    if not r:
        raise Blocked("悬浮键盘的条上没有调大小的按钮")
    return r


def kwidth(d):
    b = kbox(d)
    return b[2] - b[0] if b else 0


# floating dragged up to the screen's middle: at the bottom, where it first floats, there is no room under it to grow
def floating_up(d):
    floating(d)
    h, _ = handle(d)
    drag(d, h, (h[0], 1300))


@case("TB-58", mutates=True, visual=True)
def tb58(d):
    floating_up(d)
    b1 = kbox(d)
    r = resizer(d)
    drag(d, r.c, (r.c[0] - 120, r.c[1] + 120))
    b2 = kbox(d)
    d.shot("ime", "放大")
    r = resizer(d)
    drag(d, r.c, (r.c[0] + 200, r.c[1] - 200))
    b3 = kbox(d)
    d.shot("ime", "缩小")
    check(b1 and b2 and b2[2] - b2[0] > (b1[2] - b1[0]) + 40, f"放大 {b1} → {b2}")
    check(b2 and abs(b2[2] - b1[2]) < 6 and abs(b2[1] - b1[1]) < 6, f"右上角不动 {b1} → {b2}")
    check(b3 and b3[2] - b3[0] < (b1[2] - b1[0]) - 40, f"缩小 {b1} → {b3}")
    return f"{b1} → 放大 {b2} → 缩小 {b3}"


@case("TB-60", mutates=True, visual=True)
def tb60(d):
    def shown():
        s = d.screen()
        if not s.find(rid="keyboard_view", where="ime"):
            f = next((n for n in s.app() if n.cls == "EditText" and n.rid != "url_field"), None)
            if f:
                d.tap(f.c, 1.2)

    floating_up(d)
    r = resizer(d)
    drag(d, r.c, (r.c[0] + 120, r.c[1] - 120))
    upright = kwidth(d)
    d.rotate(1)
    shown()
    if not d.screen().find(desc="键盘放回底部", where="ime"):
        floating(d)
    turned = kwidth(d)
    d.shot("ime", "横屏")
    # half way up: rotate(1) makes every display 2340x1080, so 540 px is half its height
    h, _ = handle(d)
    drag(d, h, (h[0], 540))
    r = resizer(d)
    drag(d, r.c, (r.c[0] - 120, r.c[1] + 120))
    bigger = kwidth(d)
    d.rotate(0)
    shown()
    again = kwidth(d)
    d.rotate(1)
    shown()
    turned_again = kwidth(d)
    d.shot("ime", "横屏调大、转回竖屏再转过来")
    d.rotate(0)
    check(upright and turned and turned != upright, f"横屏 {turned}，竖屏调过的 {upright}（横屏是自己那份）")
    check(bigger > turned + 40, f"横屏调大 {turned} → {bigger}")
    check(abs(again - upright) < 6, f"横屏调大后转回竖屏 {again}，应是 {upright}")
    check(abs(turned_again - bigger) < 6, f"再转成横屏 {turned_again}，应是横屏调大的 {bigger}")
    return f"竖屏 {upright}，横屏 {turned} → 调大 {bigger}，转回竖屏 {again}，再横屏 {turned_again}"


case("TB-61", needs="jvm:FloatingUatTest.itsSizeIsKeptShownAgainAndDockedAndFloatingAgain、FloatingStoreTest.neverKeptEitherWayItIsWhere060LeftIt")(lambda d: None)


case("TB-64", needs="jvm:BarIconsThemeTest.aToggleOnDrawsItsIconInTheSelectedColour、BarIconsThemeTest.tradSimpsTwoStatesAreTwoIcons、"
               "BarIconsThemeTest.aThemesIconNotReadYetIsNothingTillItIsNeverTheAppsFirst")(lambda d: None)


@case("TB-86", mutates="learn", visual=True)
def tb86(d):
    """⌄ at the far right while typing and with 联想's × alike: a button moving under the thumb is tapped wrongly"""
    d.open_page("text")

    def bar():
        s = d.screen()
        e = s.find(rid="expand_candidate_btn", where="ime")
        x = s.find(rid="drop_predictions_btn", where="ime")
        kb = s.find(rid="keyboard_view", where="ime")
        return e, x, kb

    d.type("nihao")
    d.cands()
    typing, x0, kb = bar()
    d.shot("ime", "打 nihao：最右边是 ⌄，没有 ×")
    d.pick("你好")
    for _ in range(20):
        predicting, x, _ = bar()
        if x is not None:
            break
        time.sleep(0.3)
    d.shot("ime", "上屏「你好」后的联想：⌄ 还在最右边同一处，× 在它左边")
    d.clear()
    check(typing is not None and x0 is None, f"打字时 ⌄ {typing and typing.b}，× {x0 and x0.b}")
    check(kb is None or typing.b[2] == kb.b[2], f"打字时 ⌄ 的右边 {typing.b[2]}，键盘右边 {kb and kb.b[2]}")
    check(predicting is not None and x is not None, f"联想时 ⌄ {predicting and predicting.b}，× {x and x.b}")
    check(predicting.b == typing.b, f"⌄ 挪了：打字时 {typing.b}，联想时 {predicting.b}")
    check(x.b[2] <= predicting.b[0], f"× {x.b} 不在 ⌄ {predicting.b} 左边")
    return f"⌄ {typing.b} 两种情况一样；× {x.b}"


def page_find(d, words):
    """[words] on 工具栏按钮, scrolled to, off the bottom sixth, where the navigation bar may sit"""
    low = d.screen_h() * 5 // 6
    for _ in range(10):
        s = d.screen()
        n = s.find(contains=words)
        if n and n.c[1] < low:
            return n
        if not d.scroll(s):
            break
    n = d.screen().find(contains=words)
    if not n:
        raise Blocked(f"工具栏按钮页里没有「{words}」")
    return n


@case("TB-87", base="B0-英文", mutates=True, visual=True)
def tb87(d):
    """the toolbar's 单词提示: English's words, or each letter typed as it is, a tap apart"""
    d.hide_keyboard()
    d.open_settings()
    d.goto("按键", "工具栏按钮")
    page_find(d, "已隐藏")
    d.tap(page_find(d, "已隐藏").c, 0.6)
    d.tap(page_find(d, "单词提示").c, 0.6)
    s = d.screen()
    check(s.find(contains="只在英文里出现"), "单词提示的菜单里没写只在英文里出现")
    d.shot("app", "点单词提示：选位置的菜单")
    d.tap(s.find(contains="展开后显示").c, 0.6)
    check(d.screen().find(contains="单词提示放进展开栏了"), "没说单词提示放进展开栏了")
    d.back()
    d.open_page("text")
    d.switch_im("英文")

    def hint(note):
        """the bar's button, else its cell in ⋯'s panel"""
        d.expand_toolbar()
        b = d.screen().find(contains="单词提示", where="ime")
        if not b:
            ime(d, desc="状态区域", after=0.8)
            b = d.wait_text("单词提示", 5, where="ime")
        d.shot("ime", note)
        return b

    d.tap(hint("单词提示开着（亮起）").c, 0.3)
    d.wait(lambda s: s.find(contains="单词提示：关（逐个字母上屏）", where="all"), 5, step=0.2, what="提示条「单词提示：关（逐个字母上屏）」")
    d.type("hello")
    d.expect_field("hello")
    time.sleep(0.5)
    letters = d.candidates()
    d.shot("ime", "关着：hello 逐个字母上屏，没有候选")
    d.clear()
    d.tap(hint("单词提示关着（不亮）").c, 0.3)
    d.wait(lambda s: s.find(text="单词提示：开", where="all"), 5, step=0.2, what="提示条「单词提示：开」")
    d.type("hello")
    words = d.cands(want="hello")
    d.shot("ime", "开着：打 hello 有单词候选")
    d.clear()
    check(not letters, f"关着时打 hello 有候选 {letters}")
    check("hello" in words, f"开着时 hello 的候选 {words}")
    return f"关：直接上屏 hello；开：候选 {words[:3]}"


HARMONY_CLIPBOARD = "harmony:鸿蒙的剪贴板面板"


def harmony_clip(d, text):
    """text on the system's pasteboard, the field empty after"""
    d.fill(d.field, text)
    for keys in ("2072 2017", "2072 2019"):
        d.hdc.sh(f"uitest uiInput keyEvent {keys}")
        time.sleep(0.4)
    d.hdc.sh("uitest uiInput keyEvent 2055")
    d.expect_field("")


def harmony_keep_clips(d, on):
    """记录剪贴板历史 of the page shown turned: turned on, it asks again to read the pasteboard, over the page"""
    d._tap_node("clipboard-clipboard_enable")
    time.sleep(1)
    d._refuse_permission()
    got = (d._node("clipboard-clipboard_enable") or {}).get("checked")
    check(got == on, f"点了「记录剪贴板历史」，开关是 {got}，不是 {on}")


def harmony_clip_act(d, line):
    d.hold_node("clip-0")
    node = d.menu_node(f"clip-act-{line}")
    check(node, f"长按菜单里没有 clip-act-{line}")
    d._click(*_middle(node["bounds"]))
    time.sleep(0.6)


@case("TB-93", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD,
      covers="TB-08 TB-70")
def tb93(d):
    harmony_clip(d, "hello world")
    d.bar("clipboard")
    check(d._node("clip-empty"), "没粘贴过，「最近」不是空的")
    d.shot("kb", "剪贴板空着")
    d._tap_node("clip-paste")
    d.expect_field("hello world")
    check(not d._node("clipboard"), "粘贴后没回到键盘")
    d.bar("clipboard")
    d.shot("kb", "最近有一条")
    d._tap_node("clip-0")
    d.expect_field("hello world" * 2)
    check(not d._node("clip-0"), "点了一条，面板没收起")
    d.bar("clipboard")
    # the line goes 3 s after: read from the tap on, as 删除's below
    d.hold_node("clip-0")
    favorite = d._node("clip-act-Favorite")
    check(favorite, "长按菜单里没有「收藏」")
    d._click(*_middle(favorite["bounds"]))
    tapped, said = time.time(), None
    while not said and time.time() - tapped < 2.5:
        said = (d._node("said") or {}).get("text")
    check(said == "已收藏", f"收藏后说「{said}」")
    d._tap_node("clip-search")
    for k in "wo":
        d._tap_node(f"clip-key-{k}")
    hit = (d._node("clip-hit-0") or {}).get("text", "")
    d.shot("kb", "搜索 wo")
    check("hello world" in hit and "★" in hit, f"搜索出的是「{hit}」")
    field = d.field_text()
    d.hold_node("clip-key-back")
    gone = (d._node("clip-search-typed") or {}).get("text", "")
    check("wo" not in gone and "w" not in gone and d.field_text() == field, f"按住 ⌫ 后搜索框「{gone}」，框里「{d.field_text()}」")
    d._tap_node("clip-search")
    harmony_clip_act(d, "Split")
    d._tap_node("clip-piece-1")
    d.shot("kb", "切词，选了第 2 块")
    d._tap_node("clip-split-commit")
    d.expect_field("hello world" * 2 + "world")
    d.bar("clipboard")
    # the line goes 3 s after 删除 and a reading of the screen takes 0.6 s or more under load: no pause after the
    # tap, 撤销 tapped from the first reading that has it
    d.hold_node("clip-0")
    delete = d.menu_node("clip-act-Delete")
    check(delete, "长按菜单里没有「删除」")
    d._click(*_middle(delete["bounds"]))
    tapped, said, undo = time.time(), None, None
    while not undo and time.time() - tapped < 2.5:
        layout = d.hdc.layout()
        said = (d._node("said", layout) or {}).get("text")
        undo = d._node("undo-act", layout)
    check(undo, f"删除后没有「撤销」，说「{said}」")
    d._click(*_middle(undo["bounds"]))
    late = time.time() - tapped
    back = wait_for(lambda: d._node("clip-0"), 3)
    if not back and late > 3:
        raise Blocked(f"撤销点晚了：删除后 {late:.1f} s 才点，提示条只留 3 s")
    check(said == "已删除 1 项" and back, f"说「{said}」，撤销后没回来")
    d._tap_node("clip-clear")
    d._tap_node("clip-clear-ok")
    check(d._node("clip-empty"), "清空后还有")
    d._tap_node("clip-favorites")
    check(d._node("clip-0"), "清空把收藏也删了")
    d._tap_node("clip-0")
    d.expect_field("hello world" * 2 + "world" + "hello world")
    return f"点一条就上屏，搜索「{hit}」，切词上屏 world，清空后收藏还在、点了上屏"


@case("TB-454", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD, covers="TB-453")
def tb454(d):
    said = lambda: " ".join(t for t in _layout_texts(d.hdc.layout()) if t)

    def answer(text):
        time.sleep(0.8)
        at = _layout_text(d.hdc.layout(), text)
        check(at, f"没有「{text}」：{said()[:120]}")
        d._click(*_middle(at["bounds"]))
        time.sleep(0.8)
    harmony_clip(d, "park")
    d.bar("clipboard")
    d._tap_node("clip-paste")
    d.bar("clipboard")
    harmony_clip_act(d, "Edit")
    check(wait_for(lambda: d._node("clip-text"), 8), "点编辑，没打开编辑的页")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(0.8)
    check(not d._node("clip-text") and "放弃这次的修改" not in said(), "没改过，返回时没有直接关")
    d.back_to_field()
    d.bar("clipboard")
    harmony_clip_act(d, "Edit")
    check(wait_for(lambda: d._node("clip-text"), 8), "再点编辑，没打开编辑的页")
    d.fill("clip-text", " walk")
    # the first puts the keyboard away
    for _ in range(2):
        if "继续编辑" not in said():
            d.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)
    answer("继续编辑")
    kept = (d._node("clip-text") or {}).get("text", "")
    check("park" in kept and "walk" in kept, f"继续编辑，框里是「{kept}」")
    d._tap_node("clip-cancel")
    answer("放弃")
    check(not d._node("clip-text"), "放弃后编辑还开着")
    d.back_to_field()
    d.bar("clipboard")
    left = (d._node("clip-0") or {}).get("text", "")
    check("walk" not in left, f"放弃了，剪贴板里却是「{left}」")
    return f"没改过直接关；改了先问，继续编辑还是「{kept}」；放弃后没变"


@case("TB-94", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD)
def tb94(d):
    harmony_clip(d, "not kept")
    d.app_page("clipboard")
    if not d._node("clipboard-grant"):
        raise Blocked("已经允许过读取剪贴板（TB-340 等跑过）：卸载重装再跑")
    for on in ("false", "true", "false"):
        harmony_keep_clips(d, on)
    d.back_to_field()
    d.bar("clipboard")
    check(d._node("clip-enable"), "关着时面板没说要开启")
    d._tap_node("clip-paste")
    d.expect_field("not kept")
    d.app_page("clipboard")
    harmony_keep_clips(d, "true")
    d.back_to_field()
    d.bar("clipboard")
    check(d._node("clip-empty"), "关着时粘贴的记下了")
    return "关着时粘贴照常上屏，没记下"


@case("TB-96", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD,
      covers="TB-80")
def tb96(d):
    harmony_clip(d, "今天 hello")
    d.bar("clipboard")
    d._tap_node("clip-paste")
    d.restart("url")
    d.bar("clipboard")
    d._tap_node("clip-search")
    last = ""

    def found(typed):
        nonlocal last
        for _ in last:
            d._tap_node("clip-key-back")
        last = typed
        for k in typed:
            d._tap_node(f"clip-key-{k}")
        time.sleep(0.6)
        return (d._node("clip-hit-0") or {}).get("text", "")
    hit = found("jt")
    d.shot("kb", "网址框里搜索 jt")
    check("今天" in hit, f"搜索出的是「{hit}」")
    more = {typed: found(typed) for typed in ("jintian", "hel", "xyz")}
    check("今天" in more["jintian"] and "今天" in more["hel"], f"拼音、英文搜索：{more}")
    check(not more["xyz"], f"没有的也搜出了「{more['xyz']}」")
    found("jt")
    d._tap_node("clip-hit-0")
    d.expect_field("今天 hello")
    check(not d._node("clip-hit-0"), "点了找到的，搜索没关")
    d.bar("clipboard")
    harmony_clip_act(d, "Favorite")
    d._tap_node("clip-clear")
    d._tap_node("clip-clear-ok")
    d._tap_node("clip-search")
    last = ""
    kept = found("jt")
    check("今天" in kept and "★" in kept, f"只在收藏里的，搜索出的是「{kept}」")
    d._tap_node("clip-search")
    d._tap_node("clip-favorites")
    harmony_clip_act(d, "Split")
    pieces = [(d._node(f"clip-piece-{i}") or {}).get("text", "") for i in range(2)]
    d.shot("kb", "网址框里切词")
    check(d._node("clip-piece-1") and not d._node("clip-piece-2"), f"切成了 {pieces}")
    return f"搜索「{hit}」，切成两块"



@case("TB-315", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD)
def tb315(d):
    # short: its first three pieces stand in one row at any screen's text size
    link, clean = "https://qq.com/search?q=youmo&utm_source=x", "https://qq.com/search?q=youmo"
    harmony_clip(d, link)
    d.bar("clipboard")
    d._tap_node("clip-paste")
    d.expect_field(link, msg="粘贴上屏的不是原样：「{got}」")
    d.bar("clipboard")
    kept = (d._node("clip-0") or {}).get("text", "")
    check(kept == clean, f"「最近」记的是「{kept}」")
    harmony_clip_act(d, "Split")
    layout = d.hdc.layout()
    pieces = [d._node(f"clip-piece-{i}", layout) for i in range(3)]
    check(all(pieces), f"切词不到三块：{pieces}")
    (x1, y1), (x2, y2) = _middle(pieces[0]["bounds"]), _middle(pieces[2]["bounds"])
    check(abs(y1 - y2) < 20, "前三块不在一行")
    d.hdc.sh(f"uitest uiInput swipe {x1} {y1} {x2} {y2} 400")
    time.sleep(0.6)
    d.shot("kb", "从第一块滑到第三块")
    texts = "".join(p["text"] for p in pieces)
    d._tap_node("clip-split-commit")
    d.expect_field(link + texts, msg=f"滑选上屏后框里是「{{got}}」，不是原样加「{texts}」")
    d.bar("clipboard")
    d.hold_node("clip-0")
    check(d._node("clip-act-Share"), "长按菜单里没有「分享」")
    d._tap_node("clip-act-Share")
    time.sleep(3)
    d.shot("all", "系统分享面板")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(1)
    d.back_to_field()
    d.bar("clipboard")
    card = d._node("clip-0")
    x, y = _middle(card["bounds"])
    right = int(re.findall(r"-?\d+", card["bounds"])[2])
    d.hdc.sh(f"uitest uiInput swipe {right - 30} {y} 10 {y} 600")
    time.sleep(0.4)
    layout = d.hdc.layout()
    said = (d._node("said", layout) or {}).get("text")
    d.shot("kb", "左滑删掉第一条")
    check(said == "已删除 1 项", f"左滑后说「{said}」，第一条{'还在' if d._node('clip-0', layout) else '没了'}，卡片 {card['bounds']}")
    return f"记成「{kept}」，滑选「{texts}」，分享、左滑删除"


HARMONY_PASTEBOARD = "harmony:鸿蒙允许读取剪贴板（声明 READ_PASTEBOARD 的包）"


def harmony_grant_pasteboard(d):
    """设置 → 剪贴板, READ_PASTEBOARD allowed in the system's dialog (the page asks the first time, its yellow line later)"""
    d.app_page("clipboard", refuse=False)

    def allow():
        end = time.time() + 6
        while time.time() < end:
            # the emulator may be in English; 始终允许 rather than 仅本次允许, which lasts till the app stops
            if d.answer_permission("始终允许", "Allow all the time", "允许", "Allow"):
                time.sleep(0.7)
                return True
            time.sleep(0.5)
        return False

    d.shot("all", "剪贴板设置页，问允许读取剪贴板")
    if not allow() and (line := d._node("clipboard-grant")):
        # Clipboard.ets's words for a build that does not declare it
        if "这个版本读不了剪贴板" in line.get("text", ""):
            raise Blocked("这个包没声明 READ_PASTEBOARD：要 uat/tools/harmony-haps.sh 编的 main（PASTEBOARD=1）")
        d._tap_node("clipboard-grant")
        d.shot("all", "点了黄色那行")
        if not allow():
            raise Blocked(f"没找到系统的「允许」，屏上是 {[t for t in _layout_texts(d.hdc.layout()) if t][:30]}")
    check(not d._node("clipboard-grant"), f"允许后还说「{(d._node('clipboard-grant') or {}).get('text')}」")
    d.back_to_field()


@case("TB-340", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PASTEBOARD,
      covers="TB-09")
def tb340(d):
    harmony_grant_pasteboard(d)
    harmony_clip(d, "copied by youmo")
    hint = d._await("bar-clip", "候选栏的剪贴板提示", 5)
    d.shot("kb", "候选栏的剪贴板提示")
    check("copied by youmo" in str(hint), f"提示是 {hint}")
    d._tap_node("bar-clip")
    d.expect_field("copied by youmo")
    check(not d._node("bar-clip"), "点了提示还在")
    d.bar("clipboard")
    kept = (d._node("clip-0") or {}).get("text", "")
    check(kept == "copied by youmo", f"「最近」第一条是「{kept}」")
    return "键盘弹出时记下、候选栏提示，点了上屏"


@case("TB-341", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PASTEBOARD)
def tb341(d):
    harmony_grant_pasteboard(d)
    harmony_clip(d, "while shown")
    d._await("bar-clip", "复制后候选栏的剪贴板提示", 5)
    d.hold_node("bar-clip")
    piece = d._await("clip-piece-0", "长按提示打开的切词", 5)
    d.shot("kb", "长按提示的切词")
    check(piece.get("text") in ("while", "while shown", "w"), f"切词第一块是「{piece.get('text')}」")
    d._tap_node("clip-split-back")
    d._tap_node("clip-back")
    harmony_clip(d, "while shown")
    d._await("bar-clip", "再复制后的提示", 5)
    time.sleep(31)
    check(not d._node("bar-clip"), "31 秒后提示还在")
    return f"长按切词第一块「{piece.get('text')}」，31 秒后提示消失"


@case("TB-402", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PASTEBOARD)
def tb402(d):
    harmony_grant_pasteboard(d)
    harmony_clip(d, "hello world")
    d.bar("clipboard")
    harmony_clip_act(d, "Split")
    buttons = ("clip-split-reset", "clip-split-copy", "clip-split-commit")
    places = [d._node(b)["bounds"] for b in buttons]
    d._tap_node("clip-piece-1")
    d.shot("kb", "切词，选了第 2 块")
    check([d._node(b)["bounds"] for b in buttons] == places, "选中后按钮挪了位置")
    d._tap_node("clip-split-copy")
    said = (d._node("said") or {}).get("text")
    d.shot("kb", "复制后还在切词")
    check(said == "已复制", f"复制后说「{said}」")
    check(d._node("clip-piece-1"), "复制后切词关了")
    check(not d._node("bar-clip"), "切词上面盖着剪贴板提示")
    d._tap_node("clip-split-back")
    kept = d._await("clip-0", "「最近」的第一条", 5).get("text", "")
    check(kept == "world", f"「最近」第一条是「{kept}」")
    return "复制了 world，切词还开着，「最近」第一条是它"


@case("TB-342", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PASTEBOARD)
def tb342(d):
    harmony_grant_pasteboard(d)
    d.app_page("clipboard")
    d._tap_node("clipboard-clipboard_enable")
    d.back_to_field()
    harmony_clip(d, "not read")
    time.sleep(2)
    check(not d._node("bar-clip"), "关着时候选栏有剪贴板提示")
    d.bar("clipboard")
    check(d._node("clip-enable"), "关着时面板没说要开启")
    d.app_page("clipboard")
    d._tap_node("clipboard-clipboard_enable")
    d.back_to_field()
    check(not d._node("bar-clip"), "打开后补了关着时复制的提示")
    d.bar("clipboard")
    check(d._node("clip-empty"), f"打开后「最近」有「{(d._node('clip-0') or {}).get('text')}」")
    return "关着时不读，打开后也不补记"


@case("TB-95", platforms="harmony", needs="harmony:画的工具栏")
def tb95(d):
    check(d._node("bar-menu") and d._node("bar-emoji") and d._node("bar-hide"), "工具栏上没有 ›、表情或收起键盘")
    check(not d._node("bar-clipboard"), "工具栏没点开就有剪贴板")
    d._tap_node("bar-menu")
    check(d._node("bar-clipboard") and d._node("bar-more"), "点开的工具栏里没有剪贴板或 ⋯")
    d.shot("kb", "点开的工具栏")
    d._tap_node("bar-more")
    d._await("more-theme", "⋯ 的面板")
    check(d._node("more-quick_input") and d._node("more-input_method_settings") and d._node("more-settings"),
          "⋯ 里没有快速输入、输入法设置或设置")
    d._tap_node("bar-more")
    time.sleep(0.6)
    check(not d._node("more-theme"), "再点 ⋯，面板还在")
    d._tap_node("bar-hide")
    time.sleep(1)
    check(not d._node("bar-menu"), "键盘没有收起")
    return "›、⋯、表情、收起键盘都照说的做"


def _all_words(layout):
    """the bar's and the expanded page's, none of the list left out between them and none twice"""
    got = _layout_nodes(layout, "cand-")
    at = sorted(int(k.rsplit("-", 1)[1]) for k in got)
    words = [got[f"cand-{i}"].get("text", "") for i in at]
    check(at == list(range(len(at))) and len(set(words)) == len(words), f"候选有漏的或重的：{at} {words}")
    return words


@case("TB-120", mutates="learn", platforms="harmony", needs="harmony:展开候选的键",
      covers="TB-05")
def tb120(d):
    keyboard = d._node("keyboard")["bounds"]
    d.type("shi")
    layout = d.hdc.layout()
    bar = d._bar(layout)
    expand = d._node("expand", layout)
    check(len(bar) >= 5 and expand, f"候选 {[t for t, _ in bar]}，⌄ {bool(expand)}")
    edge = _middle(expand["bounds"])
    check(d._node("preedit", layout) and d._node("keyboard", layout)["bounds"] == keyboard, "打字后键动了，或没有拼音条")
    d._click(*edge)
    time.sleep(0.8)
    layout = d.hdc.layout()
    words = _all_words(layout)
    check(len(words) > len(bar) + 20, f"展开后只有 {len(words)} 个")
    check(_middle(d._node("expand", layout)["bounds"]) == edge, "⌄ 挪了地方")
    word = words[len(bar) + 3]
    d.pick(word)
    check(d.field_text() == word, f"点「{word}」，框里是「{d.field_text()}」")
    layout = d.hdc.layout()
    check(not d._node("page-grid", layout), "点完字，展开页还盖着键盘")
    close = d._node("drop-predictions", layout)
    check(close, "联想没有 ×")
    d._click(*_middle(close["bounds"]))
    time.sleep(0.5)
    check(not d._bar() and d._node("bar-emoji"), "点 × 后栏上还有联想")
    return f"栏上 {len(bar)} 个，展开 {len(words)} 个，点了「{word}」"


@case("TB-121", platforms="harmony", needs="harmony:面板的标题行")
def tb121(d):
    d.press("symbols", after=0.8)
    title, back = d._text("title", "读标题行"), d._node("title-back")
    check(title == "符号" and back, f"标题「{title}」")
    d._click(*_middle(back["bounds"]))
    time.sleep(0.6)
    check(not d._node("title"), "标题行没收起")
    d.type("ni")
    check(d.preedit() == "ni", f"回到字母后拼音「{d.preedit()}」")
    return "标题行「符号」，← 回字母"


@case("TB-122", mutates="learn", platforms="harmony", needs="harmony:横屏")
def tb122(d):
    def opened(how):
        d.type("shi")
        bar = d._bar()
        expand = d._node("expand")
        check(expand, f"{how}：栏上 {len(bar)} 个，没有 ⌄")
        d._click(*_middle(expand["bounds"]))
        time.sleep(0.8)
        words = _all_words(d.hdc.layout())
        # over the keys
        d._click(*_middle(expand["bounds"]))
        time.sleep(0.8)
        return len(bar), words

    upright, all_words = opened("竖屏")
    d.clear()
    d.turn(True)
    try:
        if not d._node("keyboard"):
            d.open_field("text")
            time.sleep(1)
        wide, words = opened("横屏")
        check(wide > upright, f"横屏栏上 {wide} 个，竖屏 {upright} 个")
        n = min(len(words), len(all_words))
        check(n > 40 and words[:n] == all_words[:n], f"横屏 {words[:30]}，竖屏 {all_words[:30]}")
    finally:
        d.turn(False)
    d.clear()
    d.type("shi")
    d.pick(words[2])
    check(d.field_text() == words[2], f"点「{words[2]}」，框里是「{d.field_text()}」")
    return f"栏上竖屏 {upright} 个，横屏 {wide} 个，展开后前 {n} 个一样"


@case("TB-123", base="B0-英文", mutates="learn", platforms="harmony", needs="harmony:联想的 ×")
def tb123(d):
    d.type("hello")
    d.pick("hello")
    d.expect_field("hello ")
    close = d._node("drop-predictions")
    check(close, "联想没有 ×")
    d._click(*_middle(close["bounds"]))
    time.sleep(0.5)
    d.type(",")
    d.expect_field("hello, ", msg="点 × 后打逗号，框里是「{got}」")
    return "hello, "


def _open_more(d):
    if not d._node("more-panel"):
        d.open_bar()
        d._tap_node("bar-more")
        d._await("more-settings", "⋯ 的面板")


def _more_cell(d, key):
    """⋯'s panel open, its cell of key's text ('' where there is none)"""
    _open_more(d)
    return "".join(_texts(d.hdc.layout(), f"more-{key}"))


def _cell_seen(d, key):
    """⋯'s panel open, its cell of key as a finger's owner sees it: 「繁体」亮 or 「繁体」不亮 ('' where there is none).
    The layout has no accessibilityText; lit is the circle drawn behind the icon, whose own shapes are paths"""
    _open_more(d)
    cell = _under(d.hdc.layout(), f"more-{key}")
    if not cell:
        return ""
    lit = any(n.get("attributes", {}).get("type") == "Circle" for n in _nodes(cell))
    return f"「{''.join(t for t in _layout_texts(cell)[1:] if t)}」{'亮' if lit else '不亮'}"


def _in_more(d, key):
    """the middle of ⋯'s cell of key, the panel scrolled to it; one a finger cannot reach fails the case"""
    for turn in range(8):
        layout = d.hdc.layout()
        cell, panel = d._node(f"more-{key}", layout), d._node("more-panel", layout)
        check(panel, "⋯ 的面板没开")
        left, top, right, end = map(int, re.findall(r"-?\d+", panel["bounds"]))
        x, y = _middle(cell["bounds"]) if cell else (0, 0)
        if top < y < end:
            return x, y
        # one wholly out of sight is not in the layout: looked for down to the end, then up
        down = y >= end if cell else turn < 4
        a, b = (end - 40, top + 40) if down else (top + 40, end - 40)
        d.hdc.sh(f"uinput -T -m {(left + right) // 2} {a} {(left + right) // 2} {b} 500")
        time.sleep(1)
    check(False, f"⋯ 里没有 {key}，或滑不到它")


def _nodes(node):
    return [node] + [n for c in node.get("children", []) for n in _nodes(c)]


def _under(layout, id):
    """the layout's node of id with its children, None where there is none"""
    return next((n for n in _nodes(layout) if n.get("attributes", {}).get("id") == id), None)


def _texts(node, id):
    """the texts under the layout's node of id, none where there is none"""
    return [t for t in _layout_texts(_under(node, id) or {}) if t]


def _first(d, typed):
    d.type(typed)
    c = d.cands()
    d.clear()
    return c[0] if c else ""


@case("TB-124", mutates=True, platforms="harmony", needs="harmony:鸿蒙的简繁",
      covers="TB-15")
def tb124(d):
    cell = _cell_seen(d, "trad_simp")
    check(cell == "「繁体」不亮", f"⋯ 里那一格：{cell}")
    d._tap_node("more-trad_simp")
    time.sleep(0.6)
    after = _cell_seen(d, "trad_simp")
    check(after == "「繁体」亮", f"点后那一格：{after}")
    d.shot("kb", "⋯ 里点成繁体")
    d._tap_node("bar-more")
    first = _first(d, "zhongguo")
    check(first == "中國", f"繁体时 zhongguo 的首选「{first}」")
    d.restart("text")
    first2 = _first(d, "zhongguo")
    kept = _cell_seen(d, "trad_simp")
    check(first2 == "中國" and kept == "「繁体」亮", f"重开后首选「{first2}」，那一格：{kept}")
    d._tap_node("more-trad_simp")
    time.sleep(0.6)
    off = _cell_seen(d, "trad_simp")
    d._tap_node("bar-more")
    back = _first(d, "zhongguo")
    check(back == "中国" and off == "「繁体」不亮", f"点回简体后首选「{back}」，那一格：{off}")
    return f"{first} → 重开 {first2} → {back}"


@case("TB-125", mutates=True, platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb125(d):
    d.settings(key_swipes="@1\tfirst-up\nfull/g.up\ttrad_simp")
    # the keys drawn and the engine up before the swipe
    _first(d, "a")
    d.slide("g", 0, -1.5)
    first = _first(d, "zhongguo")
    check(first == "中國", f"上滑后首选「{first}」")
    d.press("lang", after=1)
    english = _more_cell(d, "trad_simp")
    d._tap_node("bar-more")
    d.slide("g", 0, -1.5)
    typed = d.field_text()
    check(english == "" and typed == "", f"英文的 ⋯ 那一格「{english}」，上滑后框里「{typed}」")
    d.press("lang", after=1)
    again = _first(d, "zhongguo")
    check(again == "中國", f"回到拼音后首选「{again}」")
    return f"拼音上滑后「{first}」，英文里没有，回来「{again}」"


def _settings_value(d, key):
    """the app's 设置 page's value of settings-<key>, and back to the field"""
    d._back_home()
    d._open_settings(key)
    d._scroll_to(f"settings-{key}")
    value = "".join(_texts(d.hdc.layout(), f"settings-{key}"))
    d.back_to_field()
    return value


@case("TB-126", mutates=True, platforms="harmony", needs="harmony:鸿蒙的选键盘",
      covers="TB-47")
def tb126(d):
    d.bar("keyboard")
    d._await("keyboard-picker", "选键盘的列表")
    names = _texts(d.hdc.layout(), "keyboard-picker")
    d.shot("kb", "选键盘")
    check({"全键盘", "18 键", "14 键", "九键"} <= set(names), f"列出的是 {names}")
    d._tap_node("keyboard-Keys18")
    time.sleep(1)
    for k in "r3c4 r1c6 r2c4 r2c1 r1c6".split():
        d.press(k)
    c = d.cands()
    check("你好" in c[:5], f"18 键打 nihao 的候选 {c[:5]}")
    d.clear()
    shown = _settings_value(d, "pinyin-keyboard")
    check("18" in shown, f"设置页显示「{shown}」")
    d.choose_keyboard("pinyin", "全键盘")
    d.type("nihao")
    back = d.cands()
    check("你好" in back[:3], f"改回全键盘后 nihao 的候选 {back[:3]}")
    return f"列出 {names}，设置页「{shown}」"


@case("TB-127", mutates=True, platforms="harmony", needs="harmony:鸿蒙的粘贴提示")
def tb127(d):
    d.settings(key_swipes="@1\tfirst-up\nfull/h.up\tpaste")
    harmony_clip(d, "pasted")
    d.slide("h", 0, -1.5)
    time.sleep(1)
    layout = d.hdc.layout()
    said = (d._node("said", layout) or {}).get("text", "")
    # of the same look: the notice is gone in 3 s, and a look takes one or more on a loaded machine
    if (d._node(d.field, layout) or {}).get("text") == "pasted":
        check("没贴上" not in said, f"贴上了还说「{said}」")
        return "贴上了，没有提示"
    check("没贴上" in said, f"没贴上，提示条说「{said}」")
    act = d._node("undo-act", layout)
    check(act, "提示条上没有「打开」")
    d._click(*_middle(act["bounds"]))
    d._await("clipboard", "剪贴板面板")
    return f"没贴上，「{said}」，点打开开了剪贴板"


case("TB-110", platforms="ios", needs="iosunit:TypingHarnessTests 的 testToolbar")(lambda d: None)


@case("TB-301", mutates=True, platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb301(d):
    punct, width = _cell_seen(d, "punctuation"), _cell_seen(d, "full_width")
    check(punct == "「中文标点」亮" and width == "「全角」不亮", f"⋯ 里两格：{punct}、{width}")
    d._click(*_in_more(d, "punctuation"))
    time.sleep(1.2)
    after = _cell_seen(d, "punctuation")
    check(after == "「中文标点」不亮", f"点后那一格：{after}")
    d._tap_node("bar-more")
    d.type(",")
    typed = d.field_text()
    d.restart("text")
    d.type(",")
    kept, cell = d.field_text(), _cell_seen(d, "punctuation")
    check(typed == "," and kept == "," and cell == "「中文标点」不亮", f"英文标点打出「{typed}」，重开后「{kept}」，那一格：{cell}")
    d._tap_node("more-full_width")
    time.sleep(0.6)
    wide = _cell_seen(d, "full_width")
    d._tap_node("bar-more")
    d.type(".")
    dot = d.field_text()
    _more_cell(d, "full_width")
    d._tap_node("more-full_width")
    time.sleep(0.6)
    d._click(*_in_more(d, "punctuation"))
    time.sleep(1.2)
    back = _cell_seen(d, "punctuation"), _cell_seen(d, "full_width")
    check(wide == "「全角」亮" and dot == ",．", f"那一格：{wide}，句号键后框里「{dot}」")
    check(back == ("「中文标点」亮", "「全角」不亮"), f"点回来后两格：{back}")
    return f"「{typed}」→ 重开「{kept}」，全角「{dot}」"


@case("TB-302", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb302(d):
    d.press("numbers", after=1)
    d._keys = None
    d.type("12")
    d._tap_node("side--")
    d.type("3=", after=0.8)
    sums = lambda: ["".join(_texts(layout, id)) for layout in (d.hdc.layout(),) for id in ("bar-sum", "bar-sum-written")]
    shown = sums()
    check(shown == ["9", "12-3=9"], f"栏上是 {shown}，框里「{d.field_text()}」")
    d._tap_node("bar-sum-written")
    time.sleep(0.6)
    got = d.field_text()
    check(got == "12-3=9" and not any(sums()), f"点后框里「{got}」，栏上 {sums()}")
    d.clear()
    d.type("2")
    d._tap_node("side-+")
    d.type("3", after=0.8)
    bare = sums()
    check(bare == ["5", "2+3=5"], f"没打 = 时栏上是 {bare}")
    d._tap_node("bar-sum")
    time.sleep(0.6)
    check(d.field_text() == "5", f"点「5」后框里「{d.field_text()}」")
    d.clear()
    d.type("12")
    d._tap_node("side-+")
    d.type("34")
    d._tap_node("side-+")
    d.type("5", after=0.8)
    # held: the sum is looked for as the finger lifts, whatever the hold left
    for ms in (400, 350, 420, 300):
        d.keep("backspace", ms)
        time.sleep(0.8)
        left = d.field_text()
        if re.fullmatch(r"12\+\d+(\+\d+)?", left) and left != "12+34+5":
            break
        d.clear()
        d.type("12")
        d._tap_node("side-+")
        d.type("34")
        d._tap_node("side-+")
        d.type("5", after=0.8)
    else:
        raise Blocked(f"按住 ⌫ 停不在算式上，框里「{left}」")
    total, held = sum(map(int, left.split("+"))), sums()
    check(held == [str(total), f"{left}={total}"], f"按住 ⌫ 后框里「{left}」，栏上 {held}")
    d.clear()
    d.type("2")
    d._tap_node("side-+")
    d.type("3")
    d._tap_node("side-+")
    d.press("backspace", after=0.8)
    tapped = sums()
    check(tapped == ["5", "2+3=5"], f"2+3+ 点一下 ⌫ 后栏上是 {tapped}")
    d.press("backspace", after=0.8)
    gone = sums()
    check(d.field_text() == "2+" and not any(gone), f"再点一下 ⌫ 后框里「{d.field_text()}」，栏上还是 {gone}")
    return f"栏上 {shown}，点后框里「{got}」；{bare}，点后「5」；按住 ⌫ 剩「{left}」{held}；2+3+ 退一格 {tapped}，再退一格没有结果"


def _bar_button(d, key):
    """the toolbar's button of key tapped, or its cell in ⋯ where the bar has no room for it"""
    if not d._node(f"bar-{key}") and d._node("bar-menu"):
        d._tap_node("bar-menu")
        time.sleep(0.4)
    if d._node(f"bar-{key}"):
        d._tap_node(f"bar-{key}")
        return
    cell = _more_cell(d, key)
    if not cell:
        raise Blocked(f"工具栏和 ⋯ 里都没有 {key}")
    d._tap_node(f"more-{key}")


def _said(d, want, timeout=4):
    end = time.time() + timeout
    while time.time() < end:
        n = d._node("said")
        if n and want in n.get("text", ""):
            return n["text"]
        time.sleep(0.3)
    return (d._node("said") or {}).get("text", "")


@case("TB-311", mutates="settings", platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb311(d):
    # hidden as installed, as Android's
    d.settings(toolbar_buttons="word_hint,cursor_move,clipboard,|,emoji,handwriting,hide")
    chinese = "word_hint" if d._node("bar-word_hint") else _more_cell(d, "word_hint")
    d._tap_node("bar-more")
    d.press("lang", after=1)
    _bar_button(d, "word_hint")
    off = _said(d, "单词提示：关")
    if d._node("more-panel"):
        d._tap_node("bar-more")
    d.type("th", after=1)
    field_off = d.field_text()
    cands_off = d.cands(timeout=1)
    d.clear()
    _bar_button(d, "word_hint")
    on = _said(d, "单词提示：开")
    if d._node("more-panel"):
        d._tap_node("bar-more")
    d.type("th", after=1)
    cands_on = d.cands()
    d.clear()
    d.press("lang", after=1)
    check(chinese == "", f"中文的 ⋯ 里有单词提示：{chinese}")
    check("逐个字母上屏" in off and "单词提示：开" in on, f"提示：{off} / {on}")
    check("th" in field_off and not cands_off, f"关时框里「{field_off}」，栏上 {cands_off}")
    check(any(c.lower().startswith("th") for c in cands_on), f"开时栏上 {cands_on}")
    return f"关：框里 {field_off}；开：{cands_on[:3]}"


@case("TB-312", mutates="settings", platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb312(d):
    d.settings(toolbar_buttons="cursor_move,clipboard,|,emoji,handwriting,hide")
    d.type("nihao")
    d.pick("你好")
    d.expect_field("你好")
    if d._node("drop-predictions"):
        d._tap_node("drop-predictions")
        time.sleep(0.5)
    _bar_button(d, "cursor_move")
    d._await("edit-panel", "文本编辑面板", timeout=5)
    title = (d._node("title") or {}).get("text", "")
    d._tap_node("edit-copy")
    nothing = _said(d, "没有内容可以复制")
    d._tap_node("edit-left")
    d._tap_node("edit-backspace")
    d.expect_field("好", msg="← 再 ⌫ 后框里是「{got}」")
    d._tap_node("edit-select_all")
    time.sleep(0.5)
    d._tap_node("edit-cut")
    cut = _said(d, "已剪切")
    d.expect_field("", msg="全选剪切后框里是「{got}」")
    # the test page has no READ_PASTEBOARD, so the system gives it nothing to paste (xplat.md §8)
    check(d._node("edit-paste"), "面板上没有「粘贴」")
    d._tap_node("title-back")
    time.sleep(0.5)
    check(title == "文本编辑", f"栏上的标题「{title}」")
    check("没有内容可以复制" in nothing and "已剪切" in cut, f"提示：{nothing} / {cut}")
    check(not d._node("edit-panel"), "返回后文本编辑面板还在")
    d.clear()
    return "← ⌫、全选剪切、粘贴都对"


@case("TB-313", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb313(d):
    cell = _cell_seen(d, "habits")
    d._tap_node("more-habits")
    off = _said(d, "已不用我的输入习惯")
    lit = _cell_seen(d, "habits")
    d._tap_node("more-habits")
    on = _said(d, "已恢复用我的输入习惯")
    _more_cell(d, "clear_recent")
    d._tap_node("more-clear_recent")
    d._await("clear-Hour", "清掉最近的三段时间", timeout=5)
    d._tap_node("clear-Hour")
    d._await("clear-confirm", "清掉最近的确认", timeout=5)

    asked = [t for t in _layout_texts(d.hdc.layout()) if "学到的？" in (t or "")]
    d._tap_node("clear-confirm")
    cleared = _said(d, "已清掉")
    check(cell == "「不用我的输入习惯」不亮" and lit == "「恢复我的输入习惯」亮", f"那一格：{cell} → {lit}")
    check("在 ⋯ 里恢复" in off and "已恢复" in on, f"提示：{off} / {on}")
    check(asked == ["清掉最近 1 小时学到的？"] and cleared == "已清掉", f"问：{asked}，提示：{cleared}")
    return f"不用 → 恢复；{asked[0]} → {cleared}"


def _address(d, i):
    return (d._node(f"address-{i}") or {}).get("text", "")


@case("TB-314", base="B0", mutates="learn", platforms="harmony", needs="harmony:鸿蒙的简繁")
def tb314(d):
    d.restart("url")
    url = _address(d, 0)
    d.open_field("email")
    time.sleep(1)
    d.type("a")
    time.sleep(0.6)
    suffix = _address(d, 0)
    d.shot("kb", "邮箱框里打了 a")
    d._tap_node("address-0")
    d.expect_field("a@qq.com", msg="点了后缀后框里是「{got}」")
    # another field started: the one left is learned
    d.open_field("text")
    time.sleep(1)
    d.open_field("email")
    time.sleep(1)
    d.clear()
    d.type("a")
    time.sleep(0.6)
    again = _address(d, 0)
    d.shot("kb", "再回邮箱框打 a")
    check(url == "https://", f"空网址框栏上第一个是「{url}」")
    check(suffix == "@qq.com", f"打了 a 后栏上第一个是「{suffix}」")
    check(again == "a@qq.com", f"再回来打 a 后栏上第一个是「{again}」")
    return f"网址框「{url}」，邮箱「{suffix}」，记住后「{again}」"


case("TB-403", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testPiecesCopied；系统问不问「允许粘贴」真机看")(lambda d: None)
case("TB-444", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 CommonHarness 的 eachToolbarIconHasItsOwnSizeWithinItsSlot；一排的样子手工看")(lambda d: None)
case("TB-445", platforms="ios", needs="iosunit:LooksHarnessTests 的 testEachToolbarIconHasItsOwnSize；一排的样子手工看")(lambda d: None)

case("TB-128", platforms="ios", needs="iosunit:BoardsHarnessTests 的 testChooseKeyboard")(lambda d: None)
case("TB-380", platforms="ios", needs="iosunit:PanelsHarnessTests 的 testPanelsFitLowKeys；样子看截图")(lambda d: None)
case("TB-129", platforms="ios", needs="iosunit:BoardsHarnessTests 的 testToggles")(lambda d: None)
case("TB-346", platforms="ios", needs="manual:iOS 换中英文标点后看逗号键的键面、气泡和长按")(lambda d: None)
case("TB-345", platforms="ios", needs="manual:iOS 复制只带 HTML、RTF 的文字后粘贴；XCUITest 待加")(lambda d: None)
case("TB-130", platforms="ios", needs="iosunit:ToolbarExtrasHarnessTests 的 testTextEditing")(lambda d: None)
case("TB-131", platforms="ios", needs="iosunit:ToolbarExtrasHarnessTests 的 testHabitsButtons")(lambda d: None)
case("TB-132", platforms="ios", needs="iosunit:ToolbarExtrasHarnessTests 的 testHabitsButtons")(lambda d: None)


def _bounds(d, id):
    """the layout's node of id: left, top, right, bottom in px (None where there is none)"""
    n = d._node(id)
    return tuple(int(v) for v in re.findall(r"-?\d+", n["bounds"])[:4]) if n else None


def _docked(d):
    """the keyboard docked and two-handed: the keyboard's own copy of its settings outlives the reset"""
    for id in ("floating-dock", "one-handed-exit"):
        if d._node(id):
            d._tap_node(id)
            time.sleep(1.2)
    d._keys = None


def _style(d, key):
    """⋯'s cell of key tapped (floating, one_handed); the keys placed anew"""
    _more_cell(d, key)
    d._tap_node(f"more-{key}")
    time.sleep(1.2)
    d._keys = None


@case("TB-320", mutates=True, platforms="harmony", needs="harmony:鸿蒙的单手")
def tb320(d):
    _docked(d)
    full = _bounds(d, "keyboard")
    _style(d, "one_handed")
    exit_, move = _bounds(d, "one-handed-exit"), _bounds(d, "one-handed-move")
    check(exit_ and move and move[2] <= full[0] + (full[2] - full[0]) // 4, f"单手：按钮 {move} {exit_}，键盘 {full}")
    # the whole of it at the side, the toolbar too
    keys, more = _bounds(d, "keyboard"), _bounds(d, "bar-more")
    check(keys and keys[0] > full[0] + (full[2] - full[0]) // 10 and more and more[0] >= keys[0],
          f"单手：键 {keys}，⋯ {more}，全宽 {full}")
    d.shot(note="单手：整个键盘在右边")
    d._tap_node("one-handed-move")
    time.sleep(1)
    moved = _bounds(d, "one-handed-move")
    check(moved and moved[0] >= full[0] + (full[2] - full[0]) * 3 // 4, f"换边后按钮在 {moved}")
    d._tap_node("one-handed-exit")
    time.sleep(1)
    check(not d._node("one-handed-exit"), "退出后还有斜箭头")
    _style(d, "one_handed")
    again = _bounds(d, "one-handed-move")
    check(again and again[0] >= full[0] + (full[2] - full[0]) * 3 // 4, f"再开单手，按钮在 {again}（键应在左边）")
    lit = _cell_seen(d, "one_handed")
    d._tap_node("bar-more")
    check(lit == "「单手模式」亮", f"单手时 ⋯ 里那一格：{lit}")
    # last: the words offered after it take the bar's menu key
    d.type("nihao ")
    typed = d.field_text()
    check(typed == "你好", f"单手打 nihao 空格：「{typed}」")
    d._tap_node("one-handed-exit")
    time.sleep(1)
    return f"靠右、换到左、退出、再开在左；「{typed}」"


def _drag(d, a, b, speed=1000):
    # uitest's drag holds first, a drag and drop: a swipe is a finger moved
    d.hdc.sh(f"uitest uiInput swipe {a[0]} {a[1]} {b[0]} {b[1]} {speed}")
    time.sleep(1.2)
    d._keys = None


@case("TB-321", mutates=True, platforms="harmony", needs="harmony:鸿蒙的悬浮键盘")
def tb321(d):
    _docked(d)
    docked = _bounds(d, "keyboard")
    _style(d, "floating")
    strip = _bounds(d, "floating-strip")
    check(strip is not None, "悬浮后没有拖动条")
    width = strip[2] - strip[0]
    check(width < (docked[2] - docked[0]) * 0.9, f"悬浮宽 {width}，停靠时 {docked[2] - docked[0]}")
    lit = _cell_seen(d, "floating")
    one = _more_cell(d, "one_handed")
    d._tap_node("bar-more")
    check(lit == "「悬浮键盘」亮", f"悬浮时 ⋯ 里那一格：{lit}")
    check(one == "", f"悬浮时 ⋯ 里还有「{one}」")
    grip = ((strip[0] + strip[2]) // 2, (strip[1] + strip[3]) // 2)
    _drag(d, grip, (grip[0], grip[1] - 900))
    moved = _bounds(d, "floating-strip")
    check(moved and moved[1] < strip[1] - 600, f"拖动条从 {strip} 到 {moved}")
    d.type("ni ")
    typed = d.field_text()
    check(typed == "你", f"悬浮时打 ni 空格：「{typed}」")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(1)
    d.restart("text")
    again = _bounds(d, "floating-strip")
    check(again and abs(again[1] - moved[1]) < 20 and abs(again[0] - moved[0]) < 20, f"重新弹出在 {again}，收起前 {moved}")
    return f"宽 {width}/{docked[2] - docked[0]}，拖到 {moved}，再弹出 {again}；「{typed}」；⋯{lit}"


@case("TB-322", mutates=True, platforms="harmony", needs="harmony:鸿蒙的悬浮键盘")
def tb322(d):
    _docked(d)
    _style(d, "floating")
    before = _bounds(d, "floating-strip")
    r = _bounds(d, "floating-resize")
    at = ((r[0] + r[2]) // 2, (r[1] + r[3]) // 2)
    _drag(d, at, (max(5, at[0] - 120), at[1] - 400))
    big = _bounds(d, "floating-strip")
    check(big and big[2] - big[0] > before[2] - before[0] and abs(big[2] - before[2]) < 20,
          f"往左上拖：{before} → {big}（右边应不动、变宽）")
    r = _bounds(d, "floating-resize")
    at = ((r[0] + r[2]) // 2, (r[1] + r[3]) // 2)
    _drag(d, at, (at[0] + 900, at[1] + 120))
    small = _bounds(d, "floating-strip")
    check(small and small[2] - small[0] < before[2] - before[0], f"往右下拖：{small}")
    d._tap_node("floating-dock")
    time.sleep(1.2)
    d._keys = None
    docked = _bounds(d, "keyboard")
    check(not d._node("floating-strip") and docked, f"放回底部后：拖动条{'还在' if d._node('floating-strip') else '没了'}")
    _style(d, "floating")
    kept = _bounds(d, "floating-strip")
    check(kept and abs((kept[2] - kept[0]) - (small[2] - small[0])) < 20, f"再悬浮 {kept}，调后 {small}")
    d._tap_node("floating-dock")
    time.sleep(1.2)
    return f"{before} → 大 {big} → 小 {small}；放回再开 {kept}"


def _middle_of(b):
    return ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)


@case("TB-323", mutates=True, platforms="harmony", needs="harmony:鸿蒙的悬浮键盘")
def tb323(d):
    _docked(d)
    docked = _bounds(d, "keyboard")
    _style(d, "floating")
    strip = _bounds(d, "floating-strip")
    _drag(d, _middle_of(strip), (_middle_of(strip)[0], strip[1] - 500))
    up = _bounds(d, "floating-strip")
    d.shot(note="悬浮：圆角、阴影")
    # past its lowest place, the finger on into the zone over the gesture bar: let go there, it docks
    _drag(d, _middle_of(up), (_middle_of(up)[0], docked[3] - 4), speed=600)
    check(not d._node("floating-strip") and not d._node("floating-dock"), f"拖到底松手后还悬浮：{_bounds(d, 'floating-strip')}")
    _style(d, "floating")
    again = _bounds(d, "floating-strip")
    check(again and abs(again[1] - up[1]) < 20, f"再悬浮在 {again}，往下拖之前 {up}")
    _docked(d)
    return f"拖到 {up}，拖到底放回；再悬浮 {again}"


@case("TB-325", mutates=True, platforms="harmony", needs="harmony:鸿蒙的悬浮键盘",
      covers="MN-11")
def tb325(d):
    _docked(d)
    plain = _bounds(d, "keyboard")
    d.settings(floating_handle="Top")
    d.app_page("always_show_floating_handle")
    d.back_to_field()
    d._keys = None
    strip, keys = _bounds(d, "floating-strip"), _bounds(d, "keyboard")
    check(strip and not d._node("floating-dock") and strip[3] <= keys[1], f"停靠时的条 {strip}，键 {keys}")
    check(abs((keys[3] - keys[1]) - (plain[3] - plain[1])) < 6, f"按键区高 {keys[3] - keys[1]}，原来 {plain[3] - plain[1]}")
    d.shot(note="停靠时键盘上面的条")
    # uitest's drag holds before it moves: the grip's long press, the finger dragging on
    grip = _middle_of(strip)
    d.hdc.sh(f"uitest uiInput drag {grip[0]} {grip[1]} {grip[0]} {grip[1] - 600} 600")
    time.sleep(1.5)
    d._keys = None
    floated = _bounds(d, "floating-strip")
    keys = _bounds(d, "keyboard")
    check(d._node("floating-dock") and floated and floated[3] <= keys[1] + 4, f"长按短横后：条 {floated}，键 {keys}")
    check(floated[1] < strip[1] - 300, f"悬浮后跟着手指到 {floated}，条原在 {strip}")
    d._tap_node("floating-dock")
    time.sleep(1.2)
    d.app_page("always_show_floating_handle")
    d.back_to_field()
    d.settings(floating_handle="Bottom")
    d._keys = None
    check(not d._node("floating-strip"), "改回后还有条")
    return f"停靠的条 {strip}，长按拖到 {floated}"


case("TB-324", platforms="harmony", needs="manual:读屏的自定义操作要鸿蒙 26（API 26），模拟器是 API 24；到头振一下要手摸")(lambda d: None)


@case("TB-326", base="B0", mutates=False, platforms="harmony", needs="harmony:UAT 包的网页框页")
def tb326(d):
    import uat
    b = uat.HARMONY_BUNDLE
    seen = {}
    for kind in ("web", "web-email", "web-url"):
        d.hdc.sh(f"hilog -r; aa force-stop {b}; aa start -a EntryAbility -b {b} --ps uat {kind}")
        time.sleep(4)
        web = d._node("uat-web")
        if not web:
            raise Blocked("这个鸿蒙包没有网页框页（要 UAT=1 的包）")
        d._click(*uat._middle(web["bounds"]))
        end = time.time() + 15
        keys = d._key_places()
        while "space" not in keys and time.time() < end:
            time.sleep(0.5)
            keys = d._key_places()
        seen[kind] = keys
    check("at" not in seen["web"] and "domain" not in seen["web"], f"普通网页框：{sorted(seen['web'])}")
    check("at" in seen["web-email"] and "domain" in seen["web-email"], f"邮箱框：{sorted(seen['web-email'])}")
    check("slash" in seen["web-url"] and "domain" in seen["web-url"], f"网址框：{sorted(seen['web-url'])}")
    return "网页的 type=email 出邮箱键盘（@、后缀），type=url 出网址键盘（/、后缀），普通框都没有"


@case("TB-343", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的工具栏按钮页")
def tb343(d):
    def place(key, to):
        d._scroll_to(f"toolbar-{key}")
        d._tap_node(f"toolbar-{key}")
        time.sleep(0.6)
        d._tap_node(f"toolbar-to-{to}")
        time.sleep(0.8)

    d.app_page("toolbar")
    time.sleep(1)
    place("keyboard", "right")
    d.shot("app", "键盘放到右边")
    d.back_to_field()
    d.shot("kb", "键盘放到右边")
    pinned = d._node("bar-keyboard")
    d.app_page("toolbar")
    time.sleep(1)
    place("emoji", "hidden")
    d._scroll_to("toolbar-hidden")
    d._tap_node("toolbar-hidden")
    time.sleep(0.6)
    d._scroll_to("toolbar-emoji")
    hidden = d._node("toolbar-emoji")
    d._tap_node("toolbar-default")
    time.sleep(0.8)
    back = d._node("toolbar-emoji")
    check(pinned is not None, "栏右边没有键盘按钮")
    check(hidden is not None, "已隐藏里没有表情")
    check(back is not None and _middle(back["bounds"])[1] < _middle(d._node("toolbar-line")["bounds"])[1], "恢复默认后表情不在栏上")
    return "键盘放到右边后栏上有它；表情藏起来后在已隐藏里，恢复默认回到栏上"


@case("TB-378", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD)
def tb378(d):
    from PIL import Image
    box = lambda n: tuple(map(int, re.findall(r"-?\d+", n["bounds"])))
    cards = lambda: sorted((box(a), a["text"]) for k, a in _layout_nodes(d.hdc.layout(), "clip-").items() if k[5:].isdigit())
    d.app_page("clipboard")
    for i in range(6):
        d._tap_node("clipboard-add")
        d.fill("clip-text", f"card{i} " + "lorem ipsum dolor " * 5)
        d._tap_node("clip-ok")
    d.back_to_field()
    d.bar("clipboard")
    (x1, top, x2, bottom), panel = cards()[0][0], box(d._node("clipboard"))
    x, y = (x1 + x2) // 2, panel[3] - 100
    # slowly (200 px/s, uitest's least): no fling. Half the first row or more goes out of sight
    d.hdc.sh(f"uitest uiInput swipe {x} {y} {x} {y - (bottom - top) // 2 - 40} 200")
    time.sleep(1.5)
    card, text = cards()[0]
    check(card[1] == panel[1] and card[3] - card[1] < bottom - top - 20, f"没滚到半截：{card}，面板 {panel}")
    d.hdc.sh("snapshot_display -f /data/local/tmp/uat-clip.jpeg >/dev/null")
    with tempfile.TemporaryDirectory() as tmp:
        d.hdc.recv("/data/local/tmp/uat-clip.jpeg", f"{tmp}/clip.jpeg")
        shot = Image.open(f"{tmp}/clip.jpeg").convert("L")
        # the card's left margin, where no text is: in the padding at the top, and well inside
        edge, inside = (shot.getpixel((card[0] + 12, card[1] + dy)) for dy in (9, 60))
    d.shot("kb", "剪贴板滚了半排")
    d.hdc.sh(f"uitest uiInput click {x} {card[1] + 9}")
    d.expect_field(text)
    check(abs(edge - inside) <= 2, f"卡片上沿没画：亮度 {edge}，卡片里是 {inside}")
    return f"上沿画着卡片（亮度 {edge}），点它粘贴的是「{text[:6]}」"


case("TB-371", needs="manual:横屏悬浮键盘在手势、三键导航下各拖到底边一次看停在哪、落点框在哪；落点框不在无障碍树里，脚本读不到；JVM 两条自己设 inset")(lambda d: None)
case("TB-344", platforms="harmony", needs="manual:鸿蒙关着记录剪贴板历史时复制、打开后不补记；脚本待加，判断由 ClipRead.test.ets 断言")(lambda d: None)
case("TB-347", platforms="harmony", needs="manual:鸿蒙；剪贴板搜索快打、删字，结果跟着搜索框里最后那串")(lambda d: None)
case("TB-348", platforms="harmony", needs="manual:鸿蒙栏上的清掉最近按钮")(lambda d: None)
case("TB-349", platforms="harmony", needs="manual:鸿蒙换中英文标点后看逗号键的键面、气泡和长按")(lambda d: None)
case("TB-350", platforms="harmony", needs="manual:鸿蒙在系统设置里关掉读取剪贴板、键盘弹出一次，再打开，其间别的输入法复制的不补记；判断由 ClipRead.test.ets 的 turnedOnElsewhereACopyMadeWhileTheKeyboardWasDownIsNotTakenIn、aCopyOfNoKnownTimeFoundAsItComesOnIsNotTakenIn 和 aCopyOfNoKnownTimeSeenWhileOffIsNotTakenInByTheNextProcess 断言")(lambda d: None)


case("TB-400", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 whatIsCopiedIsNotTypedOver")(lambda d: None)
case("TB-375", needs="manual:没有可展开的按钮时，打着字滑出 ⋯ 面板；展开、收起由 ToolbarPinUatTest 断言")(lambda d: None)
case("TB-401", needs="manual:往回拨系统时钟后复制，从剪贴板编辑页复制标为敏感的字；存法由 ClipboardFavoritesTest、ClipboardEditCopyTest 断言")(lambda d: None)


@case("TB-420", base="B0", mutates=True, platforms="harmony", needs=HARMONY_CLIPBOARD,
      covers="TB-379")
def tb420(d):
    d.app_page("clipboard")
    for text in ("公司", "公园"):
        d._tap_node("clipboard-add")
        d.fill("clip-text", text)
        d._tap_node("clip-ok")
    d.back_to_field()
    d.bar("clipboard")
    d._tap_node("clip-search")
    d._tap_node("clip-key-g")

    def hits():
        time.sleep(0.6)
        got = _layout_nodes(d.hdc.layout(), "clip-hit-")
        return [got[k].get("text", "") for k in sorted(got) if k[9:].isdigit()]

    def held(word):
        i = next((i for i, t in enumerate(hits()) if word in t), None)
        check(i is not None, f"结果里没有「{word}」：{hits()}")
        d.hold_node(f"clip-hit-{i}")
        return d.menu_lines_of("clip-act-")

    def act(menu, line):
        check(line in menu, f"菜单里没有「{line}」：{list(menu)}")
        # read to its end, the menu is scrolled down: a line above is a swipe back
        if not d._node(menu[line]):
            low = _middle(d._node(menu["分享"])["bounds"])
            d.hdc.sh(f"uitest uiInput swipe {low[0]} {low[1] - 300} {low[0]} {low[1]} 1000")
            time.sleep(0.6)
        d._tap_node(menu[line])
    first, menu = hits(), held("公园")
    check(first == ["公园", "公司"], f"打 g 的结果 {first}")
    d.shot("kb", "搜索结果长按的菜单")
    lines = list(menu)
    act(menu, "收藏")
    said = _said(d, "已收藏")
    starred = hits()
    typed = (d._node("clip-search-typed") or {}).get("text")
    menu = held("公园")
    check("取消收藏" in menu and "收藏" not in menu, f"带星的菜单 {list(menu)}")
    act(menu, "取消收藏")
    d.undone()
    undone = hits()
    act(held("公司"), "删除")
    d.undone()
    both = hits()
    act(held("公司"), "删除")
    left = hits()
    act(held("公园"), "删除")
    kept = hits()
    menu = held("公园")
    check("删除" not in menu, f"最近里删掉、只剩收藏的那份还有删除：{list(menu)}")
    act(menu, "切词")
    d._await("clip-piece-0", "切词", 5)
    d._tap_node("clip-split-back")
    back = (d._node("clip-search-typed") or {}).get("text")
    d._tap_node("clip-back")
    check(d.field_text() == "", f"长按、菜单往框里打了「{d.field_text()}」")
    check(set(lines) >= {"收藏", "切词", "编辑", "存为快速输入", "分享", "删除"}, f"菜单 {lines}")
    check(said == "已收藏" and typed == "g", f"收藏后提示「{said}」，搜索的是「{typed}」")
    check(starred == ["★ 公园", "公司"] and undone == starred, f"收藏后 {starred}，取消再撤销后 {undone}")
    check(both == starred and left == ["★ 公园"] and kept == ["★ 公园"], f"删除再撤销后 {both}，删掉公司后 {left}，再删公园后 {kept}")
    check(back == "g", f"切词返回后不是原来的搜索：{back}")
    return f"菜单 {lines}；{first} → {starred} → {kept}"


@case("TB-421", base="B0", platforms="harmony", needs="harmony:鸿蒙的工具栏",
      covers="TB-04")
def tb421(d):
    d._come_up()
    d._tap_node("bar-hide")
    time.sleep(1)
    gone = d._node("keyboard") is None
    d.shot("full", "点 ⌄ 后")
    d.open_field("text")
    time.sleep(1.5)
    check(gone, "点 ⌄ 后键盘还在")
    check(d._node("keyboard"), "再点框，键盘没出来")
    return "点 ⌄ 收起，再点框又出来"


def _menu_line(d, line, after=0.6):
    """a line of the menu up, in a window of its own: not the tab or the card of the same words"""
    under = {n.b for n in d.screen().ime() if n.text == line and n.b[1] < BAR_BOTTOM}
    pick = next((n for n in d.screen().nodes if n.text == line and n.b not in under), None)
    check(pick, f"菜单里没有「{line}」：{d.screen().texts('all')[-14:]}")
    d.tap(pick.c, after)


def _said_now(d, text):
    check(d.screen().find(text=text, where="all"), f"没有提示「{text}」：{d.screen().texts('all')[-14:]}")
    time.sleep(3.5)


def _clip_menu(d, text, *lines):
    item = clip_item(d, text)
    check(item, f"面板里没有「{text}」：{[n.text for n in clip_items(d)][:6]}")
    d.hold(item.c, 800)
    time.sleep(0.6)
    for line in lines[:-1]:
        _menu_line(d, line)
    _menu_line(d, lines[-1], after=0.3)


def _clip_favorites(d):
    clip_panel(d)
    tab = next((n for n in d.screen().ime() if n.text == "收藏" and n.b[1] < BAR_BOTTOM), None)
    check(tab, "栏上没有「收藏」标签")
    d.tap(tab.c, 0.8)


def _folder_row(d):
    """收藏's row, left to right"""
    chips = [n for n in d.screen().ime() if n.desc.startswith("筛选：") or n.desc == "新建分类"]
    return [n.text for n in sorted(chips, key=lambda n: n.b[0])]


def _chip(d, name):
    n = next((n for n in d.screen().ime() if n.desc == f"筛选：{name}"), None)
    check(n, f"那一行没有「{name}」：{_folder_row(d)}")
    return n


def _name_folder(d, letters, word):
    """in the window that names a folder: [letters] typed, [word] picked, 确定"""
    d._keys = None
    d.type(letters)
    d.pick(word)
    d.shot("full", f"给分类取名「{word}」的小窗口")
    ok = next((n for n in d.screen().app() if n.text in ("确定", "OK")), None)
    check(ok, f"小窗口里没有「确定」：{d.screen().texts()[:8]}")
    d.tap(ok.c, 1.2)
    d._keys = None


def _two_filed(d):
    """收藏 with 工作 (公园 in it) and 家 (散步 in it), the folders made at the keyboard"""
    for w in ("公园", "散步"):
        copy_word(d, w)
    for w, letters, folder in (("公园", "gongzuo", "工作"), ("散步", "jia", "家")):
        d.open_page("text")
        clip_panel(d)
        _clip_menu(d, w, "收藏到… ▸", "新建分类")
        time.sleep(1.5)
        _name_folder(d, letters, folder)
    d.open_page("text")


@case("TB-435", mutates=True, visual=True)
def tb435(d):
    _two_filed(d)
    clip_panel(d)
    _clip_menu(d, "公园", "收藏到… ▸", "家")
    _said_now(d, "已移到「家」")
    _clip_menu(d, "公园", "收藏到… ▸", "工作")
    time.sleep(3.5)
    back_to_keys(d)
    _clip_favorites(d)
    row = _folder_row(d)
    d.shot("kb", "收藏上面一行：全部 工作 家 ＋")
    check(row == ["全部", "工作", "家", "＋"], f"那一行 {row}")
    both = [n.text for n in clip_items(d)]
    d.tap(_chip(d, "工作").c, 0.8)
    d.shot("kb", "点了工作，只剩公园")
    check(clip_item(d, "公园") and not clip_item(d, "散步"), f"工作里 {[n.text for n in clip_items(d)]}")
    check(_folder_row(d) == row, f"点分类后那一行成了 {_folder_row(d)}")
    d.tap(_chip(d, "家").c, 0.8)
    item = clip_item(d, "散步")
    check(item and not clip_item(d, "公园"), f"家里 {[n.text for n in clip_items(d)]}")
    d.tap(item.c, 0.8)
    t = d.field_text(d.screen())
    check(t == "散步", f"框里「{t}」")
    _clip_favorites(d)
    check(clip_item(d, "公园") and clip_item(d, "散步"), f"再打开不是全部：{[n.text for n in clip_items(d)]}")
    return f"{row}；全部 {both}，工作只有公园，家只有散步，粘贴「{t}」，再打开回到全部"


@case("TB-436", mutates=True, visual=True)
def tb436(d):
    copy_word(d, "公园")
    copy_word(d, "散步")
    d.open_page("text")
    clip_panel(d)
    _clip_menu(d, "公园", "收藏")
    _said_now(d, "已收藏")
    back_to_keys(d)
    _clip_favorites(d)
    check(_folder_row(d) == ["全部", "＋"], f"没有分类时那一行 {_folder_row(d)}")
    back_to_keys(d)
    copy_word(d, "天气")
    d.open_page("text")
    clip_panel(d)
    _clip_menu(d, "散步", "收藏到… ▸", "新建分类")
    time.sleep(1.5)
    _name_folder(d, "gongzuo", "工作")
    d.open_page("text")
    _clip_favorites(d)
    check(_folder_row(d) == ["全部", "工作", "＋"], f"新建后那一行 {_folder_row(d)}")
    d.tap(_chip(d, "工作").c, 0.8)
    check(clip_item(d, "散步") and not clip_item(d, "公园"), f"工作里 {[n.text for n in clip_items(d)]}")
    ime(d, desc="新建分类", after=1.5)
    _name_folder(d, "gongzuo", "工作")
    s = d.screen()
    d.shot("full", "重名：说已经有这个分类了")
    check(any(n.cls.endswith("EditText") for n in s.app()), "重名时小窗口关了")
    cancel = next((n for n in s.app() if n.text in ("取消", "Cancel")), None)
    check(cancel, f"小窗口里没有「取消」：{s.texts()[:8]}")
    d.tap(cancel.c, 1.2)
    d.open_page("text")
    _clip_favorites(d)
    row = _folder_row(d)
    check(row == ["全部", "工作", "＋"], f"取消后那一行 {row}")
    return f"一点就收藏、没有分类时那一行是全部和 ＋；新建并收藏进「工作」；重名没建，取消后 {row}"


@case("TB-455", mutates=True, visual=True)
def tb455(d):
    copy_word(d, "公园")
    d.open_page("text")
    _clip_favorites(d)
    row = _folder_row(d)
    d.shot("kb", "一条收藏都没有：全部 ＋，下面是还没有收藏")
    check(row == ["全部", "＋"], f"没有收藏时那一行 {row}")
    plus = next(n.b for n in d.screen().ime() if n.desc == "新建分类")
    ime(d, desc="新建分类", after=1.5)
    _name_folder(d, "gongzuo", "工作")
    d.open_page("text")
    clip_panel(d)
    ime(d, text="最近", after=0.8)
    _clip_menu(d, "公园", "收藏到… ▸", "工作")
    _said_now(d, "已收藏到「工作」")
    back_to_keys(d)
    _clip_favorites(d)
    row = _folder_row(d)
    d.shot("kb", "先建的分类里放进了一条")
    check(row == ["全部", "工作", "＋"], f"建好后那一行 {row}")
    now = next(n.b for n in d.screen().ime() if n.desc == "新建分类")
    check(now == plus, f"＋ 挪了：{plus} → {now}")
    d.tap(_chip(d, "工作").c, 0.8)
    check(clip_item(d, "公园"), f"工作里 {[n.text for n in clip_items(d)]}")
    return f"没有收藏时先建了「工作」，再放进一条，{row}，＋ 没动"


@case("TB-438", mutates=True, visual=True)
def tb438(d):
    _two_filed(d)
    _clip_favorites(d)

    def folder(name, line):
        d.hold(_chip(d, name).c, 800)
        time.sleep(0.6)
        lines = [n.text for n in d.screen().nodes if n.text in ("改名", "左移", "右移", "删除分类")]
        if line == "左移":
            d.shot("full", f"长按「{name}」的菜单")
        _menu_line(d, line, after=0.3)
        return lines

    first = folder("工作", "右移")
    time.sleep(0.6)
    check(_folder_row(d) == ["全部", "家", "工作", "＋"], f"右移后 {_folder_row(d)}")
    last = folder("工作", "左移")
    time.sleep(0.6)
    check(first == ["改名", "右移", "删除分类"] and last == ["改名", "左移", "删除分类"], f"最左 {first}，最右 {last}")
    d.tap(_chip(d, "工作").c, 0.8)
    folder("工作", "删除分类")
    s = d.screen()
    said = s.find(text="已删除分类「工作」，内容还在收藏里", where="all")
    undo = s.find(text="撤销", where="all")
    check(said and undo, f"删除后没有提示和撤销：{s.texts('all')[-14:]}")
    d.tap(undo.c, 0.8)
    back = _folder_row(d)
    check(back == ["全部", "工作", "家", "＋"], f"撤销后 {back}")
    d.tap(_chip(d, "工作").c, 0.8)
    check(clip_item(d, "公园"), "撤销后工作里没有公园")
    folder("工作", "改名")
    time.sleep(1.5)
    box = next((n for n in d.screen().app() if n.cls.endswith("EditText")), None)
    check(box and box.text == "工作", f"改名的小窗口里是「{box and box.text}」")
    _name_folder(d, "gongyuan", "公园")
    d.open_page("text")
    _clip_favorites(d)
    row = _folder_row(d)
    check(row == ["全部", "工作公园", "家", "＋"], f"改名后 {row}")
    folder("家", "删除分类")
    time.sleep(3.5)
    check(clip_item(d, "散步") and clip_item(d, "公园"), f"删了分类内容不全：{[n.text for n in clip_items(d)]}")
    return f"最左 {first}，最右 {last}；删除再撤销后 {back}，里面的都在；改名后 {row}；删了家，两条都还在"


case("TB-439", needs="jvm,iosunit,harmonyunit,manual:ClipFoldersUatTest 的 manyFoldersOnAPhoneUpright、manyFoldersOnItsSide、manyFoldersOneHanded、"
     "manyFoldersOnTheSmallestFloating、manyFoldersInTheLargestFont、manyFoldersInADarkTheme、anEmptyFolderOnItsSide、anEmptyFolderOnTheSmallestFloating、"
     "anEmptyFolderInTheLargestFont；左右分开和两条 10 万字的手工看")(lambda d: None)
case("TB-440", needs="jvm,iosunit,harmonyunit,manual:ClipFoldersUatTest 的 aSensitiveOneStaysDottedAndAllOfItIsRead、"
     "ClipboardSearchUatTest 的 aResultMovesItsFavouriteAndTheSearchStays；TalkBack 走一遍手工做")(lambda d: None)
case("TB-434", needs="manual:上千条和很长的条目、各种键盘大小、大字体、升级后的旧条目，手工看；字体、单手、悬浮、左右分开时的样子在 JVM 上看过")(lambda d: None)
case("TB-446", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 PanelsHarness 的 theThemesLooksComeAgainAsTheWindowTurns；一排的样子手工看")(lambda d: None)
case("TB-447", platforms="ios", needs="iosunit:LooksHarnessTests 的 testTheThemesStylesReachTheBarAndThePanels；一排的样子手工看")(lambda d: None)
case("TB-480", platforms="ios", needs="iosunit:BarUatHarnessTests 的 testALongCandidateIsCutButTheFirst、testEnglishHasThreeEqualPlaces")(lambda d: None)
case("TB-481", platforms="ios", needs="iosunit:BarUatHarnessTests 的 testALongCodeFollowsTheCursorAndIsDragged")(lambda d: None)
case("TB-482", platforms="harmony,ios", needs="iosunit,harmonyunit,manual:BarUatHarnessTests 的 testWhatNoFontDrawsIsNoCandidate；鸿蒙 harness 的 TypingHarness 的 whatNoFontDrawsIsNoCandidate；老系统的真机上看一眼")(lambda d: None)
case("TB-483", platforms="ios", needs="iosunit:OrderNoticeHarnessTests 的 testHowLongANoticeStays")(lambda d: None)
case("TB-488", platforms="ios", needs="iosunit,ios:ios/tools/sim-test.sh 的 PanelsUITests 里名字带 AreScrolledBy、IsScrolledBy 的五个")(lambda d: None)
case("TB-441", platforms="ios", needs="iosunit,ios:ios/tools/sim-test.sh 的 testClipFoldersInTheApp；键盘上的在 PanelsHarnessTests 的 testAFolderHeldIsMovedAndDeleted")(lambda d: None)
case("TB-487", platforms="harmony,ios",
     needs="harmonyunit,ios,manual:鸿蒙 harness 的 TypingHarness 的 everyCellOfMoreIsReachedHoweverLowTheKeys；ios/tools/sim-test.sh 的 testTheMorePanelIsScrolledByAFingerOnAButton；悬浮手工看")(lambda d: None)
case("TB-484", platforms="harmony", needs="harmonyunit:KeyboardActs 的 editMenuWithNoKeyOpensThePage")(lambda d: None)
case("TB-485", platforms="ios", needs="iosunit:ToolbarExtrasHarnessTests 的 testTheToolbarIsUsedWhileANoticeIsSaid、testANoticesOwnTapsOverTheToolbar")(lambda d: None)
case("TB-470", platforms="ios", needs="iosunit:PanelsHarnessTests 的 testAClipIsSavedAsAQuickPhrase")(lambda d: None)
case("TB-471", platforms="ios", needs="iosunit:PanelsHarnessTests 的 testTheEditPanelOpensTheClipboard")(lambda d: None)
case("TB-486", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testClipboardShare；分享到别的 App 在真机上手工看")(lambda d: None)


@case("TB-460", base="B0", mutates=True, platforms="harmony")
def tb460(d):
    d.settings(toolbar_buttons="cursor_move,clipboard,|,key_settings,emoji,handwriting,hide")
    d.shot("kb", "栏上的「按键设置」")
    d._tap_node("bar-key_settings")
    time.sleep(1.5)
    check(d._node("settings-key-swipes"), "没打开设置的「按键」页")
    d.shot("full", "设置 → 按键")
    d.restart("text")
    return "打开了 设置 → 按键"


@case("TB-461", base="B0", platforms="harmony")
def tb461(d):
    d.bar("cursor_move")
    d.shot("kb", "编辑面板")
    d._tap_node("edit-clipboard")
    check(d._node("clip-search"), "没打开剪贴板面板")
    d._tap_node("title-back") if d._node("title-back") else d._tap_node("clip-back")
    check(not d._node("edit-clipboard"), "返回后还是编辑面板")
    return "编辑面板换成了剪贴板"


@case("TB-462", base="B0", platforms="harmony")
def tb462(d):
    left, top, right, bottom = _bounds(d, "bar-hide")
    x, y, high = (left + right) // 2, (top + bottom) // 2, bottom - top
    # 200 ms, less than 长按延迟: where the emulator holds a touch's events back, a slower one opens the button's menu
    d.hdc.sh(f"uinput -T -m {x} {y} {x - 3 * high} {y} 200")
    time.sleep(1)
    check(d._node("bar-hide") or d._node("bar-back"), "横着划，键盘收起了")
    if not d._node("bar-hide"):
        raise Blocked("横划后栏上没有 ⌄")
    d.hdc.sh(f"uinput -T -m {x} {y} {x} {y + 2 * high} 200")
    time.sleep(1.5)
    check(not d._node("bar-hide"), "往下滑，键盘没收起")
    return "往下滑收起，横划不收"


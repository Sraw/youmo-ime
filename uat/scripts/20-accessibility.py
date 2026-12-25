"""uat/20-accessibility.md. The .md is the source of truth; each function follows its case's
前提/操作/预期. A key touched under TalkBack should get the screen reader's focus; on the emulator neither `input tap` (it bypasses
touch exploration: the key is typed) nor sendevent on the virtio touchscreen (no node, the app's
own neither, ever gets the focus) explores, so the script checks the nodes (words, boxes) and the
touch is done by hand (see the .md)."""
import re
import time

from uat import PKG, Blocked, case, check, script


def area(s):
    """the box below the bar that holds the keys or the panel"""
    w = s.find(rid="input_window", where="ime")
    if not w:
        raise Blocked("键盘没弹出")
    return w.b


def zero(n):
    return (n.b[2] - n.b[0]) * (n.b[3] - n.b[1]) <= 0


def inside(n, box):
    return n.b[0] >= box[0] - 1 and n.b[1] >= box[1] - 1 and n.b[2] <= box[2] + 1 and n.b[3] <= box[3] + 1


def keys(s, box):
    """the touchable nodes over box (keys, cells), with their words (the app's: a candidate's menu
    is a popup outside the keyboard's window): those reaching out of it and empty ones too, so that
    explore can tell them (a node merely touching box's edge is a neighbour's, not one of these)"""
    def over(n):
        if zero(n):
            return box[0] <= n.b[0] <= box[2] and box[1] <= n.b[1] <= box[3]
        return min(n.b[2], box[2]) - max(n.b[0], box[0]) > 0 and min(n.b[3], box[3]) - max(n.b[1], box[1]) > 0
    return [n for n in s.nodes if n.pkg == PKG and n.clickable and over(n)]


def words(n):
    return n.desc or n.text or " ".join(m.text for m in n.walk() if m.text)


def overlaps(ns):
    out = []
    for i, a in enumerate(ns):
        for b in ns[i + 1:]:
            if min(a.b[2], b.b[2]) - max(a.b[0], b.b[0]) > 2 and min(a.b[3], b.b[3]) - max(a.b[1], b.b[1]) > 2:
                out.append(f"{words(a)}{a.b}×{words(b)}{b.b}")
    return out


def explore(d, box=None, skip=lambda n: False, want=None, least=4):
    """every node in box: words, boxes inside box, none overlapping"""
    s = d.screen()
    box = box or area(s)
    ns = [n for n in keys(s, box) if not skip(n)]
    check(len(ns) >= least, f"只找到 {len(ns)} 个键")
    empty = [f"{words(n)}{n.b}" for n in ns if zero(n)]
    check(not empty, f"零面积的框：{empty[:3]}")
    out = [f"{words(n)}{n.b}" for n in ns if not inside(n, box)]
    check(not out, f"框出了 {box}：{out[:3]}")
    silent = [n.b for n in ns if not words(n).strip()]
    check(not silent, f"没话可读的键：{silent}")
    bad = overlaps(ns)
    check(not bad, f"框重叠：{bad[:3]}")
    said = {words(n) for n in ns}
    for w in want or ():
        check(w in said, f"没有读「{w}」的键：{sorted(said)[:12]}")
    return f"{len(ns)} 个键，读的、框都对（摸键时的读屏焦点手动看）"


@case("AX-01", base="B0")
def ax01(d):
    return explore(d, want=["q，1", "空格，拼音", "退格"])


@case("AX-02", base="B0-14键")
def ax02(d):
    return explore(d, want=["Q W，1", "分词"])


@case("AX-03", base="B0-18键")
def ax03(d):
    return explore(d)


@case("AX-04", base="B0-九键")
def ax04(d):
    return explore(d, want=["ABC，2"])


@case("AX-05", base="B0-注音全键盘")
def ax05(d):
    return explore(d)


@case("AX-06", base="B0-注音九键")
def ax06(d):
    return explore(d)


@case("AX-07", base="B0-五笔")
def ax07(d):
    return explore(d)


def emoji_panel(d):
    s = d.screen()
    e = s.find(desc="表情", where="ime")
    if not e:
        raise Blocked("工具栏上没有表情")
    d.tap(e.c, 1.2)


@case("AX-09", base="B0", mutates=True)
def ax09(d):
    emoji_panel(d)
    return explore(d, want=["😀", "空格"])


@case("AX-10", base="B0", mutates=True)
def ax10(d):
    emoji_panel(d)
    k = d.screen().find(text=":-)", where="ime")
    if not k:
        raise Blocked("表情面板底行没有「:-)」")
    d.tap(k.c, 1.2)
    return explore(d, want=[":D", "空格"])


@case("AX-11", base="B0", mutates=True)
def ax11(d):
    d.press("符", after=1.2)
    return explore(d, want=["，"])


@case("AX-12", base="B0", mutates=True)
def ax12(d):
    d.type("nihao")
    d.cands()
    s = d.screen()
    c = s.find(text="你好", where="ime")
    if not c:
        raise Blocked(f"候选里没有「你好」：{d.candidates(s)[:6]}")
    before = {n.b for n in s.ime() if n.clickable}
    d.hold(c.c, 900)
    time.sleep(0.8)
    s = d.screen()
    menu = [n for n in s.nodes if n.pkg == PKG and n.clickable and n.b not in before and (n.text or n.desc)]
    check(len(menu) >= 2, f"长按后的菜单只有 {[words(n) for n in menu]}")
    # the screen (B0: portrait), not a box made of the menu's own nodes, which every one is inside
    w, h = map(int, d.sh("wm size").strip().splitlines()[-1].split()[-1].split("x"))
    box = (0, 0, w, h)
    return explore(d, box=box, skip=lambda n: n.b in before, want=["屏蔽"], least=2)


case("AX-17", needs="jvm:RareCharsPageUatTest.thePageHoldsBackAndLetsThrough、RareCharsTouchTest.aLongPressWithNoFingerIsNoDrag、"
              "RareCharsTouchTest.newLettersAreAtTheirTop")(lambda d: None)


case("AX-15", needs="manual:TalkBack 读框里的拼音（设计页 M16）：手工听")(lambda d: None)
case("AX-16", needs="manual:TalkBack 摸读音行、字行、返回行、上屏和复制，展开后焦点落在哪（JVM：CandidateMenuUatTest.talkBackReadsTheLineTheRowsAndTheWayBackAndIsTakenToWhatOpened 只断言节点和焦点调用）")(lambda d: None)

case("AX-18", needs="jvm:HandwritingUatTest.theCandidateBarsButtonIsLitWhileHandwritingIsOnAndTurnsItOff、"
              "ToolButtonNodeTest.aButtonNamedForItsStateIsNoCheckableNode")(lambda d: None)
case("AX-19", needs="manual:TalkBack 读竖屏、横屏键盘样式两项，单手、悬浮按当时的方向读开关，斜箭头读「退出单手模式」，双击单手后焦点在单手按钮上：真机手工听")(lambda d: None)


case("AX-21", needs="jvm:GroupCardTest.a card read body then strip, the next card after this strip、"
               "ChoiceCardTest.the body is one node read as a radio button named by the keyboard、"
               "FoldCardTest.the title row is one button saying the summary and whether it is open、"
               "RareCharsCardsUatTest.theCardsAndTheLettersAreReadOut")(lambda d: None)


@case("AX-23", base="B0-九键", mutates=True)
def ax23(d):
    # what TalkBack is offered, read off the tree: the words and the actions (TalkBack itself: by ear on a phone)
    p = script("04-panels")
    d.open_page("text")
    items = p.column(d)
    said = [t for t, _ in items]
    check(said and all(said), f"九键左列的项读不出：{said}")
    first, q = items[0][1], p.item_of(d, "？", "?")
    check("移到最前" not in first.actions and {"删除这一项", "编辑这一列"} <= set(first.actions), f"第一项的动作 {first.actions}")
    check({"删除这一项", "移到最前", "编辑这一列"} <= set(q.actions), f"? 的动作 {q.actions}")
    return f"九键左列读 {said}；第一项动作 {first.actions}，? 的 {q.actions}；动作的执行在 JVM（ScrollColumnMenuTest.talkBackDoesTheMenusThreeThings）"


@case("AX-24", base="B0")
def ax24(d):
    p = script("04-panels")
    d.open_page("text")
    p.numbers(d)
    was = p.lock_node(d)
    p.hold_back(d)
    check(p.board(d) == "数字", f"长按返回后不是数字键盘：{p.board(d)}")
    now = p.lock_node(d)
    p.hold_back(d)
    # the Dumper reads the state through the framework's API 30 field: below it androidx keeps it in the node's extras, unread here
    locked = "已锁定" if int(d.sh("getprop ro.build.version.sdk").strip() or 0) >= 30 else ""
    check((was.desc, was.hold, was.state) == ("返回", "锁定", ""), f"返回读「{was.desc}」，长按读「{was.hold}」，状态「{was.state}」")
    check((now.desc, now.hold, now.state) == ("返回", "解锁", locked), f"长按后返回读「{now.desc}」，长按读「{now.hold}」，状态「{now.state}」")
    p.key(d, "symbols", after=1.0)
    s = d.screen()
    panel = next((n.desc for n in s.ime() if n.desc in ("选完符号后停留", "选完符号后返回")), None)
    check(panel == "选完符号后停留", f"符号面板的锁读「{panel}」")
    return f"返回的长按「{was.hold}」→「{now.hold}」，状态「{was.state}」→「{now.state}」，符号面板的锁「{panel}」"


def over_the_keys(d, r):
    """the nodes of the board shown, each on the key the keyboard drew (its touches' area, logged: a's and l's reach
    the edge)"""
    keys, places = r.keys(), d._key_places()
    off = {k: (r.at(a), places.get(k)) for k, a in keys.items()
           if k not in places or abs(r.at(a)[0] - places[k][0]) > 40 or abs(r.at(a)[1] - places[k][1]) > 3}
    check(keys and set(keys) == set(places) and not off, f"节点 {len(keys)} 个，画的键 {len(places)} 个，不在键上的 {off}")
    return {k: a["text"] for k, a in keys.items()}


@case("AX-26", base="B0", mutates=True)
def ax26(d):
    from uat import swipe_settings
    swipe_settings(d, key_swipes="@1\tfirst-up\nfull/q.up\tswipe_select\nfull/a.down\tvtext:早上好\n"
                                 "full/a.down.label\t${fullhour}:${minute}")
    q, a = d.key_node("q"), d.key_node("a")
    if not q or not a:
        raise Blocked("节点树里找不到 q 或 a 键")
    check(not any("滑选" in x for x in q.actions), f"q 的动作 {q.actions}")
    down = [x for x in a.actions if x.startswith("下滑")]
    check(down and re.search(r"\d{1,2}:\d{2}", down[0]) and "$" not in down[0], f"a 的动作 {a.actions}")
    return f"q 的动作 {q.actions}；a 的 {down}（选动作、听读屏手工做）"


@case("AX-25", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的屏幕朗读")
def ax25(d):
    from harmony_reader import Reader
    check(not Reader(d).keys(), "没开朗读也有节点")
    with Reader(d) as r:
        d.hdc.sh("aa start -a EntryAbility -b io.github.sraw.youmo")
        time.sleep(4)
        for _ in range(4):
            if r.node("keyboard"):
                break
            r.twice(r.node("try-lines"))
        said = over_the_keys(d, r)
        check(len(said) == 35 and all(said.values()), f"{len(said)} 个键有节点：{said}")
        words = [said[k] for k in ("q", "shift", "backspace", "space", "lang", "enter")]
        check(words == ["q，1", "大小写", "退格", "空格，拼音", "切换语言", "回车"], f"读 {words}")
        n = r.keys()["n"]
        # the code row is drawn over the app only while something is typed
        code = lambda: (r.node("preedit") or {}).get("text", "")
        r.touch(n)
        check(code() == "", "只摸不双击也打了字")
        r.twice(n)
        check(code() == "n", f"双击 n 后码行「{code()}」")
        first, second = r.node("cand-0"), r.node("cand-1")
        r.twice(first, 1500)
        menu = [a["text"] for a in r.nodes() if a.get("id", "").startswith("menu-") and a.get("text")]
        check(menu and not r.keys(), f"双击按住候选：菜单 {menu}，键盘的节点 {len(r.keys())} 个")
        # outside the card, 75% of the width
        left, top, right, bottom = map(int, re.findall(r"-?\d+", r.node("menu-out")["bounds"]))
        r.twice({"bounds": f"[{left},{(top + bottom) // 2}][{left + (right - left) // 20},{bottom}]"})
        check(r.comes(lambda: not r.node("menu-out")), "双击菜单外面没关掉菜单")
        r.twice(second, 1500)
        # a line's number is its act's, not its place
        r.twice(next(a for a in r.nodes() if a.get("id", "").startswith("menu-") and a.get("text") == "屏蔽"))
        nodes = r.nodes()
        lines = {a["text"]: a for a in nodes if a.get("id", "").startswith("menu-") and a.get("text")}
        can = {a["bounds"]: a["enabled"] for a in nodes if a.get("type") == "ListItem"}
        can = {t[:2]: can.get(a["bounds"]) for t, a in lines.items()}
        check(can == {"以后": "false", "取消": "true", "确定": "true"}, f"屏蔽的第二步能不能点：{can}")
        r.twice(lines["确定屏蔽"])
        time.sleep(4)
        notice, undo = r.node("said"), r.node("undo-act")
        check(notice and undo and r.heard()[-1:] == [notice["text"]], f"屏蔽后的提示 {notice}，读了 {r.heard()[-1:]}")
        r.twice(undo)
        check(second["text"] in d.cands(), f"双击撤销后「{second['text']}」没回来")
        r.twice(r.node("expand"))
        r.comes(lambda: len(r.keys()) < 20)
        # kept in the keyboard's own preferences, which the reset does not reach
        tones = next((a for a in r.keys().values() if a["text"].startswith("按声调筛选")), None)
        if tones:
            r.twice(tones)
        side = [a["text"] for a in r.keys().values()]
        check(side == ["上一页候选词", "更多候选词", "退格", "回车", "只列单字：关", "按笔画筛选，点按改按声调", "横", "竖", "撇", "点", "折",
                       "清空声调和笔画"], f"展开后旁边和底下的键读 {side}")
        r.twice(r.node("expand"))
        r.comes(lambda: len(r.keys()) > 20)
        r.twice(r.node("cand-0"))
        field = r.node("try-lines")["text"]
        check(field == first["text"], f"双击候选后框里「{field}」")
        r.twice(r.keys()["shift"])
        shift = r.keys()["shift"]["text"]
        check(shift == "大小写，仅下一个字母大写", f"Shift 读「{shift}」")
        r.twice(r.keys()["q"], 1500)
        field = r.node("try-lines")["text"]
        check(field == first["text"] + "1", f"双击按住 q 后框里「{field}」")
        q = r.keys()["q"]
        slid = r.slide(q, 132, 0, 6)
        field = r.node("try-lines")["text"]
        check(len(slid) == 2 and slid[0] == "1" and field.endswith(slid[1]), f"按住 q 滑到旁边：读了 {slid}，框里「{field}」")
        away = r.slide(q, 0, 500, 12)
        check(away == ["1", "取消"] and r.node("try-lines")["text"] == field, f"按住 q 滑开：读了 {away}")
        r.twice(r.keys()["lang"])
        check(r.heard()[-1] == "英文" and over_the_keys(d, r)["space"] == "空格，英文", f"切换后读了 {r.heard()[-1]}")
        for board in ("numbers", "symbols"):
            r.twice(r.keys()[board])
            back = lambda: [a for a in r.keys().values() if a["text"] == "返回"]
            check(r.comes(back), f"双击 {board} 没换过去")
            said = over_the_keys(d, r)
            check(all(said.values()) and not [w for w in said.values() if "a11y" in w], f"{board} 的键读 {said}")
            r.twice(back()[0])
            r.comes(lambda: "symbols" in r.keys())
        check(len(r.keys()) == 35, f"返回后 {len(r.keys())} 个节点")
    check(r.node("keyboard") and r.comes(lambda: not r.keys()), "关了朗读，键盘上还有节点")
    try:
        check(r.toggle(True), "快捷键没打开朗读")
        check(r.comes(lambda: len(r.keys()) == 35), f"键盘开着时打开朗读，{len(r.keys())} 个节点")
    finally:
        r.off()
    return f"35 个键有节点，滑动读 {slid}、{away}，提示「{notice['text']}」，框里「{field}」"


case("AX-40", platforms="ios", needs="manual:旁白要在 iOS 真机上手工听；键的读法由 panels_door 的单测和 testToolbar 查")(lambda d: None)
case("AX-41", platforms="ios", needs="iosunit:PanelsHarnessTests 的 testThePanelsKeysAreNotRead；旁白在真机上听")(lambda d: None)


@case("AX-42", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的地址后缀页和文本编辑面板")
def ax42(d):
    from harmony_reader import Reader
    r = Reader(d)
    rows = lambda: [n["text"] for i in range(3) for n in [d._node(f"addresses-text-{i}")] if n]
    d.app_page("addresses")
    d._tap_node("addresses-email")
    time.sleep(1)
    was = rows()
    check(len(was) == 3, f"后缀的行 {was}")
    d._tap_node("addresses-up-1")
    time.sleep(1)
    up = rows()
    check(up == [was[1], was[0], was[2]], f"上移前 {was}，后 {up}")
    d._tap_node("addresses-remove-0")
    time.sleep(1)
    left = rows()
    check(left[:2] == [was[0], was[2]], f"删除后 {left}")
    d.back_to_field()
    d.bar("cursor_move")
    said = lambda: r.node("edit-select")["text"] + r.node("edit-select").get("description", "")
    off = said()
    d._tap_node("edit-select")
    on = said()
    check("已开" not in off and "已开" in on, f"选择没点时读「{off}」，点了读「{on}」")
    return f"{was} 上移成 {up}，删成 {left}；选择读「{on}」（＋ 和输入法的读法手工听）"

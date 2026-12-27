"""uat/06-pinyin.md: the B0 cases. The .md is the source of truth; each function follows its case's
前提/操作/预期."""
import re
import time

from uat import (PKG, Blocked, _layout_nodes, block_candidate, case, check, choose, first, gear, grouped_keys, home, keys_at, open_url,
                 script, sym_char)



@case("PY-01", mutates="learn", platforms="android,ios,harmony")
def py01(d):
    d.type("nihao")
    d.cands()
    d.space()
    t = d.field_text()
    check(t == "你好", f"框里是「{t}」")
    return f"框里是「{t}」"


@case("PY-184", mutates="learn", platforms="harmony", needs="harmony:画的菜单")
def py184(d):
    d.type("shi")
    c = d.cands()
    lines = d.hold(2)
    check("固定首位" in lines and "屏蔽" in lines and "为什么排在这" in lines, f"菜单 {list(lines)}")
    d.menu_tap("固定首位")
    said, pinned = d.undone()
    check(pinned[0] == c[1] and said == f"已固定「{c[1]}」", f"候选 {pinned[:3]}，提示「{said}」")
    check(d.cands()[0] == c[0], f"撤销后候选 {d.cands()[:3]}")
    d.hold(2)
    d.menu_tap("屏蔽")
    check(c[1] in d.cands(), "没确定就屏蔽了")
    d.menu_tap("确定屏蔽")
    _, left = d.undone()
    check(c[1] not in left, f"屏蔽后候选 {left[:3]}")
    check(d.cands()[:2] == c[:2], f"撤销后候选 {d.cands()[:3]}")
    return f"菜单 {list(lines)}，「{said}」"


@case("PY-185", platforms="harmony", needs="harmony:画的菜单",
      covers="PY-124")
def py185(d):
    d.clear()
    d.type("yinhang")
    c = d.cands()
    check(len(c) > 1 and c[0] == "银行", f"候选 {c[:3]}")
    lines = d.hold(1)
    check("屏蔽" in lines, f"菜单 {list(lines)}")
    line = d._text("card-line", "读音行")
    check(line == "yín háng", f"读音行「{line}」")
    d.shot("line")
    for at, next_ in (("card-open", "card-row-1"), ("card-row-1", "card-char"), ("card-back", "card-row-0")):
        d._tap_node(at)
        check(d._node(next_) is not None, f"点 {at} 后没有 {next_}")
        d.shot(next_)
    d._tap_node("card-commit")
    d.expect_field("银行")
    check(d._node("card-commit") is None, "上屏后菜单还在")
    # 上屏 is the word held, not the first: the bar's second, then one of the opened grid's (picked by its place there)
    d.clear()
    d.type("yinhang")
    second = d.cands()[1].split(" ")[0]
    d.hold(2)
    d._tap_node("card-open")
    d._tap_node("card-commit")
    d.expect_field(second)
    d.clear()
    d.type("yinhang")
    bar = len(d.cands())
    d._tap_node("expand")
    # the grid's cells are the bar's own (cand-<index>): those past the bar are the grid's
    grid = {int(k.rsplit("-", 1)[1]): a.get("text", "") for k, a in _layout_nodes(d.hdc.layout(), "cand-").items()}
    # a part (one character): the whole list's own come first where the bar shows many
    past = sorted(i for i in grid if i >= bar and len(grid[i]) == 1)
    check(bool(past), f"展开后没有栏外的单字：{grid}")
    word = grid[past[0]]
    d.hold_node(f"cand-{past[0]}")
    d._tap_node("card-open")
    d._tap_node("card-commit")
    # a part (一 of yi) leaves the rest typed after it
    preedit = d.preedit()
    check(preedit.startswith(word) and "yin" not in preedit, f"上屏「{word}」后拼音行是「{preedit}」")
    return f"读音行「{line}」，词卡、字卡、返回、上屏；第二个「{second}」、展开页第 {past[0] + 1} 个「{word}」上屏"


SENTENCE, SENTENCE_PY, PIECES = "汪小明", "wangxiaoming", ("汪", "小明")


def learn_sentence(d, times=2):
    """PY-34's steps: 汪小明 picked piece by piece (the first is 王小明), twice:
    a correction made twice in the same place is first (U-02)"""
    c0 = None
    for _ in range(times):
        d.type(SENTENCE_PY)
        c = d.cands()
        c0 = c0 or c
        if first(c0) == SENTENCE:
            raise Blocked(f"整句首选已经是「{SENTENCE}」，前提要求首选是别的：{c0[:3]}")
        for w in PIECES:
            d.cands()
            d.pick(w)
        time.sleep(0.5)
        t = d.field_text()
        if t != SENTENCE:
            raise Blocked(f"一段段选完框里是「{t}」")
        d.clear()
    return c0




SONG, LONG = "苍茫的天涯是我的爱", "今天晚上我们一起去海边看星星然后吃烧烤喝啤酒聊到天亮再回家睡觉"


@case("PY-175", base="B0-设置", mutates=True, visual=True)
def py175(d):
    words13 = script("13-words")
    words13.add_word(d, SONG)
    words13.add_word(d, LONG)
    d.open_page("text")
    out = []
    for keys, want in (("cangmangdeti", SONG), ("jintianwanshang", LONG)):
        d.type(keys)
        c = [x.split(" ")[0] for x in d.cands(want=want[:5])]
        d.shot("kb", f"手动加了「{want[:9]}…」后打 {keys}：第二个是整句（长的只显示开头）")
        # wider than half the bar it shows its start and …, five characters at least, so it stays on the bar
        second = c[1] if len(c) > 1 else ""
        whole = second == want
        cut = second.endswith("…") and len(second) >= 6 and want.startswith(second[:-1])
        check(whole or cut, f"打 {keys} 候选 {c[:4]}")
        check(len(want) <= 10 or cut, f"{len(want)} 个字的整句没截短：{second}")
        d.pick(2)
        d.expect_field(want)
        out.append(f"{keys}：{c[0]}、{second}（栏上 {len(c)} 个）")
        d.clear()
    return "；".join(out) + "，点了整句上屏"


@case("PY-434", mutates="learn")
def py434(d):
    d.type("zuotianwanshangxialeyichang")
    d.space()
    d.expect_field("昨天晚上下了一场")
    sym_char(d, "、")
    d.expect_field("昨天晚上下了一场、")
    d.type("daxue")
    c = d.cands()
    d.shot("ime", "符号面板点了「、」以后打 daxue 的候选")
    d.clear()
    check(c[:1] == ["大学"], f"「、」后面 daxue 的候选 {c[:4]}")
    return f"「、」后面 daxue：{c[:3]}"


def import_grouped(d, name, title):
    """uat/fixtures/layouts/<name>.layout imported through 外观 → 布局 (14-settings' helpers); its 导入 tapped,
    the 现在就用在 question that follows left open; the confirm dialog's texts returned"""
    st = script("14-settings")
    st.push_layout(d, name)
    st.import_layout(d, name)
    check(d.wait_text(f"导入布局 {title}？", timeout=8, where="all"), f"没出导入确认框：{d.screen().texts('all')[:10]}")
    told = d.screen().texts("all")
    d.tap_text("导入", where="all", scroll=False, after=3.0)
    return told


@case("PY-153", mutates=True, visual=True)
def py153(d):
    told = import_grouped(d, "uat-k17-1.0", "UAT 17 键")
    held = [t for t in told if "是 18 键的键" in t]
    check(not held, f"确认框提醒了 App 的键：{held}")
    check(d.wait_text("现在就用在", timeout=6, where="all", contains=True), f"没问用在哪：{d.screen().texts('all')[:10]}")
    check(d.screen().find(text="双拼", where="all"), "「现在就用在」里没有双拼")
    check(not d.screen().find(text="英文", where="all"), "「现在就用在」里有英文")
    d.tap_text("拼音", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    d.open_page("text")
    k = d.keys(refresh=True)
    check("hjk" in k and "jk" not in k and "h" not in k, f"键盘上不是 17 键（有 HJK，没有 H、JK）：{sorted(k)}")
    d.shot("ime", "拼音用导入的 17 键：第 2 行 A SD FG HJK L")
    # each letter where it sits on its key, as a user aims: n i h a o
    grouped_keys(d, "bn io hjk a io", at=[0.75, 0.25, 1 / 6, 0.5, 0.75])
    c = d.cands()
    check(c[:1] == ["你好"], f"BN IO HJK A IO（点在 n i h a o 那边）的候选 {c[:8]}")
    d.pick("你好")
    text = d.field_text()
    d.clear()
    check(text == "你好", f"框里是 {text!r}")
    # 拆字 by the imported keyboard's own groups, its U key's list as the 18 keys'
    u = chaizi_u(d, "u")
    grouped_keys(d, "bn io u bn io u bn io u")
    niu = d.cands()
    d.shot("ime", "导入的 17 键：长按 U 选 U，niuniuniu 前三有「犇」")
    d.pick("犇")
    niu_text = d.field_text()
    d.clear()
    check(u == "U", f"导入的 17 键选 U 后编码行是「{u}」")
    check("犇" in niu[:3] and niu_text == "犇", f"导入的 17 键 niuniuniu 的候选 {niu[:5]}，框里「{niu_text}」")
    # HJK a key of its own name: its long press its own letters', not the app's H's (L6 verifier R-S1/R-N1)
    st = script("14-settings")
    st.slots_page(d)
    st.slots_tab(d, "UAT 17 键")
    st.key_dialog(d, "HJK")
    st.dialog_card(d, "长按菜单")
    items = list(st.menu_items(d.screen()))
    d.shot("full", "按键字符和快捷键的 UAT 17 键：HJK 的长按菜单有 h j k")
    d.tap_text("取消", where="all", scroll=False, after=1.0)
    check(all(x in items for x in "hjk"), f"HJK 的长按菜单没有 h、j、k：{items}")
    return f"只问拼音、没提醒；17 键画出来；候选 {c[:3]}；点「你好」上屏；拆字 {niu[:3]}；HJK 长按 {items}"


case("PY-156", needs="manual:导入 uat-k17-tall-1.0.layout 用在拼音上，FG、BN 点在靠 HJK 的边上和正中各打一次 a 看候选；"
                     "NeighbourSlipTest.theKeysAroundAKeyAreThoseBesideItAndThoseAboveAndBelowOverlappingIt 只查几何")(lambda d: None)




def edge_hold(d, xy, dx, note=None):
    """a long press on xy, the popup shot (note), the finger moved dx px across and lifted: the text added"""
    before = d.field_text()
    x, y = xy
    d.touch(("down", x, y), ("sleep", 0.9), ("move", x, y))
    if note:
        d.shot("kb", note)
    steps = [("move", x + dx * i // 4, y) for i in range(1, 5)]
    d.touch(*steps, ("up", x + dx, y))
    time.sleep(0.5)
    return d.field_text()[len(before):]


@case("PY-89b", base="B0-14键", visual=True)
def py89b(d):
    k = d.keys(refresh=True)
    p = d.dpx()
    # the keyboard's right edge, as rotated: the screen's (it spans it)
    width = d.need_keyboard().b[2]
    left = edge_hold(d, k["l"], -22 * p, "长按最右的 L：l L 0，角标在最右")
    edge = edge_hold(d, k["l"], width - 1 - k["l"][0])
    as_ = edge_hold(d, k["as"], 22 * p, None)
    check(left == "L", f"L 往左一挪打出 {left!r}")
    check(edge == "0", f"L 往右到屏幕边打出 {edge!r}（应是角标 0）")
    check(as_ == "A", f"AS 往右一挪打出 {as_!r}")
    return f"L←{left} L→边{edge} AS→{as_}"


@case("PY-96", base="B0-14键")
def py96(d):
    s = d.screen()
    qw = d.key_node("qw", s)
    sep = s.find(desc="分词", where="ime")
    grouped_keys(d, "bn ui")
    d.cands()
    s = d.screen()
    strip = s.find(rid="code_row_syllables", where="ime")
    ni = next((n for n in strip.walk() if n.text == "ni"), None) if strip else None
    check(qw and qw.desc == "Q W，1", f"QW 的说明「{qw and qw.desc}」")
    check(sep is not None, "分词键没有「分词」的说明")
    check(ni and (ni.desc == "拼音 ni" or ni.row().desc == "拼音 ni"), f"ni 的说明「{ni and ni.desc}」")
    check(ni and "Button" in (ni.cls + ni.row().cls), f"ni 不是按钮：{ni and ni.cls}")
    return "QW、分词、ni 的说明都对"


@case("PY-109", base="B0-注音全键盘", mutates="learn", visual=True)
def py109(d):
    k = d.keys(refresh=True)
    kb = d.need_keyboard()
    top = sorted((n for n in kb.walk() if n.clickable and n.texts() and n.c[1] < min(m.c[1] for m in kb.walk() if m.clickable) + 20), key=lambda n: n.c[0])
    row = "".join(n.texts()[0] for n in top)
    check(row == "ㄅㄉˇˋㄓˊ˙ㄚㄞㄢㄦ", f"第一行 {row}")
    d.shot("kb", "大千：ˇ ˋ ˊ ˙ 在键的上下正中")
    d.taps([k[x] for x in "ㄋㄧˇㄏㄠˇ"], gap=0.3, after=0.6)
    c = d.cands()
    code = d.preedit()
    check(code == "ㄋㄧˇ ㄏㄠˇ" and first(c) == "你好", f"码行「{code}」，候选 {c[:4]}")
    d.pick("你好")
    d.taps([k["ㄇ"], k["ㄚ"]], gap=0.3, after=0.3)
    d.space()
    c = d.cands()
    toned = d.preedit()
    check(toned == "ㄇㄚˉ" and first(c) == "妈", f"空格后码行「{toned}」，候选 {c[:4]}")
    d.space()
    d.taps([k[x] for x in "ㄉㄜ˙"], gap=0.3, after=0.6)
    c = d.cands()
    check(first(c) == "的", f"ㄉㄜ˙ 的候选 {c[:4]}")
    d.space()
    d.taps([k["ㄅ"], k["ˇ"]], gap=0.3, after=0.4)
    d.enter()
    got = d.expect_field("你好妈的ㄅˇ")
    return f"码行 {code}、{toned}，框里「{got}」"


@case("PY-118", base="B0-设置", mutates=True, visual=True)
def py118(d):
    """the readings are drawn, not in the bar's accessibility: the machine checks the characters are
    there, the shots show each polyphone's one reading above it and nothing beside it"""
    d.goto("通用输入")
    choose(d, "候选词注音", "拼音")
    d.open_page("text")
    seen = []
    # uz: the characters whose first stroke is 折, as in the user's screenshot (也 对 好 了 能)
    for keys, chars, note in (("uz", ("了", "能"), "了 上方 le、能 上方 néng，和 也 yě、好 hǎo 一样；右边没有 le/liao、neng/nai"),
                              ("uchichu", ("行",), "拆出的 行 上方 xíng，右边没有 xing/hang")):
        d.type(keys)
        c = d.cands(want=chars[-1])
        for char in chars:
            check(char in c, f"{keys}：候选里没有「{char}」：{c[:8]}")
        d.shot("kb", note)
        seen += chars
        d.clear()
    d.type("yinuchichu")
    d.cands()
    d.pick("银")   # past the bar's sentences (一怒斥出…): pick looks through the expanded list too
    c = d.cands(want="行")
    check("行" in c, f"选了银以后候选里没有「行」：{c[:8]}")
    d.shot("kb", "银 之后的 行 上方 háng")
    return "、".join(seen) + "、银+行 都在候选里，读音看图"


@case("PY-346", base="B0-设置", mutates=True, visual=True)
def py346(d):
    """a word's pinyin is drawn as one line over it: the machine checks the words are there, the shots show the line"""
    d.goto("通用输入")
    choose(d, "候选词注音", "拼音")
    d.open_page("text")
    for keys, word, note in (("houxuanci", "候选词", "候选词：字一个挨一个，hòu xuǎn cí 间隔一样、不相碰"),
                             ("xuanci", "选词", "选词：xuǎn cí 各在字上方，字不拉开"),
                             ("chuang", "床", "床、窗：拼音比字宽，候选两边一样加宽，拼音在字上方居中")):
        d.type(keys)
        c = d.cands(want=word)
        check(word in c, f"{keys}：候选里没有「{word}」：{c[:8]}")
        d.shot("kb", note)
        d.clear()
    return "看图"


@case("PY-114", mutates=True, platforms="android,ios,harmony")   # a word blocked stays blocked: the next case needs a reset
def py114(d):
    d.type("azhi")
    c = d.cands()
    check("啊之" in c, f"a z h i 的候选 {c[:8]}")
    block_candidate(d, "啊之", "长按「啊之」的菜单")
    d.clear()
    d.type("azhi")
    again = d.cands()
    check("啊之" not in again, f"屏蔽后 a z h i 还有「啊之」：{again[:8]}")
    d.clear()
    d.type("a")
    a = d.cands()
    d.clear()
    d.type("zhi")
    z = d.cands()
    d.clear()
    check("啊" in a and "之" in z, f"a {a[:6]}，zhi {z[:6]}")
    return f"屏蔽前 {c[:4]}，屏蔽后 {again[:4]}；a 有「啊」、zhi 有「之」（设置里恢复由 JVM 管）"


@case("PY-115", mutates=True)
def py115(d):
    d.type("dianzan")
    c = d.cands()
    emoji = "👍"
    if emoji not in c:
        raise Blocked(f"dianzan 的候选里没有 👍：{c[:8]}")
    block_candidate(d, emoji, f"长按表情「{emoji}」的菜单")
    d.clear()
    d.type("dianzan")
    after = d.cands()
    check(emoji not in after, f"屏蔽后 dianzan 还有「{emoji}」：{after[:8]}")
    d.clear()
    # kept over a restart of the input method (the line read back from words.blocked)
    restart_ime(d)
    d.type("dianzan")
    restarted = d.cands(timeout=30)
    check(emoji not in restarted, f"重启输入法后 dianzan 又有「{emoji}」：{restarted[:8]}")
    d.clear()
    d.type("uhs")
    u = d.cands()
    check(d.preedit().startswith("u"), f"打了 uhs，编码行是「{d.preedit()}」")
    check(u, "打了 uhs 没有候选")
    ch = u[0].split()[0]
    menu = block_candidate(d, u[0], f"长按笔画查字「{ch}」的菜单")
    check(any("这串码" in t for t in menu), "笔画查字的确认没写「打这串码不再出现」")
    d.clear()
    d.type("uhs")
    u2 = [x.split()[0] for x in d.cands() if x]
    d.clear()
    check(ch not in u2, f"屏蔽后 uhs 还有「{ch}」：{u2[:8]}")
    # a polyphone by its parts (彳亍 行, shown xíng): blocked in that reading only (A5)
    d.type("uchichu")
    c = d.cands(want="行")
    check("行" in c, f"uchichu 的候选里没有「行」：{c[:8]}")
    block_candidate(d, "行", "长按拆字出的多音字「行」的菜单")
    d.clear()
    left = {}
    for keys in ("uchichu", "xing", "hang"):
        d.type(keys)
        left[keys] = [x.split()[0] for x in d.cands() if x]
        d.clear()
    check("行" not in left["uchichu"], f"屏蔽后 uchichu 还有「行」：{left['uchichu'][:8]}")
    check("行" not in left["xing"], f"屏蔽后 xing 还有「行」：{left['xing'][:8]}")
    check("行" in left["hang"], f"屏蔽 xíng 后 hang 没有「行」：{left['hang'][:8]}")
    return f"表情「{emoji}」屏蔽后 dianzan {after[:4]}，重启输入法后 {restarted[:4]}；uhs「{ch}」屏蔽后 {u2[:4]}；拆字「行」屏蔽后 xing {left['xing'][:3]}、hang {left['hang'][:3]}（单音字拆字、滑行的其他读法由 JVM 管）"


# the input method's process killed and brought back, as a phone's restart would: what was learned read from its files
def restart_ime(d):
    pid = d.sh(f"pidof {PKG}").strip()
    if not pid:
        raise Blocked("输入法进程没在跑")
    d.root(f"kill -9 {pid}")
    time.sleep(1.0)
    open_url(d, "text")
    for _ in range(30):
        if d.screen().find(rid="keyboard_view", where="ime") and "不可用" not in d.im_label():
            return
        time.sleep(1.0)
    raise Blocked("重启后键盘没起来")


@case("PY-116", mutates=True)
def py116(d):
    tb = script("05-toolbar")
    # the keyboard up, the bar showing its tools: nothing typed
    d.type("a")
    d.clear()
    trad = tb.status_toggle(d, "繁体")
    try:
        d.type("guojia")
        c = d.cands(timeout=30)
        check("國家" in c, f"繁體下 guojia 的候选 {c[:6]}")
        menu = block_candidate(d, "國家", "繁體下长按「國家」的菜单")
        check(any("屏蔽" in t for t in menu), f"繁體候选的菜单里没有屏蔽：{menu}")
        d.clear()
        d.type("guojia")
        after = d.cands()
        d.clear()
        # the list may have two that show as 國家 (国家, and the dictionary's own traditional 國家): both go
        check("國家" not in after, f"屏蔽后繁體下 guojia 还出「國家」：{c[:6]} → {after[:6]}")
    finally:
        d.clear()
        tb.status_toggle(d, trad)
    d.type("guojia")
    simp = d.cands()
    d.clear()
    check("国家" not in simp, f"屏蔽「國家」后简体下 guojia 还有「国家」：{simp[:6]}")
    return f"切到「{trad}」：长按「國家」菜单 {menu}；屏蔽后繁體 {after[:4]}，简体 {simp[:4]}"


case("PY-42",
     needs="jvm,iosunit,harmonyunit:HostCasesUatTest.aCharacterTakenIsGoneBackToAndBackspaceTakesThePickBack，iOS harness 的 TypingHarnessTests.testCodeRowTapAndHold，鸿蒙 harness 的 TypingHarness 的 aTapOnAPickGoesBackToItAndBackspaceTakesItBack")(lambda d: None)
case("PY-120", needs="jvm:EngineCasesUatTest.enterPassedOnToTheAppDropsWhatWasCommittedBefore")(lambda d: None)


@case("PY-121", base="B0-设置", mutates=True, visual=True)
def py121(d):
    """the readings are drawn, not in the bar's accessibility: the machine finds the character of no
    known tone under lo in the bar or the expanded list, the shots show its toneless lo (none in zhuyin) and each row's
    characters on one line; and the floating window's emoji and word in English as tall as the candidates
    with readings, their bottoms aligned"""
    rare = ("囖",)
    d.goto("通用输入")
    choose(d, "候选词注音", "拼音")
    d.open_page("text")
    found = []
    for style in ("拼音", "注音符号"):
        if style == "注音符号":
            d.clear()
            # the test page is in front: settings first, or goto finds no 通用输入
            d.open_settings()
            d.goto("通用输入")
            choose(d, "候选词注音", "注音符号")
            d.open_page("text")
        d.type("lo")
        # what the bar has room for is not in the expanded list again
        found = [c for c in rare if c in d.cands()]
        if found:
            d.shot("kb", f"{style}：候选栏里的 囖 " + ("上方是不带声调的 lo，别的字带调" if style == "拼音" else "不标注音")
                   + "；字底边在一条线上")
        b = d.screen().find(desc="展开候选词列表", where="ime")
        if not b:
            raise Blocked("lo 的候选栏没有「展开候选词列表」")
        d.tap(b.c, 0.6)
        for _ in range(0 if found else 15):
            s = d.screen()
            grid = s.find(rid="expanded_candidate_view", where="ime")
            texts = [n.text.split(" ", 1)[0] for n in (grid.walk() if grid else []) if n.cls == "TextView" and n.text]
            found = [c for c in rare if c in texts]
            if found:
                break
            nxt = s.find(desc="更多候选词", where="ime")
            if not nxt or not nxt.enabled:
                break
            d.tap(nxt.c, 0.5)
        check(found, f"{style}：lo 的候选栏和展开候选里没找到 {'、'.join(rare)}")
        d.shot("kb", f"{style}：展开候选，每一行的字底边在一条线上（囖 在这里的话，"
               + ("上方是不带声调的 lo）" if style == "拼音" else "不标注音）"))
        if style == "拼音":
            d.clear()
            d.type("haha")
            d.cands()
            d.shot("kb", "拼音：表情这种没注音的候选和有注音的字底边对齐")
            d.clear()
            # the window by the cursor, on the emulator's USB keyboard; a shot of the top half
            d.kb("up")
            try:
                time.sleep(3)
                for keys, what in (("haha", "表情"), ("iphone", "「iPhone」这种英文")):
                    d.kb("type", keys)
                    time.sleep(1)
                    d.shot("top", f"拼音、悬浮候选窗：{what}和有注音的候选一样高、底边对齐")
                    d.kb("key", "ESC")
                    time.sleep(0.5)
            finally:
                d.kb("down")
                time.sleep(3)
    return f"找到 {'、'.join(found)}，读音和对齐看图"


case("PY-121a", needs="manual:youmo29（API 29）上测试页打不开（WebView shell 要 API 34+）：在输入测试台 types 页的 text 框接 emu-keyboard.sh 的实体键盘手工跑，看悬浮候选窗的图")(lambda d: None)


@case("PY-122", mutates=True)
def py122(d):
    lc = script("18-lifecycle")
    lc.testbed_in_field(d, "types", "text")
    d.type("nihao")
    d.cands()
    f = next(x for x in d.screen().app() if x.rid == "text" and x.pkg == lc.TESTBED)
    # inside 「ni hao」: taps from the field's left edge on till the field's cursor is in the code, not at its ends
    at = None
    for i in range(1, 30):
        d.tap((f.b[0] + i * int(6 * d.dpx()), (f.b[1] + f.b[3]) // 2), 0.6)
        st = lc.tb(d, "text")
        if 0 < st.get("selStart", 0) < 6:
            at = st["selStart"]
            break
    if at is None:
        raise Blocked("点不到编码里面")
    st = lc.tb(d, "text")
    d.type("a")
    d.cands()
    st1 = lc.tb(d, "text")
    d.space()
    time.sleep(0.6)
    t2 = lc.tb(d, "text").get("text")
    check(st.get("text") == "ni hao" and (st.get("compStart"), st.get("compEnd")) == (0, 6), f"点进编码后框「{st.get('text')}」composing {st.get('compStart')}–{st.get('compEnd')}")
    t1 = st1.get("text") or ""
    check(t1.replace(" ", "") == ("nihao"[:sum(c != " " for c in "ni hao"[:at])] + "a" + "nihao"[sum(c != " " for c in "ni hao"[:at]):]), f"在第 {at} 位点 a 后框「{t1}」")
    check(t2 and not any(c.isascii() and c.isalpha() for c in t2), f"空格后框里「{t2}」")
    return f"光标点到第 {at} 位，「{t1}」→「{t2}」"


@case("PY-124", base="B0", visual=True)
def py124(d):
    """the reading line over the menu, the word card it opens, a character's card and the way back;
    the views' children are hidden from accessibility, so each step is found by its description, as
    TalkBack reads it"""
    d.open_page("text")
    d.type("yinhang")
    menu = d.long_pick("银行")
    d.shot("full", "长按「银行」：最上面一行是读音")
    s = d.screen()
    line = s.find(desc="银行，yín háng", where="all")
    check(line is not None, f"没有读音行：{[t for t in menu if len(t) < 16][:12]}")
    check(all(x in menu for x in ("屏蔽", "固定首位")), f"菜单项变了：{[t for t in menu if len(t) < 16][:12]}")
    d.tap(line.c, after=0.8)
    s = d.screen()
    d.shot("full", "点读音行：词卡")
    check(s.find(desc="银行，读音 yín háng", where="all") is not None, "点开后没有词卡")
    row = next((n for n in s.nodes if n.desc.startswith("行，háng")), None)
    check(row is not None, f"词卡里没有「行」那一行：{[n.desc for n in s.nodes if n.desc][:12]}")
    d.tap(row.c, after=0.8)
    s = d.screen()
    d.shot("full", "点「行」：字卡，返回行，只有复制")
    back = s.find(desc="返回 银行", where="all")
    check(back is not None, "字卡上没有返回行")
    texts = s.texts(where="all")
    check("复制「行」" in texts and "上屏" not in texts, f"字卡的按钮：{[t for t in texts if len(t) < 8][:12]}")
    d.tap(back.c, after=0.8)
    s = d.screen()
    check(s.find(desc="银行，读音 yín háng", where="all") is not None, "返回后不是词卡")
    d.tap_text("上屏", where="all", scroll=False, after=0.8)
    field = d.field_text()
    check(field == "银行", f"上屏后框里「{field}」")
    return "读音行、词卡、字卡、返回、上屏"




@case("PY-137", platforms="android,ios,harmony")
def py137(d):
    # nihso twice, s tapped toward a (read as nihao) and in its middle (as typed): the middle's tells the place reached the engine
    keys_at(d, "nihso", [None, None, None, (0.2, 0.5), None])
    slip = d.cands()
    code = d.preedit()
    d.shot("kb", "s 点在靠 a 的边上打 nihso：首选「你好」，编码行 ni hao")
    d.clear()
    keys_at(d, "nihso", [None] * 5)
    mid = d.cands()
    mid_code = d.preedit()
    d.shot("kb", "nihso 每个键点在正中：编码行没有 hao（如 ni h so），首选不是「你好」")
    d.clear()
    check(slip[:1] == ["你好"] and code == "ni hao", f"s 靠 a 点的 nihso：首选 {slip[:4]}，编码行「{code}」")
    # how the unread hso is split in the code row is the engine's to choose (no JVM test holds it): only no hao is checked
    check("hao" not in mid_code and first(mid) != "你好", f"正中点的 nihso：编码行「{mid_code}」，候选 {mid[:6]}")
    return f"靠边 {slip[:1]}「{code}」；正中 {mid[:3]}「{mid_code}」"


@case("PY-144", base="B0", visual=True)
def py144(d):
    """a word card's character and the way back change the card in the same window (FB4: it went blank
    and grew again from the candidate on each tap): its left, right and the edge on the candidate bar where
    they were, the other edge alone following the card, never over the bar; upright (over the bar) and turned
    (under it); the frames themselves are the JVM test's and the recordings'"""
    upright = py144_steps(d, "竖屏")
    d.rotate(1)
    try:
        turned = py144_steps(d, "横屏")
    finally:
        d.rotate(0)
    return f"竖屏 {upright}；横屏 {turned}"


def py144_steps(d, how):
    d.open_page("text")
    d.type("yinhang")
    d.long_pick("银行")
    line = d.screen().find(desc="银行，yín háng", where="all")
    check(line is not None, f"{how}：没有读音行")
    d.tap(line.c, after=0.8)

    # the window found from the card's head, as lines under a tall card scroll with it
    def placed(s, what):
        head = next((n for n in s.nodes if n.desc.startswith(("银行，读音", "返回 银行"))), None)
        check(head is not None, f"{how}{what}：弹窗里没有卡")
        root = head
        while root.parent is not None:
            root = root.parent
        bar = s.find(rid="candidate_view", where="ime")
        check(bar is not None, f"{how}{what}：没有候选栏")
        over = root.b[3] <= bar.b[1]
        check(over or root.b[1] >= bar.b[3],
              f"{how}{what}：弹窗压在候选栏上（弹窗 {root.b}，候选栏 {bar.b}）")
        return root.b[0], root.b[2], ("上", root.b[3]) if over else ("下", root.b[1])

    s = d.screen()
    word = placed(s, "词卡")
    row = next((n for n in s.nodes if n.desc.startswith("行，háng")), None)
    check(row is not None, f"{how}：词卡里没有「行」那一行")
    d.tap(row.c, after=0.8)
    s = d.screen()
    check(s.find(desc="返回 银行", where="all") is not None, f"{how}：点「行」后不是字卡")
    char = placed(s, "字卡")
    d.shot("full", f"{how}点「行」：字卡，弹窗的左右和贴着候选栏的那条边没动")
    check(char == word, f"{how}换成字卡后弹窗动了（左、右、贴候选栏的边）：{word} → {char}")
    d.tap(s.find(desc="返回 银行", where="all").c, after=0.8)
    s = d.screen()
    check(s.find(desc="银行，读音 yín háng", where="all") is not None, f"{how}：返回后不是词卡")
    back = placed(s, "返回的词卡")
    check(back == word, f"{how}返回词卡后弹窗动了（左、右、贴候选栏的边）：{word} → {back}")
    d.back(0.6)
    side, edge = word[2]
    return f"弹窗在候选栏{side}，左 {word[0]}、右 {word[1]}、贴候选栏的边 {edge}，三次一样"


@case("PY-143")
def py143(d):
    # t tapped toward y still reads tama as typed (全拼's floor); nihso with s toward a reads nihao, over the floor
    ya = ("亚麻", "鸭毛", "压埋")
    keys_at(d, "tama", [(0.85, 0.5), None, None, None])
    edge = d.all_cands()
    d.shot("kb", "t 点在靠 y 的边上打 tama：候选栏和展开后的第一页没有「亚麻」这类 ya ma 的词")
    d.clear()
    keys_at(d, "tama", [None] * 4)
    mid = d.all_cands()
    d.clear()
    keys_at(d, "nihso", [None, None, None, (0.12, 0.5), None])
    slip = d.cands()
    d.shot("kb", "s 点在靠 a 的边上打 nihso：首选「你好」")
    d.clear()
    check(not any(w in edge for w in ya), f"t 靠 y 点的 tama，候选里有 ya ma 的词（全拼不改读拼得成的）：{edge[:14]}")
    check(not any(w in mid for w in ya), f"四个键都点在正中的 tama，候选里有 ya ma 的词：{mid[:14]}")
    check(slip[:1] == ["你好"], f"s 靠 a 点的 nihso，首选不是「你好」：{slip[:6]}")
    return f"tama 靠边 {[w for w in edge if w in ya]}；正中 {mid[:6]}；nihso 靠边首选 {slip[:1]}"


def latin_mix(d, tap, wodeiphone, iphone, sentence):
    """T9-70, PY-158, PY-159: tap(d, keys) types keys on this keyboard"""
    tap(d, wodeiphone)
    c = d.cands(want="我的iPhone")
    p = d.preedit()
    d.shot("ime", f"wo de iphone：编码行「{p}」，首选「{first(c)}」")
    check(first(c) == "我的iPhone", f"首选 {c[:3]}")
    check("iphone" in p, f"编码行「{p}」里英文那段应是小写 iphone")
    d.pick("我的iPhone")
    t = d.field_text()
    check(t == "我的iPhone", f"框里「{t}」")
    d.clear()
    tap(d, iphone)
    d.cands()
    p = d.preedit()
    d.enter()
    time.sleep(0.6)
    t2 = d.field_text()
    check(p == "iphone" and t2 == "iphone", f"编码行「{p}」，回车后框里「{t2}」")
    d.clear()
    tap(d, sentence)
    c3 = d.cands()
    check(first(c3) == "我们今天去吃饭", f"中文整句首选 {c3[:3]}")
    return f"首选「{first(c)}」，回车上屏「{t2}」，整句首选「{first(c3)}」"


def strip_of(d, groups, note):
    """the code and every syllable of the strip, dragged along where it is wider than its 60%"""
    grouped_keys(d, groups)
    d.cands()
    d.shot("kb", note)
    seen = []
    for _ in range(6):
        new = [t for t in d.syllables() if t not in seen]
        if not new and seen:
            break
        seen += new
        strip = d.screen().find(rid="code_row_syllables", where="ime")
        x0, y0, x1, y1 = strip.b
        d.swipe((x0 + (x1 - x0) * 4 // 5, (y0 + y1) // 2), (x0 + (x1 - x0) // 5, (y0 + y1) // 2), 500, after=0.6)
    return d.preedit(), seen


@case("PY-167", base="B0-14键", visual=True)
def py167(d):
    code, bar = strip_of(d, "zx ui as bn", "14 键 xian：音节条 xian 在最左")
    d.clear()
    check(code == "xian", f"编码行「{code}」")
    check(bar == ["xian", "xuan", "zuan", "xia", "zi", "xu", "xi", "zu", "z", "x", "Z", "X"], f"音节条 {bar}")
    return f"「{code}」{bar}"


@case("PY-168", base="B0-拼音18键", visual=True)
def py168(d):
    code, bar = strip_of(d, "xc io a bn", "18 键 xian：音节条 xian 在最左")
    d.clear()
    check(code == "xian", f"编码行「{code}」")
    check(bar == ["xian", "xia", "ci", "xi", "x", "c", "X", "C"], f"音节条 {bar}")
    return f"「{code}」{bar}"


@case("PY-158", base="B0-14键", mutates="learn", visual=True)
def py158(d):
    return latin_mix(d, grouped_keys, "qw op df er ui op gh op bn er", "ui op gh op bn er",
                     "qw op m er bn jk ui bn ty ui as bn qw ui cv gh ui df as bn")


@case("PY-159", base="B0-拼音18键", mutates="learn", visual=True)
def py159(d):
    return latin_mix(d, grouped_keys, "we io sd we io p h io bn we", "io p h io bn we",
                     "we io m we bn jk io bn rt io a bn q u xc h io fg a bn")


@case("PY-160", base="B0-设置", mutates=True, visual=True)
def py160(d):
    d.goto("通用输入")
    d.switch("空格上屏联想词", True)
    d.open_page("text")
    d.type("jintian")
    d.cands(want="今天")
    d.space()
    d.expect_field("今天")
    time.sleep(1.0)
    shown = d.cands()
    d.shot("kb", "开着：联想的第一个词画成首选的样子")
    check(shown, "「今天」后没有联想")
    d.space()
    want = "今天" + first(shown)
    d.expect_field(want, msg=f"空格后框里「{{got}}」，不是「{want}」（联想 {shown[:3]}）")
    d.space()
    d.expect_field(want + " ", msg="取过联想后的下一下空格没打出空格：「{got}」")
    d.clear()
    d.open_settings()
    d.goto("通用输入")
    d.switch("空格上屏联想词", False)
    d.open_page("text")
    d.type("jintian")
    d.cands(want="今天")
    d.space()
    d.expect_field("今天")
    time.sleep(1.0)
    d.space()
    off = d.expect_field("今天 ", msg="关着时空格没打出空格：「{got}」")
    return f"开着：「{want}」，再一下空格加空格；关着：「{off}」"


@case("PY-169", base="B0", mutates="learn", clean=True, visual=True)
def py169(d):
    def after_nihao():
        d.type("nihao")
        d.cands(want="你好")
        d.pick("你好")
        return d.cands()

    before = after_nihao()
    if "你" in before:
        raise Blocked(f"普通框「你好」后本来就有「你」：{before[:6]}")
    d.clear()
    d.open_page("search")
    d.type("jintian")
    d.cands(want="今天")
    d.space()
    d.expect_field("今天")
    shown = d.cands()
    d.shot("kb", "搜索框里「今天」后的联想")
    check(shown, "搜索框里「今天」后没有联想")
    d.clear()
    for _ in range(4):
        after_nihao()
        d.type("ni")
        d.cands(want="你")
        d.pick("你")
        d.clear()
    d.open_page("text")
    learned = after_nihao()
    d.shot("kb", "搜索框里打过 4 次后，普通框「你好」后的联想")
    check("你" in learned, f"搜索框里打的没学进联想：普通框「你好」后 {learned[:6]}")
    return f"搜索框「今天」后 {shown[:3]}；学过后普通框「你好」后 {learned[:4]}"


@case("PY-166", base="B0")
def py166(d):
    """a word card's rows scrolled, then a row tapped: its character's card (FB: after a scroll no row opened)"""
    heads = ("中，", "华，", "人，", "民，", "共，", "和，", "国，")
    rows = lambda s: {n.desc[:1]: n for n in s.nodes if n.desc.startswith(heads)}
    back = "返回 中华人民共和国"

    def drag(up):
        """the card's rows dragged by their whole height: to their end ([up]) or their start"""
        r = sorted(rows(d.screen()).values(), key=lambda n: n.c[1])
        check(len(r) >= 2, f"词卡里没有字的行：{[n.desc for n in d.screen().nodes if n.desc][:12]}")
        top, low = r[0].c, r[-1].c
        d.swipe(low if up else top, top if up else low, 300, after=1.5)

    def swipe(how, up):
        """drag, Blocked when no row moved: the card fits, so the bug cannot show"""
        was = rows(d.screen())
        drag(up)
        now = rows(d.screen())
        if not any(c not in now or now[c].c[1] != n.c[1] for c, n in was.items()):
            raise Blocked(f"{how}词卡没滚动（这台屏幕上七行放得下）：行 {sorted(was)}")
        return now

    d.open_page("text")
    d.type("zhonghuarenmingongheguo")
    d.long_pick("中华人民共和国")
    line = d.screen().find(desc="中华人民共和国，zhōng huá rén mín gòng hé guó", where="all")
    check(line is not None, "没有读音行")
    d.tap(line.c, after=0.8)
    for how, up, want in (("往上滑到底", True, "和"), ("往下滑到顶", False, "华")):
        if not up:
            # back from the char card the word card may be at its start again: to its end first, so the scroll down moves
            drag(True)
        row = swipe(how, up).get(want)
        check(row is not None, f"{how}后词卡里没有「{want}」那一行")
        d.tap(row.c, after=0.8)
        s = d.screen()
        check(s.find(desc=back, where="all") is not None, f"{how}后点「{want}」没打开字卡")
        d.tap(s.find(desc=back, where="all").c, after=0.8)
    return "上滑到底点和、下滑到顶点华，都打开字卡（两次滑动都滚了）"


def chaizi_u(d, key):
    """[key] (a name of d.keys()) held and its list's U picked: the preedit after"""
    script("02-keyboard").hold_pick(d, d.keys(refresh=True)[key], "U")
    return d.preedit()


@case("PY-176", base="B0-九键", mutates=True)
def py176(d):
    t9 = script("03-t9").t9
    u = chaizi_u(d, "8")
    t9(d, "648648648")
    niu, row = d.cands(), d.preedit()
    d.shot("kb", "九键：长按 8 选 U，648648648（niuniuniu）首选「犇」")
    d.pick("犇")
    t = d.field_text()
    d.clear()
    chaizi_u(d, "8")
    t9(d, "748474847484")
    shui = d.cands()
    d.shot("kb", "九键：长按 8 选 U，748474847484（shuishuishui）首选「淼」")
    d.clear()
    k = d.keys(refresh=True)["8"]
    d.touch(("down", *k), ("sleep", 0.9), ("up", *k))
    time.sleep(0.5)
    plain = (d.field_text() or "") + (d.preedit() or "")
    d.clear()
    home(d, "通用输入")
    d.switch("拆字", False)
    d.open_page("text")
    chaizi_u(d, "8")
    off, off_row = d.field_text(), d.preedit()
    d.shot("kb", "拆字关掉：长按 8 选 U 打出字母 U")
    check(u == "U", f"选 U 后编码行是「{u}」")
    check(first(niu) == "犇" and row == "U niu niu niu", f"niuniuniu：编码行「{row}」，候选 {niu[:5]}")
    check(t == "犇", f"点「犇」后框里是「{t}」")
    check(first(shui) == "淼", f"shuishuishui 的候选 {shui[:5]}")
    check(plain == "8", f"长按 8 直接松手：框里加编码行是「{plain}」")
    check(off == "U" and not off_row, f"拆字关着：框里「{off}」，编码行「{off_row}」")
    return f"「{row}」{niu[:3]}；{shui[:3]}；关掉后框里「{off}」"


@case("PY-177", base="B0-14键", mutates=True)
def py177(d):
    got = {}
    for name, key, niu, shui in (("14 键", "ui", "bn ui ui " * 3, "as gh ui ui " * 3),
                                 ("18 键", "u", "bn io u " * 3, "sd h u io " * 3)):
        if name == "18 键":
            gear(d, "拼音")
            choose(d, "键盘", "18 键")
            d.open_page("text")
        u = chaizi_u(d, key)
        grouped_keys(d, niu.strip())
        a = d.cands()
        d.shot("kb", f"{name}：长按 {key.upper()} 选 U，niuniuniu 前三有「犇」")
        d.pick("犇")
        t = d.field_text()
        d.clear()
        chaizi_u(d, key)
        grouped_keys(d, shui.strip())
        b = d.cands()
        d.shot("kb", f"{name}：长按 {key.upper()} 选 U，shuishuishui 前三有「淼」")
        d.clear()
        check(u == "U", f"{name} 选 U 后编码行是「{u}」")
        check("犇" in a[:3] and t == "犇", f"{name} niuniuniu 的候选 {a[:5]}，框里「{t}」")
        check("淼" in b[:3], f"{name} shuishuishui 的候选 {b[:5]}")
        got[name] = (a[:3], b[:3])
    return str(got)


case("PY-183", needs="manual:编码行上纠过的音节淡一些，要人眼看颜色；规则由 PreeditCorrectedTest 查")(lambda d: None)


case("PY-200", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 testCandidateMenu、testMenuGoes、testExpanded、testExpandedBlocked，harness 的 TypingHarnessTests.testExpandedPredicting；长按 ⌄ 手工看")(lambda d: None)


@case("PY-145", mutates="learn", visual=True)
def py145(d):
    """the expanded page's bar: ˋ keeps shì's (是, not 十), 单 lists lone characters, × takes the tone back"""
    d.type("shi")
    was = d.cands()
    d.tap(d.screen().find(desc="展开候选词列表", where="ime").c)
    time.sleep(0.8)

    def key(desc):
        n = d.screen().find(desc=desc, where="ime")
        if n is None:
            raise Blocked(f"展开候选底栏上没有「{desc}」")
        d.tap(n.c)
        time.sleep(0.8)

    key("按笔画筛选，点按改按声调")
    d.shot("kb", "展开候选底栏：全、调 比候选的字小，ˉ ˊ ˇ ˋ 在键的上下正中")
    key("四声")
    c, p = d.cands(), d.preedit()
    check("十" in was and "十" not in c and "是" in c, f"点四声前 {was[:6]}，后 {c[:6]}")
    check(p.endswith("ˋ") and d.field_text() == "", f"拼音行「{p}」，框里「{d.field_text()}」")
    key("只列单字：关")
    check(d.screen().find(desc="只列单字：开", where="ime") is not None, "点「全」后没变成「单」")
    key("清空声调和笔画")
    back = d.cands()
    check("十" in back and not d.preedit().endswith("ˋ"), f"点 × 后 {back[:6]}，拼音行「{d.preedit()}」")
    key("按声调筛选，点按改按笔画")   # as a fresh install has it, for the cases after
    return f"{was[:3]} → 四声 {c[:3]} → × {back[:3]}"


def bar_key(d, desc):
    n = d.screen().find(desc=desc, where="ime")
    if n is None:
        raise Blocked(f"展开候选底栏上没有「{desc}」")
    d.tap(n.c)
    time.sleep(0.8)


def nothing_left(d):
    return d.screen().find(text="没有符合的候选", where="ime") is not None


@case("PY-149", mutates="learn")
def py149(d):
    """filtered all away the page says so and stays; × takes the filter back"""
    d.type("nve")
    d.tap(d.screen().find(desc="展开候选词列表", where="ime").c)
    time.sleep(0.8)
    if d.screen().find(desc="按笔画筛选，点按改按声调", where="ime") is not None:
        bar_key(d, "按笔画筛选，点按改按声调")
    bar_key(d, "二声")
    bar_key(d, "二声")
    bar_key(d, "按声调筛选，点按改按笔画")
    bar_key(d, "点")
    left = d.cands()
    check(not left and nothing_left(d), f"筛空后候选 {left[:4]}，写着「没有符合的候选」{nothing_left(d)}")
    check(d.screen().find(desc="清空声调和笔画", where="ime") is not None, "筛空后页收起了")
    bar_key(d, "清空声调和笔画")
    back = d.cands()
    check(back and not nothing_left(d), f"点 × 后候选 {back[:4]}，那句话还在 {nothing_left(d)}")
    bar_key(d, "按笔画筛选，点按改按声调")
    return f"nve ˊˊ丶 筛空 → × {back[:3]}"


@case("PY-186", mutates="learn")
def py186(d):
    """offering what comes next, the expanded page's bar has no key; typing again, it has them"""
    d.type("ni")
    d.space()
    d.cands()
    d.tap(d.screen().find(desc="展开候选词列表", where="ime").c)
    time.sleep(0.8)
    predicting = d.screen().find(desc="只列单字：关", where="ime")
    check(predicting is None, "联想的展开页底栏上有「全」")
    d.tap(d.screen().find(desc="隐藏候选词列表", where="ime").c)
    time.sleep(0.6)
    d.type("hao")
    d.tap(d.screen().find(desc="展开候选词列表", where="ime").c)
    time.sleep(0.8)
    check(d.screen().find(desc="只列单字：关", where="ime") is not None, "打 hao 展开后底栏上没有「全」")
    return "联想时底栏空，打字时有键"


case("PY-187", needs="manual:键上划的笔画和底栏点的叠在一起、逐字打 zhongguoren 丨丨丿：键上划笔画要人手画")(lambda d: None)


@case("PY-347", mutates=True)
def py347(d):
    """逐字: 中国 picked of 丨 丨 丿 leaves 丿 on what is left, ⌫ gives the pick and its two strokes back"""
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    choose(d, "笔画筛选方式", "逐字")
    d.open_page("text")
    d.clear()
    d.type("zhongguoren", after=0.6)
    k = d.keys(refresh=True)
    (x, y), across = k["y"], k["u"][0] - k["y"][0]
    for dx in (0, 0, -across):
        d.swipe((x, y), (x + dx, y + across * 3 // 2), 300, after=1.0)
    drawn, c = d.preedit(), d.cands(want="中国")
    check(drawn.endswith("丨丨丿") and "中国" in c, f"划丨丨丿：编码行「{drawn}」，候选 {c[:6]}")
    d.pick("中国", after=1.0)
    left, c = d.preedit(), d.cands()
    check(left.startswith("中国") and left.endswith("丿") and "丨" not in left, f"点「中国」后编码行「{left}」")
    check("人" in c and "认" not in c and "忍" not in c, f"点「中国」后候选 {c[:6]}")
    d.shot("kb", "点「中国」后：编码行末尾还有丿，只列撇起笔的字")
    d.bksp(4)
    back = d.preedit()
    check("中" not in back and back.endswith("丨丨"), f"⌫ 四下后编码行「{back}」")
    return f"「{drawn}」→点「中国」→「{left}」{c[:3]}→⌫ 四下→「{back}」"


@case("PY-301", mutates="learn", platforms="harmony", needs="harmony:展开候选底栏")
def py301(d):
    d.type("shi")
    was, left = d.cands(), d.preedit()
    d._tap_node("expand")
    time.sleep(0.8)
    x1, y1, x2, y2 = map(int, re.findall(r"\d+", d._node("filter-bar")["bounds"]))
    # 全 笔 一 丨 丿 丶 乛 ×, as on a phone just set up: 笔 turns it to the tones
    d._click(int(x1 + (x2 - x1) * 1.5 / 8), (y1 + y2) // 2)
    time.sleep(0.8)
    # ˋ: 全 调 ˉ ˊ ˇ ˋ ×, eight columns, the tones 1.25 wide each
    d._click(int(x1 + (x2 - x1) * 6.375 / 8), (y1 + y2) // 2)
    time.sleep(0.8)
    c, p, page = d.cands(), d.preedit(), d._node("page-grid")
    check("十" in was and "十" not in c and "是" in c, f"点四声前 {was[:6]}，后 {c[:6]}")
    check(p != left and page is not None and d.field_text() == "", f"拼音行「{left}」→「{p}」，页还开着 {page is not None}，框里「{d.field_text()}」")
    d.pick("是")
    check(d.field_text() == "是", f"点「是」后框里「{d.field_text()}」")
    return f"{was[:3]} → {c[:3]}，「{left}」→「{p}」"



@case("PY-310")
def py310(d):
    d.type("xi")
    d.cands()
    sep = d.keys(refresh=True).get("分词")
    if sep is None:
        raise Blocked("打 xi 后 ⇧ 的位置没有分词")
    d.tap(sep, after=0.5)
    once = d.preedit()
    d.tap(sep, after=0.5)
    twice = d.preedit()
    d.press("bksp", after=0.5)
    back = d.preedit()
    d.tap(sep, after=0.5)
    d.type("an", after=0.8)
    whole, c = d.preedit(), d.cands(want="西安")
    check(once.endswith("'") and twice == once, f"点分词后「{once}」，再点「{twice}」")
    check(not back.endswith("'") and back.replace(" ", "") == "xi", f"⌫ 后「{back}」")
    check(whole.replace(" ", "") == "xi'an" and "西安" in c, f"分词再 an：「{whole}」，候选 {c[:4]}")
    return f"「{once}」→ 再点「{twice}」→ ⌫「{back}」→「{whole}」"


def symbol_candidates(d, symbols):
    """PY-311's steps, [symbols] turning 符号候选 on or off"""
    symbols(True)
    d.type("sheshidu")
    c = d.cands(want="℃")
    check(first(c) == "摄氏度" and "℃" in c[2:8] and "°C" in c[2:8], f"sheshidu 的候选 {c[:8]}")
    d.pick("℃")
    d.expect_field("℃")
    d.type("budengyu")
    s = d.cands(want="≠")
    check(first(s) == "不等于" and "≠" in s[2:8], f"budengyu 的候选 {s[:8]}")
    d.clear()
    # 大于 need not be first: among the first five is enough
    d.type("dayu")
    g = d.cands(want="＞")
    # 大于 first shows nothing of the first-five rule; the rest of the case still runs
    dayu = "（大于第一，看不出前五个的规则）" if first(g) == "大于" else ""
    check("＞" in g[2:8], f"dayu 的候选 {g[:8]}")
    d.clear()
    symbols(False)
    d.type("sheshidu")
    off = d.cands()
    check("℃" not in off[:10], f"关掉后 sheshidu 的候选 {off[:8]}")
    return f"sheshidu {c[:5]}；budengyu {s[:5]}；dayu {g[:6]}{dayu}；关掉后 {off[:4]}"


@case("PY-311", mutates=True)
def py311(d):
    def symbols(on):
        home(d, "通用输入")
        d.switch("符号候选", on)
        d.open_page("text")
        d.clear()
    return symbol_candidates(d, symbols)


@case("PY-312", mutates=True, platforms="harmony")
def py312(d):
    return symbol_candidates(d, lambda on: d.switch("engine/Symbols", on))


def aux_code_on(d, option="自然码"):
    """通用输入 → 拼音 → 辅助码 set to option, then the test page"""
    home(d, "通用输入")
    choose(d, "辅助码", option)
    d.open_page("text")


def aux_button(d):
    return d.screen().find(desc="辅助码", where="ime")


@case("PY-340", mutates=True, visual=True)
def py340(d):
    """自然码's 镇 jv: 形 lit, the letters filter by the first character, ⌫ takes a letter then the code"""
    d.type("zhen")
    check(aux_button(d) is None, "辅助码关着时候选栏有「形」")
    d.clear()
    aux_code_on(d)
    d.type("zhen")
    was = d.cands()
    n = aux_button(d)
    if n is None:
        raise Blocked("开了辅助码，打 zhen 后候选栏没有「形」")
    d.shot("kb", "形：和 分词、⌫ 同色的圆角小块，字比候选小")
    d.tap(n.c, 0.8)
    p0 = d.preedit()
    d.shot("kb", "点了 形：换成回车键的颜色")
    d.type("j")
    j, pj = d.cands(), d.preedit()
    d.type("v")
    jv, pjv = d.cands(), d.preedit()
    d.press("bksp")
    d.press("bksp")
    back, pback = d.cands(), d.preedit()
    d.press("bksp")
    out = d.preedit()
    d.tap(aux_button(d).c, 0.8)
    d.type("j")
    kept = d.cands()
    d.space()
    t = d.field_text()
    check(p0.endswith("·") and pj.endswith("·j") and pjv.endswith("·jv"), f"编码行 「{p0}」「{pj}」「{pjv}」")
    check("真" in was and "真" not in j and "侦" not in j and "镇" in j and "针" in j, f"打 j 前 {was[:6]}，后 {j[:6]}")
    check(jv[:1] == ["镇"], f"打 jv 后 {jv[:4]}")
    check(back[:3] == was[:3] and pback.endswith("·"), f"删完字母 {back[:3]}，编码行「{pback}」")
    check(out == "zhen", f"再按 ⌫ 编码行「{out}」")
    check(t == kept[0] and t != "真", f"空格上屏「{t}」，j 留下 {kept[:3]}")
    return f"{was[:3]} → j {j[:3]} → jv {jv[:3]}；上屏「{t}」"


@case("PY-341", mutates=True)
def py341(d):
    """on the 18 keys a key's every letter counts"""
    aux_code_on(d)
    gear(d, "拼音")
    choose(d, "键盘", "18 键")
    d.open_page("text")
    grouped_keys(d, "z h we bn")
    was = d.cands()
    n = aux_button(d)
    if n is None:
        raise Blocked("18 键打 zhen 后候选栏没有「形」")
    d.tap(n.c, 0.8)
    grouped_keys(d, "jk")
    jk, p = d.cands(), d.preedit()
    d.shot("kb", "18 键 zhen 点形再点 jk：编码行 zhen ·j")
    d.clear()
    check(p.endswith("·j"), f"18 键点 jk 后编码行「{p}」")
    check("真" in was and "真" not in jk and "镇" in jk, f"18 键点 jk 前 {was[:6]}，后 {jk[:6]}")
    return f"18 键 jk {jk[:3]}，编码行「{p}」"


@case("PY-384", base="B0-九键", mutates=True, visual=True)
def py384(d):
    """nine keys: 形, then the keys of 镇's j and v"""
    aux_code_on(d)
    t9 = script("03-t9").t9
    t9(d, "9436")
    was = d.cands()
    n = aux_button(d)
    if n is None:
        raise Blocked("九键打 9436 后候选栏没有「形」")
    d.tap(n.c, 0.8)
    d.shot("kb", "九键点了 形：候选上方写字母")
    t9(d, "5")
    one, p1 = d.cands(), d.preedit()
    t9(d, "8")
    two, p2 = d.cands(), d.preedit()
    d.shot("kb", "九键 形 5 8：「镇」在前，编码行 zhen ·jv")
    for _ in range(3):
        d.press("bksp")
    back = d.cands()
    check("真" in was and "真" not in one and "镇" in one, f"按 5 前 {was[:6]}，后 {one[:6]}")
    check("镇" in two[:3] and "·" in p1 and "·" in p2, f"再按 8 {two[:4]}，编码行「{p1}」「{p2}」")
    check(back[:3] == was[:3], f"⌫ 三下后 {back[:3]}，原来 {was[:3]}")
    return f"{was[:3]} → 5 {one[:3]} → 8 {two[:3]}，编码行「{p2}」"


@case("PY-385", mutates=True, visual=True)
def py385(d):
    """辅助码方式: 逐字 a letter a character, 任意字 whichever character fits"""
    def aux(way, letters):
        home(d, "通用输入")
        choose(d, "辅助码方式", way)
        d.open_page("text")
        d.clear()
        d.type("zhending")
        n = aux_button(d)
        if n is None:
            raise Blocked("打 zhending 后候选栏没有「形」")
        d.tap(n.c, 0.8)
        d.shot("kb", f"{way}：没打字母时候选上方的码")
        d.type(letters)
        c, p = _words(d.cands()), d.preedit()
        d.shot("kb", f"{way}：打了 {letters}")
        d.clear()
        return c, p
    aux_code_on(d)
    each, p = aux("逐字", "jb")
    whichever, _ = aux("任意字", "bp")
    first, _ = aux("首字", "b")
    check(each[:1] == ["镇定"] and p.endswith("·jb"), f"逐字 jb {each[:4]}，编码行「{p}」")
    check("镇定" in whichever, f"任意字 bp {whichever[:4]}")
    check("镇定" not in first, f"首字 b {first[:4]}")
    return f"逐字 {each[:2]}，任意字 {whichever[:2]}，首字 {first[:2]}"


case("PY-386", needs="manual:三种筛选方式的声调、笔画要在展开候选的底栏上点")(lambda d: None)


def _words(c):
    return [x.split(" ")[0] for x in c]


@case("PY-343", mutates="learn")
def py343(d):
    # an emoji among the sentences (🙋 for 我) is one code point but no 单字
    def single(c):
        return next((i for i, t in enumerate(c) if len(t) == 1 and "一" <= t <= "鿿"), len(c))
    d.type("wozhidao")
    before = _words(d.all_cands())
    # only the pinyin: a commit taken back by ⌫ would not be learned
    d.bksp(8)
    for _ in range(2):
        d.type("wo")
        d.pick("我")
        d.type("zhidao")
        d.pick("指导")
        d.type(".")
    d.type("wozhidao")
    after = _words(d.all_cands())
    check(after[:1] == ["我指导"] and "我知道" in after, f"两次「指导」后 wozhidao：{after[:8]}")
    check(single(after) - single(before) <= 2, f"第一个单字从第 {single(before) + 1} 个到第 {single(after) + 1} 个：{after[:10]}")
    y = next((t for t in _words(d.cands()) if len(t) >= 3 and "指导" not in t), None)
    if y is None:
        raise Blocked(f"候选栏上没有不带「指导」的整句：{d.cands()}")
    d.long_pick(y)
    d.tap_text("固定首位", where="all", scroll=False, after=0.8)
    d.bksp(8)
    d.type("wozhidao")
    pinned = _words(d.cands())
    check(pinned[:2] == [y, "我指导"], f"固定「{y}」后 wozhidao：{pinned[:6]}")
    return f"wozhidao {before[:3]} → {after[:3]}；固定「{y}」后 {pinned[:3]}"


@case("PY-344", mutates="learn")
def py344(d):
    d.type("guoxian")
    before = _words(d.cands())
    d.bksp(7)
    # read guo xi, not the front of guo xian: also offered on guo'xi', where the last syllable is whole
    d.type("guo")
    d.cands()
    sep = d.keys(refresh=True).get("分词")
    if sep is None:
        raise Blocked("打 guo 后 ⇧ 的位置没有分词")
    d.tap(sep, after=0.5)
    d.type("xi")
    d.tap(sep, after=0.5)
    whole = set(_words(d.cands()))
    d.clear()
    d.type("guoxi")
    x = next((t for t in _words(d.cands())[1:] if len(t) == 2 and t in whole), None)
    if x is None:
        raise Blocked(f"guoxi 的候选栏上第一个以外没有读 guo xi 的两字词：{d.cands()}（guo'xi' 上有 {sorted(whole)[:8]}）")
    d.long_pick(x)
    d.tap_text("固定首位", where="all", scroll=False, after=0.8)
    d.bksp(5)
    d.type("guoxian")
    after = _words(d.cands())
    check(after[:1] == before[:1], f"固定「{x}」后 guoxian 第一个 {after[:3]}，之前 {before[:3]}")
    d.bksp(7)
    d.type("guo")
    d.cands()
    d.tap(sep, after=0.5)
    d.type("xi")
    d.tap(sep, after=0.5)
    d.type("an")
    split = _words(d.cands())
    check(split[:1] and split[0].startswith(x), f"固定「{x}」后 guo'xi'an：{split[:4]}（预编辑「{d.preedit()}」）")
    return f"「{x}」固定：guoxian {after[:2]}，guo'xi'an {split[:2]}"


@case("PY-345", base="B0-设置", mutates=True)
def py345(d):
    words = script("13-words")
    words.add_word(d, "油墨后")
    # a hand-added word with homophones (幽默, 油墨 on youmo) is not kept; pinned, it is
    words.add_word(d, "有膜")
    d.open_page("text")
    d.type("youmo")
    if "有膜" not in _words(d.cands()):
        raise Blocked(f"加了「有膜」后 youmo 的候选栏上没有它：{d.cands()}")
    d.long_pick("有膜")
    d.tap_text("固定首位", where="all", scroll=False, after=0.8)
    d.bksp(5)
    d.type("youmo")
    pinned = _words(d.cands())
    d.bksp(5)
    d.type("youmohou")
    c = _words(d.cands())
    d.clear()
    check(c[:1] == ["油墨后"] and pinned[:1] == ["有膜"], f"加了「油墨后」、固定「有膜」后 youmo {pinned[:3]}，youmohou {c[:4]}")
    if len(c) < 2 or not c[1].startswith("有膜"):
        # 油墨后 over the whole input overlaps the pin, and each sentence read you mo|hou
        # settles to it (有膜 gives way), so no sentence with 有膜 is put in; pins whose words are not over the whole
        # input (老师 + 过人 on laoshizhongguoren, 老师 + 到了 on laoshizhidaole) leave the list as read: the beam holds
        # no sentence split as the second needs. The rule is asserted on fixture data (see the .md)
        raise Blocked(f"真实数据造不出两个不重叠、本来第一只带一个的照用词：youmohou {c[:4]}")
    return f"youmohou {c[:3]}"


case("PY-372", needs="manual:删除固定过的词、撤销、重启后再打；规则由 Rust 的测试断言")(lambda d: None)


def _tap_syllable(d, text):
    """tap [text] in the code row, by what a screen reader is told of it"""
    n = next((n for n in d.screen().ime() if n.desc.startswith(f"{text}，第 ")), None)
    if not n:
        raise Blocked(f"编码行里没有 {text}：{d.preedit()}")
    d.tap(n.c, 0.8)


def _code(d):
    """the code as typed, the cursor drawn in it and the blanks between syllables left out"""
    return re.sub(r"[|' ]", "", d.preedit())


def _alone(cands):
    return cands and all(len(first([c])) == 1 for c in cands)


def _tap_end(d):
    end = d.screen().find(rid="code_row_end", where="ime")
    check(end and end.b[2] - end.b[0] >= 48, f"放大的编码行右边没有回整句的空处：{end and end.b}")
    d.tap(end.c, 0.8)


@case("PY-430", mutates="learn", visual=True)
def py430(d):
    lc = script("18-lifecycle")
    lc.testbed_in_field(d, "types", "text")
    d.type("nihaoma")
    whole = d.cands()

    def tap(low, high):
        f = next(x for x in d.screen().app() if x.rid == "text" and x.pkg == lc.TESTBED)
        for i in range(1, 40):
            d.tap((f.b[0] + i * int(6 * d.dpx()), (f.b[1] + f.b[3]) // 2), 0.6)
            st = lc.tb(d, "text")
            if low <= st.get("selStart", -1) <= high:
                return st
        raise Blocked(f"点不到第 {low}–{high} 位")
    st = tap(4, 5)
    listed = d.cands()
    check(st.get("text") == "ni hao ma" and (st.get("compStart"), st.get("compEnd")) == (0, 9), f"点 hao 后框「{st.get('text')}」")
    check(_alone(listed), f"点 hao 后候选 {listed[:5]}")
    d.shot("app", "框里的 hao 有底色")
    one = first([c for c in listed[1:] if len(c) == 1])
    d.pick(one)
    time.sleep(0.6)
    t = lc.tb(d, "text").get("text") or ""
    check(t.replace(" ", "") == f"ni{one}ma", f"选「{one}」后框「{t}」")
    d.shot("app", f"只有中间变成「{one}」")
    changed = d.cands()
    tap(len(t) - 1, len(t) - 1)
    check(_alone(d.cands()), f"点 ma 后候选 {d.cands()[:5]}")
    tap(len(t), len(t))
    check(d.cands()[:1] == changed[:1] and changed[:1] != whole[:1], f"点末尾后 {d.cands()[:2]}，原来 {changed[:2]}")
    d.space()
    time.sleep(0.6)
    t = lc.tb(d, "text").get("text") or ""
    check(len(t) == 3 and t[1] == one, f"空格后框「{t}」")


@case("PY-420", base="B0-九键", mutates="learn", visual=True)
def py420(d):
    t9 = script("03-t9").t9
    d.open_page("text")
    t9(d, "6442662")
    whole = d.cands()
    check(_code(d) == "nihaoma", f"编码行 {d.preedit()}")
    _tap_syllable(d, "hao")
    listed = d.cands()
    check(_alone(listed) and _code(d) == "nihaoma", f"点 hao 后 {d.preedit()}：{listed[:5]}")
    s = d.screen()
    column = [t for t in ("gao", "gan", "han") if s.find(text=t, where="ime") or s.find(desc=t, where="ime")]
    check(len(column) == 3, f"左边一列只有 {column}")
    d.shot("kb", "点 hao：标出 hao，左边一列是它的读法，候选是它的字")
    gao = s.find(text="gao", where="ime") or s.find(desc="gao", where="ime")
    d.tap(gao.c, 0.8)
    check(_code(d) == "nigaoma", f"点 gao 后 {d.preedit()}")
    d.shot("kb", "定成 gao：前后不动，候选回到整句")
    _tap_syllable(d, "gao")
    _tap_end(d)
    check(d.cands()[:1] != listed[:1] and not _alone(d.cands()[:1]), f"点末尾空处后 {d.cands()[:3]}")
    _tap_syllable(d, "gao")
    one = first([d.cands()[2]])
    d.pick(d.cands()[2])
    check(_code(d) == f"ni{one}ma", f"选「{one}」后 {d.preedit()}")
    d.shot("kb", f"只有中间定成「{one}」")
    d.space()
    t = d.field_text()
    d.clear()
    check(len(t) == 3 and t[1] == one, f"上屏「{t}」")
    # longer than the row: it scrolls, and past its end is still there to tap
    t9(d, "6442662" * 4)
    whole_long = d.cands()
    s = d.screen()
    row = d.code_row(s)
    read = [n for n in s.ime() if "个音节" in n.desc and n.b[0] >= row.b[0] and n.b[2] <= row.b[2]]
    check(read, "长编码行里没有看得见的音节")
    d.tap(read[-1].c, 0.8)
    check(_alone(d.cands()), f"长编码点 {read[-1].desc} 后 {d.cands()[:5]}")
    d.shot("kb", "一行放不下的编码：点中的音节标出来，右边留着回整句的空处")
    _tap_end(d)
    check(d.cands()[:1] == whole_long[:1], f"长编码点末尾空处后 {d.cands()[:2]}，原来 {whole_long[:2]}")
    d.clear()
    d.rotate(1)
    try:
        t9(d, "6442662")
        _tap_syllable(d, "hao")
        check(_alone(d.cands()), f"横屏点 hao 后 {d.cands()[:5]}")
        d.shot("kb", "横屏点 hao")
        d.clear()
    finally:
        d.rotate(0)
    return f"{whole[0]} → {t}"


@case("PY-421", base="B0-九键", mutates="learn")
def py421(d):
    t9 = script("03-t9").t9
    d.open_page("text")
    t9(d, "6442662")
    _tap_syllable(d, "hao")
    s = d.screen()
    d.tap((s.find(text="gao", where="ime") or s.find(desc="gao", where="ime")).c, 0.8)
    _tap_syllable(d, "ma")
    d.pick(d.cands()[0])
    seen = [_code(d)]
    for _ in range(2):
        d.bksp(1)
        seen.append(_code(d))
    check(seen[0].startswith("nigao") and seen[0] != "nigaoma" and seen[1:] == ["nigaoma", "nihaoma"], f"{seen}")
    d.bksp(1)
    check(len(_code(d)) == 6, f"再按 ⌫ 后 {d.preedit()}")
    d.clear()


@case("PY-422", base="B0-九键", mutates="learn")
def py422(d):
    t9 = script("03-t9").t9
    d.open_page("text")
    t9(d, "6442662")
    _tap_syllable(d, "hao")
    d.pick(d.cands()[1])
    fixed = _code(d)
    d.rotate(1)
    try:
        turned = _code(d)
    finally:
        d.rotate(0)
    d.clear()
    check(fixed != "nihaoma" and turned == fixed, f"转屏前 {fixed}，后 {turned}")


case("PY-423", needs="manual:读屏的念法要人听；各音节的节点和点击由 FloatingCodeStripUatTest.aScreenReaderReachesEachSyllable 断言")(lambda d: None)
case("PY-424", needs="jvm:core pinyin_typing::marked 的 one_backspace_takes_back_the_character_and_the_next_its_reading")(lambda d: None)
case("PY-427", needs="jvm:core pinyin_typing::marked 的 a_change_after_a_piece_picked_leaves_what_was_chosen_under_it")(lambda d: None)
case("PY-425", needs="jvm:core pinyin_typing::marked 的 what_is_chosen_or_taken_already_costs_no_backspace_again")(lambda d: None)
case("PY-437", needs="jvm:core pinyin_typing::mixed 的 a_character_of_another_reading_changes_that_syllables_reading_alone")(lambda d: None)
case("PY-438", needs="jvm:core pinyin_typing::mixed 的 a_character_held_off_the_first_page_chosen_leaves_the_rest_as_it_reads")(lambda d: None)


def _hm_words(d, n):
    """the code row's (left, top, right, bottom) and the [n] stretches of letters drawn in it, (left, right) each: px"""
    node = d._node("preedit")
    check(node, "没有编码行")
    row = [int(v) for v in re.findall(r"-?\d+", node["bounds"])[:4]]
    im = script("19-motion-notices")._hm_screen(d).convert("L").crop(row)
    ink = [x for x in range(im.width) if im.crop((x, im.height // 4, x + 1, im.height * 3 // 4)).getextrema()[0] < 110]
    gaps = sorted(sorted(zip(ink, ink[1:]), key=lambda g: g[0] - g[1])[:n - 1])
    ends = [ink[0]] + [x for g in gaps for x in g] + [ink[-1]]
    return row, [(row[0] + a, row[0] + b) for a, b in zip(ends[::2], ends[1::2])]


@case("PY-429", base="B0-九键", mutates="learn", platforms="harmony", needs="harmony:画的编码行", covers="PY-420", visual=True)
def py429(d):
    for base, keys in (("B0-九键", "6442662"), ("B0", "nihaoma")):
        if base == "B0":
            d.reach("B0", "text")
        for i, syllable in enumerate(("ni", "hao", "ma")):
            d.step(f"{base} 小行第一下点 {syllable}")
            for c in keys:
                d.press(c)
            time.sleep(1)
            small, words = _hm_words(d, 3)
            vp = (small[3] - small[1]) / 24
            d._click(sum(words[i]) // 2, (small[1] + small[3]) // 2)
            time.sleep(1)
            check(_alone(d.cands()) and "|" in d.preedit(), f"{d.preedit()}：{d.cands()[:4]}")
            grown, words = _hm_words(d, 3)
            check(grown[3] - grown[1] > small[3] - small[1], f"编码行没有放大：{small} → {grown}")
            node = d._node("code-syllable-mark")
            check(node, f"没有标出 {syllable}")
            mark = [int(v) for v in re.findall(r"-?\d+", node["bounds"])]
            check(abs(mark[0] - words[i][0]) <= 2.5 * vp and abs(mark[2] - words[i][1]) <= 2.5 * vp,
                  f"底色 {mark[0]}–{mark[2]}，{syllable} 画在 {words[i][0]}–{words[i][1]}")
            d.shot("kb", f"{base}：小行第一下点 {syllable}，底色正在它下面")
            one = first([d.cands()[1]])
            d.pick(d.cands()[1])
            time.sleep(0.5)
            check(one in d.preedit() and not d._node("code-syllable-mark"), f"选「{one}」后 {d.preedit()}，底色还在")
            d.shot("kb", f"{base}：选「{one}」后行缩回，没有底色")
            d.space()
            t = d.field_text()
            check(len(t) == 3 and t[i] == one, f"选「{one}」后上屏「{t}」")
            d.clear()

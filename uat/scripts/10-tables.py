"""uat/10-tables.md (B0-五笔 and the other tables). The .md is the source of truth; each function
follows its case's 前提/操作/预期."""
import statistics
import time

from uat import (Blocked, add_im, block_candidate, case, check, gear, home, script)


def word(c):
    return c.split(" ")[0]


def words(cs):
    return [word(c) for c in cs]


def on_page(d, label):
    d.open_page("text")
    d.switch_im(label)


@case("TBL-01", base="B0-五笔", mutates="learn", platforms="android,ios,harmony")
def tbl01(d):
    d.type("q")
    d.cands()
    d.space()
    d.type("w")
    d.cands()
    d.space()
    t = d.field_text()
    check(t == "我人", f"框里「{t}」")
    return f"「{t}」"


def bar_key(d, desc):
    n = d.screen().find(desc=desc, where="ime")
    if n is None:
        raise Blocked(f"展开候选底栏上没有「{desc}」")
    d.tap(n.c)
    time.sleep(0.8)


def expand(d):
    d.tap(d.screen().find(desc="展开候选词列表", where="ime").c)
    time.sleep(0.8)


@case("TBL-93", base="B0-五笔", mutates="learn")
def tbl93(d):
    """单 on, the code full: the next key commits 单's first and the next code lists all"""
    d.type("wqv")
    typed = words(d.cands())
    expand(d)
    bar_key(d, "只列单字：关")
    lone = words(d.cands())
    check(lone and len(lone[0]) == 1 and lone[0] != typed[0], f"全 {typed[:4]}，单 {lone[:4]}")
    d.tap(d.screen().find(desc="隐藏候选词列表", where="ime").c)
    time.sleep(0.6)
    d.type("a")
    t, p = d.field_text(), d.preedit()
    check(t == lone[0] and p == "a", f"点 a 后框里「{t}」（单的第一个「{lone[0]}」），编码行「{p}」")
    expand(d)
    check(d.screen().find(desc="只列单字：关", where="ime") is not None, "下一码底栏不是「全」")
    return f"全 {typed[0]}，单 {lone[0]} → a 上屏「{t}」"


@case("TBL-94", base="B0-五笔", mutates="learn", visual=True)
def tbl94(d):
    """a table's bar: 全, the five strokes, ×; no 调/笔"""
    d.type("wqv")
    d.cands()
    expand(d)
    d.shot("kb", "五笔展开候选底栏：全 的字比候选小，五个笔画在键的上下正中")
    s = d.screen()
    has = [desc for desc in ("只列单字：关", "横", "折", "清空声调和笔画") if s.find(desc=desc, where="ime")]
    tones = [desc for desc in ("按声调筛选，点按改按笔画", "按笔画筛选，点按改按声调", "一声") if s.find(desc=desc, where="ime")]
    check(len(has) == 4 and not tones, f"底栏有 {has}，调/声调 {tones}")
    return f"底栏 {has}"


def offer(d, want, note):
    """the notice strip's question after the pause, about the one word [want] (its code after it), shot"""
    s = d.wait(lambda x: x if x.find(contains="要记住『", where="all") or x.find(text="记住哪个？", where="all") else None,
               timeout=5, step=0.2, what="提示条「要记住…吗？」")
    d.shot("full", note)
    text, _, code = want.partition(" ")
    asked = f"要记住『{text}』吗？" + (f"编码 {code}" if code else "")
    q = s.find(text=asked, where="all")
    check(q is not None, f"提示条不是「{asked}」：{[t for t in s.texts(where='all') if '记住' in t]}")
    check(s.find(text="记住", where="all") is not None, "提示条上没有按钮「记住」")
    return asked


def remember(d):
    """tap 记住: kept, the strip says so with 撤销"""
    n = d.screen().find(text="记住", where="all")
    if not n:
        raise Blocked("提示条上没有按钮「记住」")
    d.tap(n.c, 0.4)
    return d.wait(lambda x: x if x.find(contains="记住了", where="all") else None, timeout=3, step=0.2,
                  what="提示条「记住了」")


def wang_xiao_ming(d):
    d.type("ig ih je ")
    d.expect_field("汪小明")


@case("TBL-11", base="B0-五笔", mutates="learn", clean=True)
def tbl11(d):
    wang_xiao_ming(d)
    offered = offer(d, "汪小明 iije", "逐字打出「汪小明」停一下：提示条「要记住『汪小明』吗？编码 iije」| 记住")
    said = [t for t in remember(d).texts(where="all") if "记住了" in t]
    d.shot("full", "点了以后：记住了『汪小明』，带撤销")
    check(any("五笔" in t and "iije" in t for t in said), f"记住后的提示 {said}")
    d.expect_field("汪小明")
    d.type(",iije")
    # not first till picked again (TBL-11d): past the bar's few, in the list
    c = words(d.all_cands())
    check("汪小明" in c, f"iije 的候选 {c[:12]}")
    return f"给出 {offered}；{said}；iije 里第 {c.index('汪小明') + 1} 个"


@case("TBL-11c", base="B0-五笔", mutates="learn", clean=True)
def tbl11c(d):
    wang_xiao_ming(d)
    offer(d, "汪小明 iije", "给出「汪小明」")
    s = remember(d)
    undo = s.find(text="撤销", where="all")
    check(undo is not None, f"记住后的提示没有撤销：{s.texts(where='all')[:8]}")
    d.tap(undo.c, 0.8)
    d.expect_field("汪小明")
    d.clear()
    d.type("iije")
    c = words(d.cands())
    check("汪小明" not in c, f"撤销后 iije 还有「汪小明」：{c[:6]}")
    d.clear()
    d.type("qgyi")
    d.cands(want="鲸")
    d.pick("鲸")
    d.type("lfqv")
    if d.field_text() != "鲸园":
        d.space()
    d.expect_field("鲸园")
    offer(d, "鲸园 qglf", "给出「鲸园 qglf」")
    remember(d)
    d.clear()
    d.type("qglf")
    kept = words(d.cands(want="鲸园"))
    check("鲸园" in kept, f"记住后 qglf 的候选 {kept[:6]}")
    menu = d.long_pick("鲸园")
    d.shot("full", "长按记住的「鲸园」：有删除")
    check("删除" in menu, f"长按菜单 {[t for t in menu if len(t) < 10][:12]}")
    d.tap_text("删除", where="all", scroll=False, after=0.3)
    s = d.wait(lambda x: x if x.find(text="撤销", where="all") else None, timeout=3, step=0.2, what="删除后的撤销")
    deleted = [t for t in s.texts(where="all") if "删除" in t]
    d.shot("full", "删除后的提示条，带撤销")
    d.tap(s.find(text="撤销", where="all").c, 0.8)
    d.clear()
    d.type("qglf")
    again = words(d.cands(want="鲸园"))
    check("鲸园" in again, f"撤销删除后 qglf 的候选 {again[:6]}")
    return f"撤销后 iije {c[:3]}；删除提示 {deleted}；撤销后 qglf {again[:4]}"


@case("TBL-11g", base="B0-五笔", mutates="learn", clean=True)
def tbl11g(d):
    d.step("删回去")
    # no pause: an offer seen in the field would not be given again in the second part
    d.type("ig ih je " * 3)
    d.bksp(7)
    d.type("je ")
    d.expect_field("汪小明", msg="九个字删回两个再打「明」，框里「{got}」")
    time.sleep(2.0)
    s = d.screen()
    whole = [t for t in s.texts(where="all") if t.startswith("汪小明 ")]
    d.shot("full", "删回去以后：不给「汪小明」")
    check(not whole, f"删回去以后提示条给了 {whole}")
    d.step("九个字")
    d.clear()
    d.type("ig ih je " * 3)
    d.expect_field("汪小明" * 3)
    offered = offer(d, "汪小明 iije", "打满九个字停下：只给最后的「汪小明 iije」")
    return f"删回去以后不给汪小明；九个字给出 {offered}"


@case("TBL-11h", base="B0-五笔", mutates="learn", clean=True)
def tbl11h(d):
    wang_xiao_ming(d)
    offer(d, "汪小明 iije", "给出「汪小明」")
    rest = remember(d).find(text="撤销", where="all")
    check(rest is not None, "记住后的提示没有撤销")
    globe = d.keys()["globe"]
    # in one go, to tap while the switch's 「拼」 tag is up (a second): it must leave the strip where it was
    shot = "/data/local/tmp/uat-11h.png"
    d.sh(f"input tap {globe[0]} {globe[1]}; sleep 0.1; screencap -p {shot}; input tap {rest.c[0]} {rest.c[1]}")
    d.shot("full", "切到拼音后：「拼」的小标签出来，提示条还在原处，带撤销", png=d.adb("exec-out", "cat", shot, binary=True))
    d.sh(f"rm {shot}")
    d._keys = None
    time.sleep(0.8)
    check("拼音" in d.im_label(), f"地球键没切到拼音：{d.im_label()}")
    d.expect_field("汪小明")
    d.switch_im("五笔")
    d.clear()
    d.type("iije")
    c = words(d.cands())
    check("汪小明" not in c, f"切到拼音撤销后回五笔，iije 还有「汪小明」：{c[:6]}")
    return f"切到拼音撤销，回五笔 iije {c[:3]}"


@case("TBL-11i", base="B0-设置", mutates=True, clean=True)
def tbl11i(d):
    add_im(d, "五笔")
    d.open_settings()
    d.goto("通用输入")
    d.switch("空格上屏联想词", True)
    # the default theme draws a first choice as any other without it
    kb = script("02-keyboard")
    kb.first_block(d, True)
    on_page(d, "五笔")

    def space_takes(before, note):
        time.sleep(1.0)
        shown = words(d.cands())
        d.shot("kb", note)
        if not shown:
            raise Blocked(f"「{before}」后没有联想")
        drawn = kb.blocks(d)
        check(drawn[0] and not any(drawn[1:]), f"「{before}」后画成首选的不是第一个联想词：{drawn}")
        d.space()
        want = before + shown[0]
        d.expect_field(want, msg=f"空格后框里「{{got}}」，不是「{want}」（联想 {shown[:3]}）")
        return want

    d.step("记住以后")
    wang_xiao_ming(d)
    offer(d, "汪小明 iije", "给出「汪小明」")
    remember(d)
    kept = space_takes("汪小明", "点了记住：第一个联想词画成首选的样子")
    d.step("撤销以后")
    d.clear()
    d.type("qgyi")
    d.cands(want="鲸")
    d.pick("鲸")
    d.type("lfqv")
    if d.field_text() != "鲸园":
        d.space()
    d.expect_field("鲸园")
    offer(d, "鲸园 qglf", "给出「鲸园 qglf」")
    s = remember(d)
    undo = s.find(text="撤销", where="all")
    check(undo is not None, f"记住后的提示没有撤销：{s.texts(where='all')[:8]}")
    d.tap(undo.c, 0.8)
    d.expect_field("鲸园")
    undone = space_takes("鲸园", "点了撤销：第一个联想词画成首选的样子")
    return f"记住后空格「{kept}」，撤销后空格「{undone}」"


@case("TBL-11d", base="B0-设置", mutates=True)
def tbl11d(d):
    add_im(d, "五笔")
    gear(d, "五笔")
    d.switch("调频", True)
    on_page(d, "五笔")
    wang_xiao_ming(d)
    offer(d, "汪小明 iije", "给出「汪小明」")
    remember(d)
    d.type(",iije")
    once = words(d.all_cands())
    check("汪小明" in once and once[0] != "汪小明", f"记住后第一次 iije {once[:6]}")
    d.pick("汪小明")
    d.type(",iije")
    twice = words(d.cands(want="汪小明"))
    d.shot("kb", "记住后再选一次：iije 第一个是「汪小明」")
    check(twice[0] == "汪小明", f"再选一次后 iije {twice[:4]}")
    return f"iije 记住后 {once[:3]}，再选一次后 {twice[:3]}"


@case("TBL-11e", base="B0-五笔拼音", mutates="learn", clean=True)
def tbl11e(d):
    d.type("qgyi")
    d.cands(want="鲸")
    d.pick("鲸")
    d.type("yuan")
    d.cands(want="园")
    d.pick("园")
    d.expect_field("鲸园")
    offered = offer(d, "鲸园 qglf", "五笔拼音：拼音打出的「园」也算，提示条「要记住『鲸园』吗？编码 qglf」| 记住")
    return f"给出 {offered}"


@case("TBL-11f", base="B0-二笔", mutates="learn", clean=True)
def tbl11f(d):
    d.type("wch xd ms ")
    d.expect_field("汪小明")
    offered = offer(d, "汪小明 wcxm", "二笔：提示条「要记住『汪小明』吗？编码 wcxm」| 记住")
    return f"给出 {offered}"


@case("TBL-47a", base="B0-五笔", mutates="learn", visual=True)
def tbl47a(d):
    k = d.keys(refresh=True)
    check("shift" in k, f"五笔键盘没有 ⇧：{sorted(k)[:40]}")
    check("拼" not in k, "五笔键盘上还有「拼」")
    d.press("shift", after=0.4)
    d.shot("kb", "五笔点 ⇧：字母键上是大写字母")
    d.type("a")
    d.expect_field("A")
    d.type("ig")
    check("shift" in d.keys(refresh=True), "打着编码时 ⇧ 不见了")
    d.press("shift", after=0.4)
    d.type("a")
    got = d.expect_field("A汪A")
    return f"框里「{got}」"


def jing_yuan(d, order_by_use=None):
    """鲸园 added by hand, 五笔 on the test page (调频 set first when given)"""
    add_im(d, "五笔")
    if order_by_use is not None:
        gear(d, "五笔")
        d.switch("调频", order_by_use)
    script("13-words").add_word(d, "鲸园", "jing yuan")
    on_page(d, "五笔")


def qglf(d):
    """q g l f's candidates, 鲸园 among them from the first key on"""
    d.type("qglf")
    c = words(d.cands(want="鲸园"))
    check("鲸园" in c, f"框里「{d.field_text()}」，q g l f 的候选 {c[:4]}")
    return c


@case("TBL-12", base="B0-设置", mutates=True)
def tbl12(d):
    jing_yuan(d)
    c = qglf(d)
    d.shot("kb", "手动加「鲸园」后 q g l f：不上屏，候选昏天黑地、鲸园")
    check(d.field_text() == "" and c[:2] == ["昏天黑地", "鲸园"], f"框里「{d.field_text()}」，候选 {c[:4]}")
    d.space()
    d.expect_field("昏天黑地")
    script("13-words").user_lexicon(d, "手动添加的词")
    rows = [t for t in d.screen().texts() if "打不出" in t or "同码" in t]
    d.shot("full", "用户词库：鲸园那一行没有「打不出」")
    check(not rows, f"用户词库里写着 {rows}")
    return f"qglf {c[:2]}，空格上屏「昏天黑地」，词库行无提示"


@case("TBL-57", base="B0-设置", mutates=True)
def tbl57(d):
    jing_yuan(d, order_by_use=True)
    seen = []
    for text in ("鲸园", "鲸园", "昏天黑地", "昏天黑地"):
        qglf(d)
        d.pick(text)
        d.clear()
        c = qglf(d)
        check(d.field_text() == "", f"qglf 上屏了「{d.field_text()}」")
        seen.append(c[:2])
        d.clear()
    d.shot("kb", "连选两次「昏天黑地」后 qglf：它回到第一")
    want = [["昏天黑地", "鲸园"], ["鲸园", "昏天黑地"], ["鲸园", "昏天黑地"], ["昏天黑地", "鲸园"]]
    check(seen == want, f"每次选后 qglf 的前两个 {seen}")
    return f"选后依次 {seen}"


@case("TBL-58", base="B0-设置", mutates=True)
def tbl58(d):
    jing_yuan(d, order_by_use=False)
    for _ in range(3):
        qglf(d)
        d.pick("鲸园")
        d.expect_field("鲸园")
        d.clear()
    c = qglf(d)
    d.type("q")
    d.expect_field("昏天黑地")
    p = d.preedit()
    d.shot("kb", "调频关：选三次后 qglf 仍是昏天黑地在前；q 把它顶上屏")
    check(c[:2] == ["昏天黑地", "鲸园"] and p == "q", f"qglf {c[:4]}，编码栏「{p}」")
    return f"qglf {c[:2]}，打 q 上屏「昏天黑地」"


@case("TBL-59", base="B0-五笔", mutates="learn", clean=True)
def tbl59(d):
    d.type("sb je ")
    d.expect_field("李明")
    offered = offer(d, "李明 sbje", "逐字打「李明」停一下：提示条「要记住『李明』吗？编码 sbje」| 记住")
    remember(d)
    d.expect_field("李明")
    d.type(",sbje")
    d.expect_field("李明，李明")
    d.shot("kb", "记住后 s b j e 直接上屏「李明」")
    return f"给出 {offered}，记住后 sbje 上屏「李明」"


@case("TBL-12c", base="B0-设置", mutates=True, heavy=True,
      needs="release,scripted:发版时用发布包跑（UAT_BUILD=release），平时不跑：要雾凇拼音，一条三四分钟（用户 2026-10-30 定）")
def tbl12c(d):
    """frost in the base dictionary, coded for 五笔 through the merged file: typing stays, the heap too"""
    words13 = script("13-words")
    src = words13.frost(d)
    d.open_page("text")
    d.switch_im("拼音")
    base = words13.heap_base(d)
    d.adb("push", src, "/sdcard/Download/frost_dict_for_fcitx5.txt", timeout=300)
    words13.import_file(d, "frost_dict_for_fcitx5.txt", "基础词库")
    if not any("frost_dict_for_fcitx5" in r for r in words13.dictionaries(d)):
        raise Blocked("前提没到：frost 没并入基础词库")
    add_im(d, "五笔")
    on_page(d, "五笔")
    time.sleep(30.0)   # its words get their codes in the background
    d.type("jbys")
    time.sleep(0.4)
    c = words(d.all_cands())
    d.clear()
    more = []
    for code in ("gg", "wq"):
        d.type(code)
        time.sleep(0.4)
        more.append(words(d.candidates())[:3])
        d.clear()
    # coding frost for 五笔 runs past the wait above: wait for two low readings in a row before the readings
    peak, low = 0, 0
    for _ in range(30):
        h = words13.java_heap(d)
        peak = max(peak, h or 0)
        # no reading is not a low one
        low = low + 1 if h is not None and h - statistics.median(base[1:]) < words13.HEAP_RISE_KB // 2 else 0
        if low == 2:
            break
        time.sleep(3.0)
    heap = words13.heaps(d)
    rise = words13.heap_rise(base, heap)
    # the table's own three first, in whatever order; then frost's
    own = [c.index(w) if w in c else 99 for w in ("临阵磨枪", "电子文档", "电子计算机")]
    check(sorted(own) == [0, 1, 2], f"jbys 的候选 {c[:8]}（码表自己的词该在最前）")
    check(all(more), f"gg、wq 的候选 {more}")
    check(rise is not None and rise < words13.HEAP_RISE_KB, f"Java 堆 {base} → {heap} KB")
    return f"jbys：{c[:5]}；gg、wq {more}；Java 堆 {base} → {heap} KB（编码时最高 {peak} KB）"


case("TBL-43", needs="release:要 v0.4.0 装好学过词后导出的 .zip，再重置装这一版恢复；发版时手动跑")(lambda d: None)


@case("TBL-52", base="B0-五笔", mutates=True)   # 你 blocked stays blocked
def tbl52(d):
    d.type("zni")
    raw = d.cands()
    c = [x.split()[0] for x in raw if x]
    check("你" in c, f"z n i 的候选 {c[:6]}")
    # the position in the list as shown (an empty item counts), not in the filtered one
    at = next(i for i, x in enumerate(raw) if x and x.split()[0] == "你")
    menu = block_candidate(d, 1 + at, "五笔反查 z n i，长按「你」的菜单")
    check("固定首位" not in menu, "反查的菜单里有固定首位")
    d.clear()
    d.type("zni")
    again = [x.split()[0] for x in d.cands() if x]
    d.clear()
    check("你" not in again, f"屏蔽后 z n i 还有「你」：{again[:6]}")
    return f"屏蔽前 {c[:4]}，屏蔽后 {again[:4]}（设置里恢复由 JVM 管）"


def stroke_keys(d, faces):
    """the 笔画 keyboard's keys by their faces (一 丨 丿 丶 乛, and 通配/分词 while typing)"""
    for f in faces:
        if d.platform == "android":
            d.press(f)
            continue
        # 分词 and 通配 come with the board drawn once a stroke is typed, logged a moment later
        end = time.time() + 3
        while True:
            try:
                d.press(STROKE_KEYS[f])
                break
            except Blocked:
                if time.time() > end:
                    raise
                time.sleep(0.3)


# the 笔画 keys' names where the keyboard logs or labels keys by name
STROKE_KEYS = {"一": "h", "丨": "s", "丿": "p", "丶": "n", "乛": "z", "分词": "split", "通配": "any"}


@case("TBL-63", base="B0-笔画", mutates="learn", visual=True)
def tbl63(d):
    idle = d.need_keyboard().texts()
    check("*" in idle and "、" in idle and "通配" not in idle, f"空闲时的键 {idle}")
    d.shot("kb", "笔画键盘空闲：、 和 * 在键上，3×3 角上是 1–9")
    stroke_keys(d, "丨")
    typing = d.need_keyboard().texts()
    check("通配" in typing and "分词" in typing, f"打字时的键 {typing}")
    stroke_keys(d, "乛一丨")
    cs = d.cands()
    d.shot("kb", "丨乛一丨：第一个候选「中」，两个键变成「分词」「通配」")
    check(word(cs[0]) == "中", f"候选 {cs[:6]}")
    d.space()
    d.expect_field("中")
    stroke_keys(d, ["、", "*"])
    d.expect_field("中、*")
    stroke_keys(d, "一丨")
    d.cands()
    d.press("重输", after=0.6)
    d.expect_field("中、*")
    check("通配" not in d.need_keyboard().texts(), "重输后键面没变回 *")
    # 0 is the right column's, as on the nine keys: idle it types 0, typing the first candidate goes in first
    d.press("0", after=0.6)
    d.expect_field("中、*0")
    stroke_keys(d, "丨乛一丨")
    first = word(d.cands()[0])
    d.press("0", after=0.8)
    d.expect_field("中、*0" + first + "0")
    # a word not found: each character's first candidate goes in, the later strokes never dropped; a part led by 通配
    # is never composed into a word, which 0 would put in whole
    stroke_keys(d, ["丨", "乛", "一", "丨", "分词", "通配", "丿", "乛", "丨"])
    split = d.cands()
    check(split and len(word(split[0])) == 1, f"丨乛一丨'*丿乛丨 出了词，测不到逐字上屏：候选 {split[:6]}")
    d.press("0", after=0.8)
    field = d.field_text()
    check(field.startswith("中、*0" + first + "0中") and field.endswith("0") and len(field) == len("中、*0" + first + "0") + 3,
          f"打词没出词时点 0：框里「{field}」")
    return f"候选 {cs[:4]}，框里「{field}」"


def words_ready(d, timeout=10):
    """笔画's words, built off the input thread each time 笔画 comes up (about 1 s on an emulator): a lookup before
    lists characters alone and is not made again, so wait till 丨乛一'丨乛一 finds a word"""
    end = time.time() + timeout
    while True:
        stroke_keys(d, ["丨", "乛", "一", "分词", "丨", "乛", "一"])
        first = words(d.cands())[:1]
        d.clear()
        if first and len(first[0]) > 1:
            return
        if time.time() > end:
            # no candidate at all is the text pack's strokes missing; characters alone are the words never built
            if not first:
                raise Blocked(f"{timeout} s 后 丨乛一'丨乛一 没有候选（文字包的笔画数据？）")
            check(False, f"{timeout} s 后 丨乛一'丨乛一 仍只出单字：{first}")
        time.sleep(1)


@case("TBL-64", base="B0-笔画", mutates="learn")
def tbl64(d):
    words_ready(d)
    stroke_keys(d, ["丨", "乛", "一", "分词", "丨", "乛", "一"])
    cs = d.cands()
    d.shot("kb", "丨乛一 分词 丨乛一：第一个候选「中国」")
    check(word(cs[0]) == "中国", f"候选 {cs[:6]}")
    d.space()
    d.expect_field("中国")
    # the words let go as 笔画 is left are built again as it comes back
    d.switch_im("拼音")
    d.type("nihao")
    d.space()
    d.switch_im("笔画")
    words_ready(d)
    stroke_keys(d, ["丨", "乛", "一", "分词", "丨", "乛", "一"])
    again = d.cands()
    d.shot("kb", "换到拼音再换回：丨乛一 分词 丨乛一 的第一个候选仍是「中国」")
    check(word(again[0]) == "中国", f"换回后的候选 {again[:6]}")
    return f"候选 {cs[:4]}，换回后 {again[:4]}"


@case("TBL-66", base="B0-笔画", mutates="learn", clean=True)
def tbl66(d):
    stroke_keys(d, "丨乛一一")
    d.pick("日")
    stroke_keys(d, "一一丨一")
    d.pick("王")
    d.expect_field("日王")
    offer(d, "日王", "逐字打「日王」停一下：提示条「要记住『日王』吗？」| 记住，不写编码")
    remember(d)
    d.shot("full", "点了以后：「记住了『日王』，成了你的词」，带撤销")
    d.expect_field("日王")
    d.switch_im("拼音")
    d.type("riwang")
    cs = d.cands(want="日王")
    check("日王" in words(cs), f"拼音 riwang 的候选 {cs[:8]}")
    return f"拼音 riwang 候选 {cs[:4]}"


@case("TBL-67", base="B0-笔画", mutates=True, clean=True)
def tbl67(d):
    def shu_zhe():
        stroke_keys(d, "丨乛")
        return words(d.cands())

    first = shu_zhe()
    if len(first) < 3:
        raise Blocked(f"丨乛 的候选不到三个：{first}")
    w = first[2]
    seen = []
    for _ in range(2):
        d.pick(w)
        d.clear()
        seen.append(shu_zhe())
    d.clear()
    check(seen[0][:2] == [first[0], w], f"选一次「{w}」后 {seen[0][:4]}（原来 {first[:4]}）")
    check(seen[1][0] == w, f"连选两次「{w}」后 {seen[1][:4]}")
    gear(d, "笔画")
    d.switch("调频", False)
    on_page(d, "笔画")
    off = shu_zhe()
    d.shot("kb", "关掉调频后 丨乛：回到原来的顺序")
    check(off[:3] == first[:3], f"关掉调频后 {off[:4]}，原来 {first[:4]}")
    return f"原来 {first[:3]}，选一次 {seen[0][:3]}，两次 {seen[1][:3]}，关调频 {off[:3]}"


STROKE_NINE = ["h", "s", "p", "n", "z", "any", "split", "comma", "period"]


@case("TBL-68", base="B0-笔画", mutates="learn", visual=True)
def tbl68(d):
    kb = d.need_keyboard()
    keys = {n.key: n for n in kb.walk() if n.clickable and n.key}
    marks = [keys[k].alt if k in keys else None for k in STROKE_NINE]
    check(marks == [str(i) for i in range(1, 10)], f"3×3 的角标 {marks}")
    d.shot("kb", "笔画键盘：中间九个键角上是 1–9（和九键同一位置），丨 ， 。 另一角是复制、粘贴、撤销")
    two = keys["s"].c
    # as d.held: what the popup shows, not the keys' own faces (kept here for the screenshot while held)
    on_keys = {t for n in kb.walk() if n.clickable for t in n.texts()}
    d.touch(("down", *two), ("sleep", 0.9))
    held = [n.text for n in d.screen().nodes if n.text and not n.clickable and n.text not in on_keys]
    d.shot("kb", "长按 丨：弹出 A B C 2 a b c 和符号，和九键 2 一样")
    d.touch(("up", *two))
    time.sleep(0.5)
    d.clear()
    check(all(t in held for t in ("A", "B", "C", "2")), f"长按 丨 弹出 {held[:20]}")
    d.swipe(two, (two[0], two[1] - 120), 150, after=0.6)
    d.expect_field("2")
    stroke_keys(d, "丨乛一丨")
    cs = words(d.cands())
    if len(cs) < 2:
        raise Blocked(f"丨乛一丨 的候选不到两个：{cs}")
    d.swipe(two, (two[0], two[1] - 120), 150, after=0.8)
    d.expect_field("2" + cs[1])
    # the 0 as the nine keys' 0: no corner mark, nothing held
    check(not keys["0"].alt, f"0 的角标 {keys['0'].alt}")
    before = set(d.screen().texts(where="all"))
    zero = keys["0"].c
    d.touch(("down", *zero), ("sleep", 0.9))
    popped = set(d.screen().texts(where="all")) - before
    d.shot("kb", "长按 0：什么都不弹（和九键的 0 一样）")
    d.touch(("up", *zero))
    time.sleep(0.5)
    check(not popped, f"长按 0 弹出 {sorted(popped)}")
    # sliding off: 一 short of a whole key still types 一, as the nine keys' T9-85; the 0 off its key types nothing
    d.clear()
    keys = {n.key: n for n in d.need_keyboard().walk() if n.clickable and n.key}
    one = keys["h"]
    d.swipe(one.c, (one.c[0] + int(0.55 * (one.b[2] - one.b[0])), one.c[1]), 150, after=0.6)
    slid = d.preedit()
    check(slid == "一", f"按住 一 往右滑到 丨 的左部松手，编码栏「{slid}」")
    d.clear()
    d.swipe(keys["0"].c, keys["period"].c, 150, after=0.6)
    s = d.screen()
    off, typed = d.preedit(s), d.field_text(s)
    check(not off and typed == "", f"按住 0 往左滑到 。 上松手，编码栏「{off}」，框里「{typed}」")
    return f"角标 {''.join(marks)}，打字时上滑 丨 选第二个「{cs[1]}」，长按 0 不弹，滑出 一 打出 一、滑出 0 不打字"


@case("TBL-69", base="B0-笔画", mutates=True, visual=True)
def tbl69(d):
    st = script("14-settings")
    tabs = st.slots_tabs(d)
    check("笔画" in tabs and "功能键" in tabs and tabs.index("笔画") < tabs.index("功能键"), f"按键字符和快捷键的卡片 {tabs}")
    st.slots_tab(d, "笔画")
    # by prefix, as key_dialog: ， and 、 would be cut by a split at commas
    descs = [n.desc for n in d.screen().app() if n.clickable and n.desc]
    for label in ("一", "丨", "丿", "丶", "乛", "*", "、", "，", "。", "0"):
        check(any(t == label or t.startswith(label + ",") or t.startswith(label + "键") for t in descs), f"笔画卡片上没有 {label}：{descs}")
    d.shot("full", "按键字符和快捷键的「笔画」卡片：一 丨 丿 / 丶 乛 * / 、 ， 。 0，键上的角标和九键一样；"
                   "、 ， 。 在 一 丨 丿 正下方，0 单占右边一列、不突出，标签页图片也这样排")
    st.key_dialog(d, "丨")
    texts = d.screen().texts(where="all")
    check(all(t in texts for t in ("A", "2")), f"丨 的对话框 {texts[:20]}")
    d.back()
    return f"卡片 {tabs}"


@case("TBL-71", base="B0-笔画", mutates="learn", visual=True)
def tbl71(d):
    words_ready(d)
    stroke_keys(d, ["乛", "丶", "丨", "乛", "分词", "一", "分词", "乛", "丶", "丨", "乛"])
    cs = words(d.cands())
    d.shot("kb", "乛丶丨乛 分词 一 分词 乛丶丨乛：「能不能」第三，词典的「熊本熊」「观云台」在前")
    check(cs[:3] == ["熊本熊", "观云台", "能不能"], f"候选 {cs[:8]}")
    d.pick("能")
    d.expect_field("能")
    left = d.preedit()
    cs = words(d.cands())
    d.shot("kb", "从词后面的单字里点「能」：上屏「能」，编码栏留着其余笔画，「不能」在候选里")
    check(left == "一'乛丶丨乛" and "不能" in cs[:5], f"编码栏 {left}，候选 {cs[:6]}")
    d.pick("不能")
    d.expect_field("能不能")
    d.clear()
    stroke_keys(d, ["丨", "乛", "一", "分词", "一", "分词", "丨", "乛", "一"])
    first = words(d.cands())[:4]
    check(first[0] == "是不是", f"丨乛一'一'丨乛一 的候选 {first}")
    return f"是不是的候选 {first}"


case("TBL-81", needs="manual:要文字包 v1 和 v2、一份选着 98 版的备份；在真机或手工换包跑")(lambda d: None)
case("TBL-88", needs="manual:编码栏上按偏改读的键淡一些，要人眼看颜色；规则由 lib/engine-rs 的 parity/table 金样查")(lambda d: None)
case("TBL-97", needs="manual:五笔的「打满码只有一个字时直接上屏」关、「再按接不上的键时顶第一个上屏」开要在设置里手工改，驱动还没有这一步；规则由 typist 的 a_tables_filtered_top_is_top_on_nexts_alone 断言")(lambda d: None)


@case("TBL-89", base="B0-设置", mutates=True)
def tbl89(d):
    """A18: the base dictionary's words at 五笔's full codes, through its CodedIndex (merged.<im>.ymc), after
    the table's own"""
    words13 = script("13-words")
    words13.import_dict_words(d)
    add_im(d, "五笔")
    on_page(d, "五笔")
    c = []
    for _ in range(10):   # coded in the background
        d.type("jbys")
        time.sleep(0.4)
        c = words(d.all_cands())
        d.clear()
        if "量子计算机" in c:
            break
        time.sleep(1.0)
    own = [w for w in ("临阵磨枪", "电子文档", "电子计算机") if w in c]
    merged = [w for w in ("量子计算机", "量子文化村") if w in c]
    check(len(own) == 3 and len(merged) == 2, f"jbys {c[:8]}")
    check(max(map(c.index, own)) < min(map(c.index, merged)), f"码表自己的词要在前：{c[:8]}")
    d.type("rkoq")
    time.sleep(0.6)
    t, r = d.field_text(), words(d.candidates())
    d.clear()
    # a fixed answer, so two runs can differ only by failing
    check(t == "打嘴炮", f"rkoq 框里「{t}」候选 {r[:3]}")
    return f"jbys {c[:5]}；rkoq 框里「{t}」候选 {r[:3]}"

@case("TBL-90", base="B0-笔画", mutates="learn", platforms="android,ios,harmony")
def tbl90(d):
    words_ready(d)
    stroke_keys(d, ["丨", "乛", "一", "分词", "丨", "乛", "一"])
    cs = d.cands()
    d.space()
    t = d.field_text()
    check(word(cs[0]) == "中国", f"候选 {cs[:6]}")
    check(t == "中国", f"框里「{t}」")
    return f"候选 {cs[:4]}，框里「{t}」"


@case("TBL-95", base="B0-笔画", mutates="learn")
def tbl95(d):
    seen = []
    # the mainland's order, then Taiwan's, which typed the character before
    for c, mainland, taiwan in (("出", "乛丨丨乛丨", "丨乛丨乛丨"), ("必", "丶乛丶丿丶", "丶乛丶丶丿")):
        stroke_keys(d, mainland)
        m = words(d.cands())
        d.clear()
        stroke_keys(d, taiwan)
        t = words(d.cands())
        d.clear()
        check(c in m[:5], f"{c} 按 {mainland}：候选 {m[:6]}")
        check(c not in t, f"{c} 按 {taiwan} 还出：候选 {t[:6]}")
        seen.append(f"{mainland} {m[:3]}，{taiwan} {t[:3]}")
    return "；".join(seen)


@case("TBL-96", base="B0-笔画", mutates="learn")
def tbl96(d):
    stroke_keys(d, "一乛丨丿丿丶一丨乛一")
    cs = words(d.cands())
    check("𬌗" in cs[:5], f"候选 {cs[:6]}")
    d.pick("𬌗")
    d.expect_field("𬌗")
    return f"候选 {cs[:4]}，框里「𬌗」"


@case("TBL-92", base="B0-笔画", mutates=True)
def tbl92(d):
    # typed in pinyin, which B0-笔画 has after 笔画
    d.open_page("text")
    d.switch_im("拼音")
    script("13-words").add_word(d, "大小天下人文方")
    d.open_page("text")
    d.switch_im("笔画")
    words_ready(d)
    stroke_keys(d, ["丨", "分词", "丿", "分词", "丿", "分词", "乛", "分词", "一", "分词", "丿", "分词", "丨"])
    long = words(d.cands())
    d.clear()
    stroke_keys(d, ["一", "分词", "丨", "分词", "一", "分词", "一", "分词", "丿", "分词", "丶", "分词", "丶"])
    added = words(d.cands())
    d.clear()
    stroke_keys(d, ["一", "分词"] * 13)
    p = d.preedit()
    d.clear()
    check("中华人民共和国" in long[:5], f"丨'丿'丿'乛'一'丿'丨 第一页 {long[:5]}")
    check("大小天下人文方" in added[:5], f"加的词：一'丨'一'一'丿'丶'丶 第一页 {added[:5]}")
    check(p.count("'") == 11, f"十三次 一 分词 后笔画「{p}」")
    return f"长词 {long[:3]}；加的词 {added[:3]}；笔画 {p.count(chr(39)) + 1} 段"

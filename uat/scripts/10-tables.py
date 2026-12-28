"""uat/10-tables.md (B0-五笔 and the other tables). The .md is the source of truth; each function
follows its case's 前提/操作/预期."""
import statistics
import time

from uat import (Blocked, add_im, block_candidate, case, check, gear, glide_on, home, reset, script, swipe_key)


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


def in_grid(d, word, pages=10):
    """[word]'s node in the open expanded list, turned to its page; None past the last"""
    for _ in range(pages):
        s = d.screen()
        grid = s.find(rid="expanded_candidate_view", where="ime")
        n = next((n for n in (grid.walk() if grid else []) if n.cls == "TextView" and n.text.split(" ", 1)[0] == word), None)
        more = s.find(desc="更多候选词", where="ime")
        if n or not more or not more.enabled:
            return n
        d.tap(more.c, 0.5)
    return None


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
    """a table's bar is pinyin's: 全, 笔, the five strokes, ×; 笔 turns it to the tones"""
    d.type("wqv")
    d.cands()
    expand(d)
    d.shot("kb", "五笔展开候选底栏：全 的字比候选小，五个笔画在键的上下正中")
    s = d.screen()
    has = [desc for desc in ("只列单字：关", "按笔画筛选，点按改按声调", "横", "折", "清空声调和笔画") if s.find(desc=desc, where="ime")]
    check(len(has) == 5, f"底栏有 {has}")
    bar_key(d, "按笔画筛选，点按改按声调")
    s = d.screen()
    tones = [desc for desc in ("按声调筛选，点按改按笔画", "一声", "四声") if s.find(desc=desc, where="ime")]
    bar_key(d, "按声调筛选，点按改按笔画")
    check(len(tones) == 3, f"点 笔 后底栏有 {tones}")
    return f"底栏 {has}，声调 {tones}"


@case("TBL-141", base="B0-五笔", mutates=True, visual=True)
def tbl141(d):
    """a line on 五笔's keys is a stroke of what is composed, a tone once so chosen; nothing is typed by either"""
    glide_on(d, im="五笔", option="笔画/声调筛选")
    d.type("t")
    all_ = words(d.cands())
    swipe_key(d, "u", -1.2, 1.2)
    time.sleep(0.8)
    d.shot("kb", "五笔打 t 后画一撇：编码行多一个 丿")
    stroked, code = words(d.cands()), d.preedit()
    check(code.endswith("丿") and d.field_text() == "", f"编码行「{code}」，框里「{d.field_text()}」")
    d.bksp(1)
    time.sleep(0.6)
    check(words(d.cands()) == all_, "退格后候选没有回到原样")
    expand(d)
    bar_key(d, "按笔画筛选，点按改按声调")
    d.shot("kb", "五笔的展开候选底栏换成声调")
    d.tap(d.screen().find(desc="隐藏候选词列表", where="ime").c)
    time.sleep(0.6)
    swipe_key(d, "g", 1.5, -1.2)
    time.sleep(0.8)
    d.shot("kb", "五笔打 t 后画 ˊ：候选都有二声的读音")
    toned, code = words(d.cands()), d.preedit()
    check(code.endswith("ˊ") and d.field_text() == "", f"编码行「{code}」，框里「{d.field_text()}」")
    d.space()
    check(d.field_text() == toned[0], f"空格上屏「{d.field_text()}」，筛完第一个是「{toned[0]}」")
    return f"t {all_[:4]}，丿 {stroked[:4]}，ˊ {toned[:4]}"


@case("TBL-11", base="B0-五笔", mutates="learn", clean=True)
def tbl11(d):
    def after(run, code):
        d.type(run)
        d.clear()
        d.type(code)
        got = words(d.cands())
        d.clear()
        return got

    d.type("sb je ")
    d.expect_field("李明")
    time.sleep(2)
    d.shot("full", "逐字打出「李明」停 2 秒：键盘上方没有提示条")
    asked = [t for t in d.screen().texts(where="all") if "记住" in t]
    check(not asked, f"停下后有提示 {asked}")
    found = after(",", "sbj")
    check("李明" in found, f"sbj 的候选 {found[:8]}")
    d.step("今天徐静")
    xu = after("wynbgd twt geq ,", "twge")
    check("徐静" in xu, f"徐静打过一次，twge 的候选 {xu[:8]}")
    d.step("赣江公")

    def gan():
        d.type("ujtm")
        if d.field_text() != "赣":
            d.pick("赣")
        d.type("ia wc ")
        d.expect_field("赣江公")
        d.type(",")
        d.clear()
        d.type("uiw")
        # the open list leaves out what the bar shows
        on_bar = "赣江公" in words(d.cands())
        expand(d)
        d.shot("kb", "u i w 展开的候选")
        return in_grid(d, "赣江公"), on_bar

    whole, _ = gan()
    check(whole, "uiw 展开的候选里没有「赣江公」")
    d.hold(whole.c, 900)
    time.sleep(0.8)
    d.tap_text("删除", where="all", scroll=False, after=0.8)
    if d.screen().find(text="确定", where="all"):
        d.tap_text("确定", where="all", scroll=False, after=0.8)
    d.clear()
    check(not any(gan()), "删掉后再打一遍，uiw 的候选里又有「赣江公」")
    d.clear()
    d.switch_im("拼音")
    d.type("liming")
    menu = d.long_pick("李明")
    d.back(after=0.6)
    check("删除" in menu, f"拼音里「李明」的菜单 {menu}")
    return f"没有提示条；sbj {found[:4]}；twge {xu[:3]}；uiw 有「赣江公」，删了不再学"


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


def jing_yuan(d):
    """鲸园 added by hand, 五笔 on the test page"""
    add_im(d, "五笔")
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
    jing_yuan(d)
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
    jing_yuan(d)
    for _ in range(2):
        qglf(d)
        d.pick("鲸园")
        d.expect_field("鲸园")
        d.clear()
    c = qglf(d)
    d.type("q")
    d.expect_field("鲸园")
    p = d.preedit()
    d.shot("kb", "选两次后 qglf 是鲸园在前；q 把它顶上屏")
    check(c[:2] == ["鲸园", "昏天黑地"] and p == "q", f"qglf {c[:4]}，编码栏「{p}」")
    return f"qglf {c[:2]}，打 q 上屏「鲸园」"


@case("TBL-59", base="B0-五笔", mutates="learn", clean=True)
def tbl59(d):
    d.type("sb je ")
    d.expect_field("李明")
    d.type(",sbje")
    d.expect_field("李明，李明")
    d.shot("kb", "学到后 s b j e 直接上屏「李明」")
    return "不点也学，sbje 上屏「李明」"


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
case("TBL-103", needs="release:要装着 v0.7.3 学过词的手机，覆盖装这一版；发版时手动跑")(lambda d: None)
case("TBL-111", needs="manual:五笔、笔画里长按手动加的词删除；规则由 Rust 的测试断言")(lambda d: None)
case("TBL-112", needs="manual:笔画分词选了第一段再删光，看学到的词；规则由 Rust 的测试断言")(lambda d: None)
case("TBL-113", needs="manual:五笔逐字打的词在三处各看第一个；规则由 Rust 的测试断言")(lambda d: None)
case("TBL-115", needs="manual:五笔逐字打繁体词，看学到的词；规则由 Rust 的测试断言")(lambda d: None)
case("TBL-114", needs="manual:五笔拼音里五笔、拼音各打一个字")(lambda d: None)
case("TBL-110", needs="release:要装着 v0.7.3 用过码表的手机，覆盖装这一版；发版时手动跑")(lambda d: None)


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
    def split():
        stroke_keys(d, "丨乛一一")
        stroke_keys(d, ["分词", "一", "一", "丨", "一"])
        cs = words(d.cands())
        d.pick("日王")
        d.expect_field("日王")
        return cs

    def in_pinyin():
        d.clear()
        d.switch_im("拼音")
        d.type("riwang")
        cs = d.cands(want="日王")
        # pinyin makes 日王 up unlearned as well: only the user's word has 删除
        menu = d.long_pick("日王")
        d.back(after=0.6)
        return cs, menu

    cs = split()
    check(cs[1:2] == ["日王"], f"「日王」不是第二个：{cs[:5]}")
    time.sleep(2)
    d.shot("full", "分词打「日王」上屏，停 2 秒：没有提示条")
    check(not [t for t in d.screen().texts(where="all") if "记住" in t], "停下后有提示条")
    _, menu = in_pinyin()
    check("删除" not in menu, f"上屏一次「日王」就是你的词了：菜单 {menu}")
    d.clear()
    d.switch_im("笔画")
    again = split()
    check(again[0] == "日王", f"上屏过一次，「日王」不是第一个：{again[:5]}")
    cs, menu = in_pinyin()
    check("删除" in menu, f"上屏两次，riwang 的「日王」不是你的词：菜单 {menu}")
    return f"拼音 riwang 候选 {cs[:4]}，第二次后 日王 的菜单有删除"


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
    texts = d.screen().texts(where="all")
    d.shot("full", "笔画的设置页：没有调频")
    check(not [t for t in texts if "调频" in t], f"笔画的设置页 {texts}")
    return f"原来 {first[:3]}，选一次 {seen[0][:3]}，两次 {seen[1][:3]}；设置页没有调频"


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
    if not cs:
        raise Blocked("丨乛一丨 没有候选")
    d.swipe(two, (two[0], two[1] - 120), 150, after=0.8)
    d.expect_field("2" + cs[0] + "2")
    # the 0 as the nine keys' 0: no corner mark, nothing held
    check(not keys["0"].alt, f"0 的角标 {keys['0'].alt}")
    # the keyboard's own: the status bar's clock goes on meanwhile
    before = set(d.screen().texts(where="ime"))
    zero = keys["0"].c
    d.touch(("down", *zero), ("sleep", 0.9))
    popped = set(d.screen().texts(where="ime")) - before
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
    return f"角标 {''.join(marks)}，打字时上滑 丨 是「{cs[0]}2」，长按 0 不弹，滑出 一 打出 一、滑出 0 不打字"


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
    st.dialog_card(d, "长按菜单")
    items = st.menu_items(d.screen())
    check("A" in items and "2" in items, f"丨 的对话框 {list(items)[:20]}")
    d.back()
    if d.platform == "android":
        script("18-lifecycle").first_im(d, "英文")
        st.slots_tab(d, "笔画")
        d.shot("full", "英文排在输入法列表第一：笔画卡片下面一行仍是 、 ， 。，不是半角")
    return f"卡片 {tabs}"


@case("TBL-71", base="B0-笔画", mutates="learn", visual=True)
def tbl71(d):
    words_ready(d)
    stroke_keys(d, ["乛", "丶", "丨", "乛", "分词", "一", "分词", "乛", "丶", "丨", "乛"])
    cs = words(d.cands())
    d.shot("kb", "乛丶丨乛 分词 一 分词 乛丶丨乛：「能不能」第三，词典的「熊本熊」「观云台」在前")
    check(cs[:3] == ["熊本熊", "观云台", "能不能"], f"候选 {cs[:8]}")
    d.pick("能")
    d.expect_field("")
    left = d.preedit()
    cs = words(d.cands())
    d.shot("kb", "从词后面的单字里点「能」：「能」留在编码栏里，后面是其余笔画，「不能」在候选里")
    check(left == "能一'乛丶丨乛" and "不能" in cs[:5], f"编码栏 {left}，候选 {cs[:6]}")
    d.pick("不能")
    d.expect_field("能不能")
    d.clear()
    stroke_keys(d, ["丨", "乛", "一", "分词", "一", "分词", "丨", "乛", "一"])
    first = words(d.cands())[:4]
    check(first[0] == "是不是", f"丨乛一'一'丨乛一 的候选 {first}")
    return f"是不是的候选 {first}"


def split_keys(parts):
    # the first strokes of each character, 分词 between them
    return [k for i, p in enumerate(parts) for k in ([] if i == 0 else ["分词"]) + list(p)]


@case("TBL-121", base="B0-笔画", mutates="learn", visual=True)
def tbl121(d):
    words_ready(d)
    typed = split_keys(["丨乛", "丨一", "丨乛", "丶丶", "丨乛", "丿乛"])
    stroke_keys(d, typed)
    cs = words(d.cands())
    d.shot("kb", "晚上回家吃饭 每个字两笔：第一个「晚上」，第一页还有单字")
    # a sentence goes before the characters, past the bar's end
    page = words(d.all_cands())[:8]
    check(cs[0] == "晚上" and any(len(c) == 1 for c in page), f"候选 {page}")
    d.pick("晚上")
    left = d.preedit()
    d.shot("kb", "点「晚上」：留在编码栏里，后面是其余四个字的笔画，候选是接下去的")
    check(left == "晚上丨乛'丶丶'丨乛'丿乛", f"编码栏 {left}")
    d.expect_field("")
    d.pick("回家")
    d.pick("吃饭")
    d.expect_field("晚上回家吃饭")
    d.clear()
    stroke_keys(d, typed)
    d.pick("晚上")
    d.bksp(2)
    left = d.preedit()
    check(left == "晚上丨乛'丶丶'丨乛'", f"按两下 ⌫ 后的编码栏 {left}")
    d.press("重输")
    d.expect_field("")


def tap_code(d, share):
    # a place along the code row's text, 0 its start: the row holds what is typed alone
    b = d.code_row().b
    d.tap((b[0] + int((b[2] - b[0]) * share), (b[1] + b[3]) // 2), after=0.6)


@case("TBL-126", base="B0-笔画", mutates="learn", visual=True)
def tbl126(d):
    words_ready(d)
    stroke_keys(d, split_keys(["丨乛", "丨一", "丨乛", "丶丶", "丨乛", "丿乛"]))
    d.pick("晚上")
    check(d.preedit() == "晚上丨乛'丶丶'丨乛'丿乛", f"编码栏 {d.preedit()}")
    tap_code(d, 0)
    cs = words(d.cands())
    d.shot("kb", "点选好的「晚上」：行放大，光标在它后面，候选第一个是「晚上」")
    # its emoji may stand among the words
    check(cs[0] == "晚上" and any(len(c) == 2 and c.isalpha() for c in cs[1:8]), f"候选 {cs[:8]}")
    other = next(c for c in cs[1:8] if len(c) == 2 and c.isalpha())
    d.pick(other)
    check(d.preedit() == f"{other}丨乛'丶丶'丨乛'丿乛", f"换成一样长的后 {d.preedit()}")
    tap_code(d, 0)
    d.bksp()
    d.shot("kb", "退格：选择变回笔画，一笔都没少，光标在它们后面")
    # the row draws its cursor as a bar while large
    check(d.preedit().replace("|", "") == "丨乛'丨一'丨乛'丶丶'丨乛'丿乛", f"退格后 {d.preedit()}")
    d.expect_field("")


@case("TBL-122", base="B0-笔画", mutates="learn", clean=True, visual=True)
def tbl122(d):
    whole = ["丨乛一", "丨一一", "丨乛丨", "丶丶乛", "丨乛一", "丿乛乛"]
    known = split_keys(whole)
    wild = split_keys(whole[:1]) + ["分词", "丨", "通配", "一", "分词"] + split_keys(whole[2:])
    for keys, what in ((known, "每个字三笔"), (known + ["分词"], "最后多按一下 分词"), (wild, "上 的第二笔 通配")):
        # what one put in teaches the next
        if keys is not known:
            reset(d, "B0-笔画", "text")
        words_ready(d)
        stroke_keys(d, keys)
        cs = words(d.cands())
        d.shot("kb", f"晚上回家吃饭 {what}：整句第一，「晚上」第二")
        check(cs[:2] == ["晚上回家吃饭", "晚上"], f"{what} 的候选 {cs[:8]}")
        d.space()
        d.expect_field("晚上回家吃饭")
        d.clear()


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


case("TBL-131", needs="jvm:TablesKeysUatTest.aTablesOwnMarkKeepsItsKeyWhateverASwipeTypes")(lambda d: None)


@case("TBL-469", base="B0-五笔", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def tbl469(d):
    row = script("14-settings")._harmony_setting
    top, auto, sentence = (f"settings-engine/Wubi/{k}" for k in ("TopOnNext", "AutoSelect", "Sentence"))
    said = "开着整句连打时不起作用"

    def shown():
        """直接上屏 and 顶字, each its (enabled, checked), and how often the page says why not"""
        d._scroll_to(top)
        layout = d.hdc.layout()
        disabled = script("14-settings")._in_disabled
        return ([(not disabled(layout, k), d._node(k, layout).get("checked") == "true") for k in (auto, top)],
                sum(t == said for t in script("14-settings")._layout_texts(layout)))

    def tap(id):
        d._scroll_to(id)
        d._tap_node(id)
        time.sleep(0.8)
    d._back_home()
    row(d, "engine/Wubi/AutoSelect")
    tap(top)
    before = shown()
    check(before == ([(True, True), (True, False)], 0), f"整句连打关着：{before}")
    tap(sentence)
    on = shown()
    d._tap_node(top)
    tapped = shown()
    tap(sentence)
    off = shown()
    check(on == ([(False, False)] * 2, 2), f"整句连打一打开：{on}")
    check(tapped == on, f"灰着时点了：{tapped}")
    check(off == before, f"整句连打关掉后：{off}")
    tap(top)
    d.back_to_field()
    return "整句连打一打开两项变灰、说明为什么，点了不动；关掉后和原来一样"

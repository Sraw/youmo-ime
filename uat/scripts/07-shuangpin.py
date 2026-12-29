"""uat/07-shuangpin.md (B0-双拼). The .md is the source of truth; each function follows its case's
前提/操作/预期."""

import time

from uat import Blocked, case, check, choose, first, gear, grouped_keys, home, keys_at, script


@case("SP-30", base="B0-双拼", mutates="learn")
def sp30(d):
    # only the words typed before are read by a key alone: each in whole syllables once first
    d.type("ufmeuihb")
    d.pick("什么时候")
    d.clear()
    d.type("ufmuh")
    c = d.all_cands()
    d.shot("kb", "自然码 ufmuh（全码打过一次以后）：第一个候选是「什么时候」")
    check(c[:1] == ["什么时候"], f"ufmuh 的第一个候选不是「什么时候」：{c[:14]}")
    d.pick("什么时候")
    t = d.field_text()
    check(t == "什么时候", f"点「什么时候」后框里是「{t}」")
    d.clear()
    d.type("yivizl")
    d.pick("一直在")
    d.clear()
    d.type("yivz")
    c2 = d.all_cands()
    d.shot("kb", "自然码 yivz：候选栏或展开后的第一页有「一直在」")
    check("一直在" in c2, f"yivz 的候选栏和展开后的第一页都没有「一直在」：{c2[:14]}")
    return f"框里是「{t}」；yivz 候选 {c2[:8]}"




@case("SP-47", base="B0-双拼", mutates=True)
def sp47(d):
    # 小鹤: q tapped at its bottom right corner, toward a, is ta; in the middle t q
    gear(d, "双拼")
    choose(d, "双拼方案", "小鹤")
    d.open_page("text")
    d.switch_im("双拼")
    keys_at(d, "tq", [None, (0.85, 0.95)])
    edge = d.preedit()
    c = d.cands()
    d.shot("kb", "小鹤 t、q 靠 a 点：编码行是 ta，首选「他」")
    d.clear()
    keys_at(d, "tq", [None, None])
    mid = d.preedit()
    d.clear()
    check(edge.replace(" ", "") == "ta", f"q 靠 a 点的 t q，编码行是「{edge}」，候选 {c[:6]}")
    check(mid.replace(" ", "") != "ta", f"两个键都点在正中的 t q，编码行是「{mid}」")
    return f"靠边「{edge}」{c[:3]}；正中「{mid}」"


@case("SP-57", base="B0-双拼", mutates="learn")
def sp57(d):
    # 自然码 ky: y tapped by its right edge reads ku too, so 可以 comes among the first 10, not right after the first
    d.type("keyi")
    d.pick("可以")
    d.clear()
    keys_at(d, "ky", [None, (0.95, 0.5)])
    # two pages: the slip's own reading, ku, is ranked by its score, maybe past the first
    edge = d.all_cands(pages=2)
    d.shot("kb", "自然码 k、y 靠 u 点（打过「可以」）：第一页有「可以」")
    d.clear()
    keys_at(d, "ky", [None, None])
    mid = d.all_cands()
    d.clear()
    check("可以" in edge[:10], f"y 靠 u 点的 k y，前 10 个没有「可以」：{edge[:12]}")
    # 苦 alone is ku's only: the slip's reading kept beside the word typed, not dropped for it
    check("苦" in edge, f"y 靠 u 点的 k y，候选里没有 ku 的「苦」：{edge[:24]}")
    check(mid[1:2] == ["可以"], f"两个键都点在正中的 k y，「可以」不是第二：{mid[:6]}")
    return f"靠边 {edge[:6]}（有「苦」）；正中 {mid[:3]}"


@case("SP-51", base="B0-18键", mutates=True, visual=True)
def sp51(d):
    # the 18 keys with Q and WE swapped are the 18 keys, 双拼's too, drawn as the layout has them
    script("06-pinyin").import_grouped(d, "uat-k18-swapped-1.0", "UAT 换位 18 键")
    check(d.wait_text("现在就用在", timeout=6, where="all", contains=True), f"没问用在哪：{d.screen().texts('all')[:10]}")
    for im in ("拼音", "双拼"):
        check(d.screen().find(text=im, where="all"), f"「现在就用在」里没有{im}")
    d.tap_text("双拼", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    d.open_page("text")
    d.switch_im("双拼")
    k = d.keys(refresh=True)
    check("we" in k and "q" in k and k["we"][0] < k["q"][0], f"WE 不在 Q 左边：we {k.get('we')} q {k.get('q')}")
    d.shot("ime", "双拼用换位的 18 键：第 1 行 WE 在 Q 左边")
    # 自然码 ni hk
    grouped_keys(d, "bn io h jk")
    c = d.cands()
    check("你好" in c[:5], f"BN IO H JK 的候选 {c[:8]}")
    d.pick("你好")
    text = d.field_text()
    d.clear()
    check(text == "你好", f"框里是 {text!r}")
    gear(d, "双拼")
    check(d.wait_text("UAT 换位 18 键（自定义）", timeout=5, contains=True), f"双拼的「键盘」没写 UAT 换位 18 键（自定义）：{d.screen().texts()[:16]}")
    return f"拼音、双拼都能用；WE 在 Q 左边；候选 {c[:3]}；点「你好」上屏；键盘写 UAT 换位 18 键（自定义）"


@case("SP-111", base="B0-18键", mutates=True, visual=True)
def sp111(d):
    # H and JK on one key: groups of its own, 双拼's too
    script("06-pinyin").import_grouped(d, "uat-k17-1.0", "UAT 17 键")
    check(d.wait_text("现在就用在", timeout=6, where="all", contains=True), f"没问用在哪：{d.screen().texts('all')[:10]}")
    d.tap_text("双拼", where="all", scroll=False, after=0.5)
    d.tap_text("确定", where="all", scroll=False, after=2.0)
    d.open_page("text")
    d.switch_im("双拼")
    k = d.keys(refresh=True)
    check("hjk" in k and "jk" not in k and "h" not in k, f"键盘上不是 17 键（有 HJK，没有 H、JK）：{sorted(k)}")
    d.shot("ime", "双拼用导入的 17 键：第 2 行 A SD FG HJK L")
    # 自然码 ni hk
    grouped_keys(d, "bn io hjk hjk")
    c = d.cands()
    check("你好" in c[:5], f"BN IO HJK HJK 的候选 {c[:8]}")
    d.pick("你好")
    text = d.field_text()
    d.clear()
    check(text == "你好", f"框里是 {text!r}")
    gear(d, "双拼")
    check(d.wait_text("UAT 17 键（自定义）", timeout=5, contains=True), f"双拼的「键盘」没写 UAT 17 键（自定义）：{d.screen().texts()[:16]}")
    return f"双拼能用；HJK 一个键；候选 {c[:3]}；点「你好」上屏；键盘写 UAT 17 键（自定义）"


def keys_shown_on(d):
    # 编码行显示双拼按键 on, back on the test page in 双拼
    gear(d, "双拼")
    d.switch("编码行显示双拼按键", True)
    d.open_page("text")
    d.switch_im("双拼")


@case("SP-60", base="B0-18键", mutates=True)
def sp60(d):
    # off first: the pinyin, as before
    grouped_keys(d, "bn io h jk")
    off = d.preedit()
    d.clear()
    keys_shown_on(d)
    grouped_keys(d, "bn io h jk")
    row, c = d.preedit(), d.cands()
    d.shot("kb", "18 键自然码 BN IO H JK，开了编码行显示双拼按键：编码行 ni hk")
    d.enter()
    entered = d.field_text()
    d.clear()
    grouped_keys(d, "bn io h jk")
    d.pick("你")
    rest = d.preedit()
    d.clear()
    # zhong taken shows as vs: a tap between v and s goes before it, so a key there leaves zhong whole
    grouped_keys(d, "v sd fg io")
    # the bar shows zhong as its keys too (SP-65)
    d.syllable_tap("vs")
    taken = d.preedit()
    spans, y = d.preedit_glyphs()
    d.tap(((spans[0][1] + spans[1][0]) // 2, y), 0.6)
    grouped_keys(d, "bn")
    tapped = d.preedit()
    d.shot("kb", "点定 zhong 后点 v、s 中间再按 BN：编码行末尾仍是 vs'go")
    d.clear()
    gear(d, "双拼")
    choose(d, "键盘", "全键盘")
    d.open_page("text")
    d.switch_im("双拼")
    d.type("nihk")
    full = d.preedit()
    d.clear()
    d.type("vsg")
    abbrev = d.preedit()
    d.clear()
    check(off == "ni hao", f"关着时编码行是「{off}」")
    check(row == "ni hk", f"18 键 BN IO H JK 的编码行是「{row}」")
    check("你好" in c[:5], f"BN IO H JK 的候选 {c[:8]}")
    check(entered == "nihk", f"回车后框里是「{entered}」")
    check(rest == "你hk", f"点「你」后编码行是「{rest}」")
    check(taken == "vs'go", f"点定 zhong 后编码行是「{taken}」")
    check(tapped.endswith("vs'go"), f"点 v、s 中间再按 BN，编码行是「{tapped}」")
    check(full == "ni hk", f"全键盘 nihk 的编码行是「{full}」")
    check(abbrev == "vs g", f"全键盘 vsg 的编码行是「{abbrev}」")
    return f"关「{off}」；18 键「{row}」，回车「{entered}」，点你「{rest}」，点定 zhong「{taken}」→「{tapped}」；全键盘「{full}」「{abbrev}」"


@case("SP-65", base="B0-18键", mutates=True)
def sp65(d):
    keys_shown_on(d)
    shown = {}
    for board, keys in (("18 键", "u a bn io"), ("14 键", "ui as bn ui")):
        if board == "14 键":
            gear(d, "双拼")
            choose(d, "键盘", "14 键")
            d.open_page("text")
            d.switch_im("双拼")
        grouped_keys(d, keys)
        row, bar = d.preedit(), d.syllables()
        d.shot("kb", f"{board}自然码 ua ni，开了编码行显示双拼按键：编码行 ua ni，音节条 ua、u")
        d.syllable_tap("ua")
        taken, c = d.preedit(), d.cands()
        d.clear()
        shown[board] = (row, bar, taken, c)
    for board, (row, bar, taken, c) in shown.items():
        # the 14 keys may read BN UI as bu first, as SP-60's JVM case says
        check(row == "ua ni" if board == "18 键" else row.startswith("ua "), f"{board} 的编码行是「{row}」")
        check("ua" in bar and "u" in bar and "sha" not in bar and "sh" not in bar, f"{board} 的音节条 {bar}")
        check(taken.startswith("ua"), f"{board} 点 ua 后编码行是「{taken}」")
        check(any(x[0] in "杀沙傻啥莎纱鲨" for x in c[:8] if x), f"{board} 点 ua 后的候选 {c[:8]}")
    return "；".join(f"{b}「{r}」音节条 {bar[:4]}，点 ua「{t}」{c[:3]}" for b, (r, bar, t, c) in shown.items())


@case("SP-61", base="B0-18键", mutates=True)
def sp61(d):
    gear(d, "双拼")
    d.switch("编码行显示双拼按键", True)
    script("18-lifecycle").in_field(d)
    d.switch_im("双拼")
    grouped_keys(d, "bn io h jk")
    d.cands()
    shown = d.field_text()
    d.shot("full", "编码行在输入框里，18 键 BN IO H JK：框里 ni hk")
    d.pick("你好")
    t = d.field_text()
    d.clear()
    check(shown == "ni hk", f"框里是「{shown}」")
    check(t == "你好", f"点「你好」后框里是「{t}」")
    return f"框里「{shown}」，点「你好」后「{t}」"


@case("SP-70", base="B0-双拼", mutates="learn", visual=True)
def sp70(d):
    d.type("wodeiphone")
    c = d.cands(want="我的iPhone")
    p = d.preedit()
    d.shot("ime", f"自然码 wodeiphone：编码行「{p}」，首选「{first(c)}」")
    d.pick("我的iPhone")
    t = d.field_text()
    d.clear()
    d.type("iphone")
    alone = d.cands(want="iPhone")
    d.clear()
    check(first(c) == "我的iPhone", f"首选 {c[:3]}")
    check(p == "wo de iphone", f"编码行「{p}」")
    check(t == "我的iPhone", f"框里「{t}」")
    check("iPhone" in alone, f"单打 iphone 的候选 {alone[:8]}")
    return f"首选「{first(c)}」，编码行「{p}」，上屏「{t}」；单打 {alone[:3]}"


@case("SP-71", base="B0-18键", mutates=True)
def sp71(d):
    keys = "bn io h jk io p h io bn we"
    grouped_keys(d, keys)
    d.cands()
    off = d.preedit()
    d.enter()
    t_off = d.field_text()
    d.clear()
    keys_shown_on(d)
    grouped_keys(d, keys)
    d.cands()
    on = d.preedit()
    d.shot("kb", f"18 键自然码 nihk iphone，开了编码行显示双拼按键：编码行「{on}」")
    d.enter()
    t_on = d.field_text()
    d.clear()
    check(off == "ni hao iphone" and t_off == "nihaoiphone", f"关着：编码行「{off}」，回车「{t_off}」")
    check(on == "ni hk iphone" and t_on == "nihkiphone", f"开着：编码行「{on}」，回车「{t_on}」")
    return f"关着「{off}」→「{t_off}」；开着「{on}」→「{t_on}」"


def shoudao(d):
    gear(d, "双拼")
    choose(d, "双拼方案", "首道")
    d.open_page("text")
    d.switch_im("双拼")


@case("SP-74", base="B0-双拼", mutates=True)
def sp74(d):
    shoudao(d)
    d.type("nihd")
    c = d.cands()
    d.shot("kb", "首道 nihd：首选「你好」")
    d.pick("你好")
    t = d.field_text()
    d.clear()
    d.type("ev")
    shui = d.cands()
    d.clear()
    d.type("ay")
    ang = d.cands()
    d.clear()
    d.type("dk")
    dk = d.all_cands(pages=2)
    d.shot("kb", "首道 dk：den 和 dia 都读，有「嗲」")
    d.clear()
    check(first(c) == "你好", f"nihd 的候选 {c[:6]}")
    check(t == "你好", f"点「你好」后框里是「{t}」")
    check("水" in shui, f"ev 的候选 {shui[:8]}")
    check("昂" in ang, f"ay 的候选 {ang[:8]}")
    check("嗲" in dk, f"dk 的候选 {dk[:24]}")
    return f"nihd {c[:3]}→「{t}」；ev {shui[:3]}；ay {ang[:3]}；dk 有「嗲」"


@case("SP-75", base="B0-18键", mutates=True)
def sp75(d):
    gear(d, "双拼")
    choose(d, "双拼方案", "首道")
    d.switch("编码行显示双拼按键", True)
    d.open_page("text")
    d.switch_im("双拼")
    grouped_keys(d, "bn io h sd")
    row, c = d.preedit(), d.cands()
    d.shot("kb", "18 键首道 BN IO H SD，开了编码行显示双拼按键：编码行 ni hd")
    d.clear()
    check(row == "ni hd", f"编码行是「{row}」")
    check("你好" in c[:5], f"BN IO H SD 的候选 {c[:8]}")
    return f"编码行「{row}」，候选 {c[:3]}"


def luan17(d):
    gear(d, "双拼")
    choose(d, "双拼方案", "乱序17")
    d.open_page("text")
    d.switch_im("双拼")


LUAN17_ROWS = ["h s z b x m", "l d y w j n", "c q g f t"]


@case("SP-76", base="B0-双拼", mutates=True)
def sp76(d):
    # 下滑 set on 乱序17's own q and x: their marks beside the initials, none over them
    st = script("14-settings")
    luan17(d)
    for k in ("Q", "X"):
        st.slots_tab(d, "乱序17")
        st.key_dialog(d, k)
        ed = st.dialog_text_field(d, "下滑")
        d.tap(ed.c, 0.8)
        # 乱序17 has no o: typed in English
        for _ in range(3):
            if "英文" in d.im_label():
                break
            d.press("globe", after=0.8)
            d._keys = None
        d.type("okay")
        d.enter()
        d.hide_keyboard()
        d.tap_text("确定", scroll=False, after=1.0)
    d.open_page("text")
    d.switch_im("双拼")
    kb = d.need_keyboard()
    d.shot("kb", "乱序17 的 17 键键盘：HP Sh Zh B X MS / L D Y WZ JK NR / Ch Q G CF T ⌫，键上只有声母；"
           "Q、X 的下滑角标不压在键面字上")
    faces = {n.key: [m.text for m in n.walk() if m.text] for n in kb.walk() if n.clickable and n.key}
    want = {"h": "HP", "q": "Q", "x": "X", "d": "D"}
    got = {k: (faces.get(k) or [""])[0] for k in want}
    rows = [[faces.get(k) is not None for k in r.split()] for r in LUAN17_ROWS]
    ys = {n.key: n.c for n in kb.walk() if n.clickable and n.key}
    check(all(all(r) for r in rows), f"键盘上缺键：{sorted(faces)}")
    check(got == want, f"键面 {got}")
    check([ys[r.split()[0]][1] for r in LUAN17_ROWS] == sorted(ys[r.split()[0]][1] for r in LUAN17_ROWS)
          and all(len({ys[k][1] for k in r.split()}) == 1 for r in LUAN17_ROWS), "三行、每行在一条线上")
    check(ys["backspace"][1] == ys["c"][1] and ys["backspace"][0] > ys["t"][0], "⌫ 在第三行最右")
    for gone in ("shift", "apostrophe", "a", "e", "r", "u", "i", "o", "p", "k", "v"):
        check(gone not in faces, f"不该有的键 {gone}")
    return f"17 键齐全，键面 {got['h']!r} {got['q']!r}"


@case("SP-77", base="B0-双拼", mutates=True)
def sp77(d):
    luan17(d)
    d.type("njhb")
    c = d.cands()
    d.shot("kb", "乱序17 NJHB：首选「你好」")
    d.pick("你好")
    t = d.field_text()
    d.clear()
    d.type("ztgm")
    zg = d.cands()
    d.clear()
    d.type("hh")
    hh = d.all_cands(pages=2)
    d.shot("kb", "乱序17 HH：hua pa ha 都读，有「花」「怕」")
    d.clear()
    d.type("ql")
    ai = d.cands()
    d.clear()
    check(first(c) == "你好", f"njhb 的候选 {c[:6]}")
    check(t == "你好", f"点「你好」后框里是「{t}」")
    check(first(zg) == "中国", f"ztgm 的候选 {zg[:6]}")
    check("花" in hh and "怕" in hh, f"hh 的候选 {hh[:24]}")
    check("爱" in ai, f"ql 的候选 {ai[:8]}")
    return f"njhb {c[:3]}→「{t}」；ztgm {zg[:3]}；hh 有花、怕；ql {ai[:3]}"


@case("SP-101", base="B0-双拼", mutates=True)
def sp101(d):
    luan17(d)
    d.type("hh")
    row, bar = d.preedit(), d.syllables()
    d.shot("kb", "乱序17 HH：编码行 hua，右边音节条 hua ha pa h p H P")
    d.syllable_tap("pa")
    taken, c, left = d.preedit(), d.cands(), d.syllables()
    d.shot("kb", "点 pa：编码行 pa，候选全是 pa 音的字")
    d.press("backspace", after=0.6)
    back, again = d.preedit(), d.syllables()
    d.press("backspace", after=0.6)
    one = d.preedit()
    d.clear()
    shown = {}
    for keys in ("qh", "fl", "z"):
        d.type(keys)
        shown[keys] = d.syllables()
        d.clear()
    check(row == "hua" and bar[0] == "hua", f"hh 的编码行「{row}」，音节条 {bar}")
    # the last may be past the row's edge, to be scrolled to
    check(sorted(bar[:3]) == ["ha", "hua", "pa"] and len(bar) > 4 and bar[3:] == ["h", "p", "H", "P"][:len(bar) - 3], f"hh 的音节条 {bar}")
    check(taken == "pa" and not left, f"点 pa 后编码行「{taken}」，音节条 {left}")
    check(first(c) in "怕爬帕啪趴" and "花" not in c and "哈" not in c, f"点 pa 后的候选 {c[:8]}")
    check(back == "hua" and again == bar, f"退格后编码行「{back}」，音节条 {again}")
    check(one == "h", f"再退格后编码行「{one}」")
    check("a" in shown["qh"] and "qia" in shown["qh"] and shown["qh"][-2:] == ["q", "Q"], f"qh 的音节条 {shown['qh']}")
    check(shown["fl"][-4:] == ["c", "f", "C", "F"], f"fl 的音节条 {shown['fl']}")
    check(shown["z"] == ["zh"], f"z 的音节条 {shown['z']}")
    return f"hh「{row}」{bar}；点 pa「{taken}」{c[:4]}；退格「{back}」「{one}」"


@case("SP-102", base="B0-双拼", mutates=True)
def sp102(d):
    luan17(d)
    d.type("njhb")
    start, bar, c = d.preedit(), d.syllables(), d.cands()
    rows = []
    for s in ("r", "ri", "pao"):
        d.syllable_tap(s)
        rows.append((d.preedit(), d.syllables()))
    d.shot("kb", "依次点 r、ri、pao：编码行 ri pao")
    for _ in range(3):
        d.press("backspace", after=0.6)
    back, again = d.preedit(), d.syllables()
    d.clear()
    check(first(c) == "你好" and {"ni", "ri", "n", "r"} <= set(bar), f"njhb 的候选 {c[:4]}，音节条 {bar}")
    check(rows[0][0] in ("ri hao", "ri pao") and rows[0][1] == ["ri"], f"点 r 后 {rows[0]}")
    check({"hao", "pao"} <= set(rows[1][1]) and rows[2][0] == "ri pao", f"点 ri、pao 后 {rows[1:]}")
    check(back == start == "ni hao" and again == bar, f"三次退格后「{back}」{again}")
    return f"njhb「{start}」{bar}；" + "；".join(f"「{p}」{b}" for p, b in rows)


@case("SP-78", base="B0-双拼", mutates=True)
def sp78(d):
    gear(d, "双拼")
    choose(d, "双拼方案", "乱序17")
    row = d.row("键盘")
    d.shot("app", "乱序17 下双拼设置没有「键盘」一行")
    d.open_page("text")
    d.switch_im("双拼")
    tb = script("05-toolbar")
    tb.status_panel(d)
    panel = d.screen().texts("ime")
    d.shot("kb", "乱序17 下 ⋯ 里没有「切键盘」")
    d.back(0.8)
    gear(d, "双拼")
    choose(d, "双拼方案", "小鹤")
    # the row comes back a moment after the scheme is chosen
    try:
        back = d.wait(lambda x: d.summary("键盘", x), timeout=5, what="「键盘」一行回来")
    except Blocked:
        back = None
    d.open_page("text")
    d.switch_im("双拼")
    k = d.keys(refresh=True)
    d.shot("kb", "改回小鹤：键盘一行回来是全键盘，键盘是 26 键")
    check(row is None, "乱序17 下设置里还有「键盘」一行")
    check("切键盘" not in panel, f"⋯ 里 {panel}")
    check(back is not None and back.startswith("全键盘"), f"改回小鹤后「键盘」是「{back}」")
    check(all(ch in k for ch in "aeiou"), f"改回小鹤后键盘 {sorted(k)[:30]}")
    return f"乱序17 无键盘一行、⋯ 无键盘；改回小鹤「{back}」"


def capital_u(d):
    """⇧ then u on the 26 keys: 双拼's 拆字 and 笔画查字 start"""
    d.press("shift")
    d.type("u")


@case("SP-80", base="B0-双拼", mutates=True)
def sp80(d):
    d.open_page("text")
    d.switch_im("双拼")
    capital_u(d)
    row_u = d.preedit()
    d.type("nqnqnq")
    row, c = d.preedit(), d.cands()
    d.shot("kb", "自然码 ⇧u nqnqnq：编码行 U niu niu niu，首选「犇」")
    d.pick("犇")
    t = d.field_text()
    d.clear()
    capital_u(d)
    d.type("niuniuniu")
    full, full_row = d.cands(), d.preedit()
    d.shot("kb", "自然码 ⇧u niuniuniu（全拼部件）：首选「犇」，编码行按全拼 U niu niu niu")
    d.clear()
    script("02-keyboard").hold_pick(d, d.keys(refresh=True)["u"], "U", shot="长按 u：弹出里有 U")
    held = d.preedit()
    d.type("nqnqnq")
    held_row, held_c = d.preedit(), d.cands()
    d.shot("kb", "长按 u 选 U 再 nqnqnq：和 ⇧u 一样出「犇」")
    d.clear()
    check(row_u == "U", f"⇧u 后编码行是「{row_u}」")
    check(row == "U niu niu niu", f"编码行是「{row}」")
    check(first(c) == "犇", f"Unqnqnq 的候选 {c[:6]}")
    check(t == "犇", f"点「犇」后框里是「{t}」")
    check("犇" in full, f"Uniuniuniu 的候选 {full[:6]}")
    check(full_row == "U niu niu niu", f"Uniuniuniu 的编码行是「{full_row}」")
    check(held == "U", f"长按 u 选 U 后编码行是「{held}」")
    check(held_row == "U niu niu niu" and "犇" in held_c, f"长按 U 再 nqnqnq：编码行「{held_row}」，候选 {held_c[:6]}")
    return f"编码行「{row}」，候选 {c[:3]}→「{t}」；全拼部件 {full[:3]}；长按 U {held_c[:3]}"


@case("SP-81", base="B0-双拼", mutates=True)
def sp81(d):
    d.open_page("text")
    d.switch_im("双拼")
    capital_u(d)
    d.type("pj")
    c = d.cands(want="U盘")
    d.shot("kb", "自然码 ⇧u pj：拆不出字，候选有「U盘」")
    d.pick("U盘")
    t = d.field_text()
    d.clear()
    check("U盘" in c, f"Upj 的候选 {c[:8]}")
    check(t == "U盘", f"点「U盘」后框里是「{t}」")
    capital_u(d)
    # the letters' long press has the digit (w 2, e 3)
    hold = script("02-keyboard").hold_pick
    hold(d, d.keys(refresh=True)["w"], "2")
    hold(d, d.keys(refresh=True)["e"], "3")
    digits, digits_row = d.field_text(), d.preedit()
    d.shot("kb", "⇧u 再长按 w、e 打 2 3：U 和数字一起上屏，不卡在编码行")
    d.clear()
    capital_u(d)
    d.space()
    spaced, spaced_row = d.field_text(), d.preedit()
    d.clear()
    check(digits == "U23" and not digits_row, f"⇧u 23 后框里是「{digits}」，编码行「{digits_row}」")
    check(spaced == "U " and not spaced_row, f"⇧u 空格后框里是「{spaced}」，编码行「{spaced_row}」")
    return f"候选 {c[:4]}→「{t}」；U23→「{digits}」；U 空格→「{spaced}」"


@case("SP-82", base="B0-双拼", mutates=True)
def sp82(d):
    d.open_page("text")
    d.switch_im("双拼")
    capital_u(d)
    d.type("hsp")
    row, c = d.preedit(), d.cands()
    d.shot("kb", "自然码 ⇧u hsp：笔画查字，编码行 U 加笔画，候选有「才」「本」")
    d.pick(c[0])
    t = d.field_text()
    d.clear()
    check(row.startswith("U") and len(row) == 4, f"编码行是「{row}」")
    check("才" in c or "本" in c, f"Uhsp 的候选 {c[:8]}")
    check(t == c[0], f"点「{c[0]}」后框里是「{t}」")
    return f"编码行「{row}」，候选 {c[:4]}→「{t}」"


@case("SP-85", base="B0-双拼", mutates=True)
def sp85(d):
    d.open_page("text")
    d.switch_im("双拼")
    # ⇧ tapped twice: Caps Lock, its U the app's
    sh = d.keys(refresh=True)["shift"]
    d.touch(("down", *sh), ("up", *sh), ("sleep", 0.1), ("down", *sh), ("up", *sh))
    time.sleep(0.8)
    d.type("u")
    locked, locked_row = d.field_text(), d.preedit()
    d.shot("kb", "⇧ 点两下锁定大写，再按 u：框里直接是 U，不拆字")
    d.tap(d.keys(refresh=True)["shift"], 0.8)
    d.clear()
    check(locked == "U" and locked_row in ("", "双"), f"大写锁定按 u 后框里是「{locked}」，编码行「{locked_row}」")
    home(d, "通用输入")
    d.switch("拆字", False)
    d.open_page("text")
    d.switch_im("双拼")
    capital_u(d)
    t, row_u = d.field_text(), d.preedit()
    d.type("ni")
    row = d.preedit()
    d.shot("kb", "关掉双拼的「拆字」：⇧u 直接上屏 U，接着 ni 照常是双拼")
    d.clear()
    # 「双」 is the row's input-method mark after a switch, nothing typed
    check(t == "U" and row_u in ("", "双"), f"⇧u 后框里是「{t}」，编码行「{row_u}」")
    check(row == "ni", f"接着 ni 的编码行是「{row}」")
    return f"大写锁定「{locked}」；关掉后框里「{t}」；ni 编码行「{row}」"


def chaizi_u(d, key):
    """[key] (a name of d.keys()) held and its list's U picked: the popup's texts, the preedit after"""
    texts = script("02-keyboard").hold_pick(d, d.keys(refresh=True)[key], "U")
    return texts, d.preedit()


def chaizi_typed(d, key, niu, shui, note, tap):
    """U from [key], niu niu niu and shui shui shui each typed by [tap]: their candidates, 犇 picked"""
    _, u = chaizi_u(d, key)
    tap(niu)
    a = d.cands()
    d.shot("kb", f"{note}：选 U 后打 niu niu niu，前三有「犇」")
    d.pick("犇")
    t = d.field_text()
    d.clear()
    chaizi_u(d, key)
    tap(shui)
    b = d.cands()
    d.shot("kb", f"{note}：选 U 后打 shui shui shui，前三有「淼」")
    d.clear()
    check(u == "U", f"{note} 选 U 后编码行是「{u}」")
    check("犇" in a[:3] and t == "犇", f"{note} niuniuniu 的候选 {a[:5]}，框里「{t}」")
    check("淼" in b[:3], f"{note} shuishuishui 的候选 {b[:5]}")
    return a[:3], b[:3]


def xiaohe(d, keyboard):
    """双拼 at 小鹤 on [keyboard], the field up"""
    gear(d, "双拼")
    choose(d, "双拼方案", "小鹤")
    choose(d, "键盘", keyboard)
    d.open_page("text")
    d.switch_im("双拼")


@case("SP-87", base="B0-双拼", mutates=True)
def sp87(d):
    got = {}
    for name, key, sp_niu, sp_shui, full_niu in (
            ("18 键", "u", "bn q bn q bn q", "u v u v u v", "bn io u bn io u bn io u"),
            ("14 键", "ui", "bn qw bn qw bn qw", "ui cv ui cv ui cv", "bn ui ui bn ui ui bn ui ui")):
        xiaohe(d, name)
        got[name] = chaizi_typed(d, key, sp_niu, sp_shui, f"小鹤 {name}", lambda g: grouped_keys(d, g))
        chaizi_u(d, key)
        grouped_keys(d, full_niu)
        full, row = d.cands(), d.preedit()
        d.shot("kb", f"小鹤 {name}：选 U 后按全拼 niuniuniu 的键打，也出「犇」")
        d.clear()
        check("犇" in full[:3] and row == "U niu niu niu", f"{name} 全拼打法：编码行「{row}」，候选 {full[:5]}")
    return str(got)


@case("SP-100", base="B0-双拼", mutates=True, visual=True)
def sp100(d):
    xiaohe(d, "九键")
    t9 = script("03-t9").t9
    p = script("04-panels")
    t9(d, "223")
    letters = p.column_all(d)
    d.shot("kb", "小鹤九键 2 2 3：左列最后是大写的 A B C")
    for t in ("A", "B", "D"):
        p.column_tap(d, t, after=0.8)
    c = d.cands()
    d.space()
    got = d.field_text()
    d.clear()
    check(letters[-3:] == ["A", "B", "C"], f"左列 {letters}")
    check(first(c) == "abd", f"定了 A B D 后候选 {c[:4]}")
    check(got == "abd", f"空格后框里「{got}」")
    return f"左列末尾 {letters[-3:]}；候选 {c[:2]}，框里「{got}」"


@case("SP-88", base="B0-双拼", mutates=True)
def sp88(d):
    xiaohe(d, "九键")
    t9 = script("03-t9").t9
    return str(chaizi_typed(d, "8", "676767", "888888", "小鹤九键", lambda digits: t9(d, digits)))


@case("SP-89", base="B0-双拼", mutates=True)
def sp89(d):
    luan17(d)
    texts, _ = chaizi_u(d, "d")
    d.clear()

    def tap(keys):
        k = d.keys(refresh=True)
        d.taps([k[c] for c in keys], gap=0.35, after=0.6)

    got = chaizi_typed(d, "d", "nfnfnf", "scscsc", "乱序17 长按 D", tap)
    xiaohe(d, "全键盘")
    full = script("02-keyboard").hold_pick(d, d.keys(refresh=True)["d"], "D", shot="小鹤全键盘长按 d：+ D ð，没有 U")
    d.clear()
    check(all(t in texts for t in ("+", "D", "ð", "U")), f"乱序17 长按 D 的弹出 {texts[-12:]}")
    check("U" not in full[-12:] and "ð" in full, f"全键盘长按 d 的弹出 {full[-12:]}")
    return f"乱序17 D 弹出有 + D ð U；{got}；全键盘 d 没有 U"


case("SP-90", needs="manual:乱序17 打过的词按声母读出时栏上和展开页点哪个上屏哪个；真数据由 CandidatesReadOnUatTest 查，合入后在模拟器上手工照做")(lambda d: None)
case("SP-91", needs="manual:小鹤 18 键展开页和栏上第 8 个点哪个上屏哪个；真数据由 CandidatesReadOnUatTest、GridPickReadOnUatTest 查，合入后在模拟器上手工照做")(lambda d: None)
case("SP-92", needs="manual:按偏到键中间也纠要点在键的正中；规则由 NeighbourSlipTest、InputMethodSettingsScreenTest 查，合入后在模拟器上手工照做")(lambda d: None)

@case("SP-93", base="B0-小鹤双拼", mutates="learn", platforms="android,ios,harmony")
def sp93(d):
    d.type("nihc")
    c = d.cands()
    d.space()
    t = d.field_text()
    check(first(c) == "你好", f"nihc 的候选 {c[:4]}")
    check(t == "你好", f"框里「{t}」")
    return f"候选 {c[:3]}，框里「{t}」"


# a character, its 乱序17 keys, its 自然码 code's keys there
LUAN17_CODES = [("胜", "sy", "qs"), ("阿", "qh", "qj"), ("破", "hx", "sh"), ("轻", "qy", "cg"), ("跑", "hb", "wb"),
                ("睡", "sc", "qc"), ("饭", "fn", "sf"), ("歌", "gw", "qg"), ("捉", "zm", "fw")]


@case("SP-95", base="B0-双拼", mutates=True, visual=True)
def sp95(d):
    """乱序17's aux codes by the keys' initials: each character found by one key, then two"""
    def aux(keys):
        d.clear()
        d.type(keys)
        n = d.screen().find(desc="辅助码", where="ime")
        if n is None:
            raise Blocked(f"打 {keys} 后候选栏没有「形」")
        d.tap(n.c, 0.8)

    script("06-pinyin").aux_code_on(d)
    luan17(d)
    aux("zs")
    p0 = d.preedit()
    d.shot("kb", "乱序17 zhen 点形：「镇」上方写 JKZh，是键上印的字")
    d.type("j")
    j, pj = d.cands(), d.preedit()
    d.type("z")
    jz, pjz = d.cands(), d.preedit()
    d.shot("kb", "再按 JK、Zh：编码行 zhen ·JKZh，「镇」第一")
    check((p0, pj, pjz) == ("zhen ·", "zhen ·JK", "zhen ·JKZh"), f"编码行「{p0}」「{pj}」「{pjz}」")
    check("镇" in j and "针" in j and "真" not in j, f"按 JK 后 {j[:6]}")
    check(jz[:1] == ["镇"], f"按 JK Zh 后 {jz[:4]}")
    got = []
    for c, keys, code in LUAN17_CODES:
        aux(keys)
        d.type(code[0])
        one = d.cands()
        d.type(code[1])
        two = d.cands()
        got.append(f"{c} {one[:3]} {two[:2]}")
        check(c in one[:3] and c in two[:2], f"{c}：按 {code[0]} 后 {one[:4]}，按 {code} 后 {two[:4]}")
    d.clear()
    gear(d, "双拼")
    choose(d, "双拼方案", "小鹤")
    d.open_page("text")
    d.switch_im("双拼")
    aux("vf")
    d.type("jv")
    p, c = d.preedit(), d.cands()
    d.clear()
    check(p == "zhen ·jv" and c[:1] == ["镇"], f"换回小鹤 编码行「{p}」，候选 {c[:3]}")
    return f"镇 {jz[:2]}；" + "；".join(got)


case("SP-108",
     needs="iosunit,harmonyunit:iOS harness 的 TypingHarnessTests.testLuan17sSyllablesBesideTheCode，鸿蒙 harness 的 BoardsHarness 的 luan17sSyllablesBesideTheCode")(lambda d: None)


case("SP-112", platforms="harmony,ios", needs="manual:鸿蒙和 iPhone 模拟器上导入 17 键，拼音和双拼各打一遍")(lambda d: None)


case("SP-124", platforms="ios", needs="ios,iosunit:harness 的 FullAccessHarnessTests.testAnOwnSchemeTypesWithoutFullAccess")(lambda d: None)

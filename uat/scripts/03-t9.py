"""uat/03-t9.md (B0-九键). The .md is the source of truth; each function follows its case's
前提/操作/预期."""

import re
import statistics
import time

from uat import Blocked, case, check, choose, first, home, keys_at, script


def t9(d, digits, gap=0.35, after=0.6):
    """the nine keys by digit, a pause between taps (0.35 s: two taps on one key are 连按 only where
    a case set it on, at 快 or 中; off, the default, every tap is a key)"""
    if d.platform != "android":
        for c in digits:
            d.type(c)
            time.sleep(gap)
        time.sleep(after)
        return
    k = d.keys(refresh=True)
    d.taps([k[c] for c in digits], gap=gap, after=after)


@case("T9-02", base="B0-九键", mutates="learn", clean=True, platforms="android,ios,harmony")
def t902(d):
    t9(d, "64426")
    c = d.cands()
    d.space()
    t = d.field_text()
    check(first(c) == "你好", f"候选 {c[:4]}")
    check(t == "你好", f"框里「{t}」")
    return f"候选 {c[:3]}，框里「{t}」"


def zhuyin_hold(d, xy):
    """a long press on xy: the popup's texts while the finger is down, then lifted where it went down"""
    d.touch(("down", *xy), ("sleep", 0.9))
    texts = d.screen().texts(where="all")
    d.touch(("up", *xy))
    time.sleep(0.5)
    return texts


ZHUYIN = {chr(c) for c in range(0x3105, 0x312A)}


@case("T9-60b", base="B0-注音九键", visual=True)
def t960b(d):
    kb = d.need_keyboard()
    groups = [n for n in kb.walk() if n.clickable and n.texts() and len(n.texts()[0]) > 1 and set(n.texts()[0]) <= ZHUYIN]
    check(groups, "找不到注音组键")
    key = max(groups, key=lambda n: n.c[0])
    face = key.texts()[0]
    x, y = key.c
    d.touch(("down", x, y), ("sleep", 0.9), ("move", x, y))
    d.shot("kb", f"长按最右的组键 {face}：{face[0]} 在手指下，放不下时在靠边那头")
    # the popup's row is above the key held
    shown = sorted((n for n in d.screen().nodes if n.text in set(face) and n.text and not n.clickable and n.b[3] <= key.b[1]),
                   key=lambda n: n.c[0])
    d.touch(("up", x, y))
    time.sleep(0.5)
    row = [n.text for n in shown]
    first = next((n for n in shown if n.text == face[0]), None)
    # as the full keyboard's: the first over the finger where the rest fit, else at the edge's end
    check(first is not None and (first.b[0] <= x < first.b[2] or row[-1] == face[0]), f"弹出一排 {row}，{face[0]} 应在手指下或最右")
    check(all(n.b[2] <= kb.b[2] for n in shown), "弹出的字超出屏幕")
    return f"{face}: {row}"


@case("T9-60", base="B0-注音九键", mutates="learn", visual=True)
def t960(d):
    k = d.keys(refresh=True)
    s = d.screen()
    kb = d.need_keyboard()
    tones = sorted((n for n in kb.walk() if n.clickable and n.texts() and n.texts()[0] in "ˉˊˇˋ"), key=lambda n: n.c[1])
    check([n.texts()[0] for n in tones] == list("ˉˊˇˋ"), f"左列 {[n.texts() for n in tones]}")
    d.shot("kb", "注音九键：左列 ˉ ˊ ˇ ˋ 在键的上下正中")
    slot = k.get("，")
    # the right column found by its scene ids
    if not any(n.key for n in kb.walk()):
        check(False, "T9-60 找不到场景键 id（键盘不是引擎画的）")
    # ? ! ~ by their places: each face as punctuation maps it
    face = {n.key: n.texts()[0] for n in kb.walk() if n.key in ("r2c5", "r3c5", "r4c5") and n.texts()}
    check(slot is not None and len(face) == 3, f"键 {sorted(k)[:40]}，右列 {face}")
    # a tone with nothing typed types nothing
    d.tap(k["ˉ"], after=0.6)
    check(d.preedit() == "" and d.field_text() == "", f"没打字时点 ˉ：码行「{d.preedit()}」，框里「{d.field_text()}」")
    # what each shows is what it types (the user's 「显示和输出一致」): ？ ！ ～ with Chinese punctuation
    for key in ("r2c5", "r3c5", "r4c5"):
        before = d.field_text() or ""
        d.tap(k[key], after=0.6)
        got = d.field_text() or ""
        check(got == before + face[key], f"点 {key}「{face[key]}」：框里「{before}」变成「{got}」")
    d.bksp(3)
    check((d.field_text() or "") == "", f"删掉 ？！～ 后框里「{d.field_text()}」")
    d.taps([k[x] for x in ("ㄇㄋㄜ", "ㄔㄘㄣㄧ", "ˇ", "ㄏㄒㄠㄡ", "ㄏㄒㄠㄡ", "ˇ")], gap=0.35, after=0.6)
    c = d.cands()
    s = d.screen()
    code, strip = d.preedit(s), d.syllables(s)
    faces = [n.texts()[0] for n in d.need_keyboard().walk() if n.clickable and n.texts()]
    check(code == "ㄋㄧˇ ㄏㄠˇ", f"码行「{code}」")
    check(first(c) == "你好", f"候选 {c[:4]}")
    check("分词" in faces and face["r4c5"] in faces, f"打字时的键 {faces}")
    check(strip[:1] == ["ㄋㄧ"] and "ㄇㄧ" in strip and not any(ch.isascii() and ch.isalpha() for x in strip for ch in x), f"音节条 {strip}")
    d.syllable_tap("ㄇㄧ", s)
    taken = d.preedit()
    check(taken.startswith("ㄇㄧ"), f"点 ㄇㄧ 后码行「{taken}」")
    d.bksp(8)
    d.taps([k[x] for x in ("ㄇㄋㄜ", "ㄔㄘㄣㄧ")] + [slot] + [k["ㄏㄒㄠㄡ"]] * 2, gap=0.35, after=0.6)
    c2 = d.cands()
    code2 = d.preedit()
    check(code2 == "ㄋㄧ'ㄏㄠ" and first(c2) == "你好", f"不打声调：码行「{code2}」，候选 {c2[:4]}")
    d.tap(k[","], after=0.6)
    got = d.expect_field("你好，")
    faces = [n.texts()[0] for n in d.need_keyboard().walk() if n.clickable and n.texts()]
    check("分词" not in faces, f"上屏后的键 {faces}")
    group = zhuyin_hold(d, k["ㄇㄋㄜ"])
    check(all(x in group for x in "ㄇㄋㄜ"), f"长按 ㄇㄋㄜ：{group}")
    d.bksp(2)
    tone = zhuyin_hold(d, k["ˉ"])
    check("˙" in tone, f"长按 ˉ：{tone}")
    # ㄓ is zhi and zh's initial alike: once on the bar, taken as the initial a final goes on from
    d.tap(k["ㄓㄗㄢㄦ"], after=0.6)
    s = d.screen()
    zh = d.syllables(s)
    check(zh.count("ㄓ") == 1, f"音节条 {zh}")
    d.syllable_tap("ㄓ", s)
    d.taps([k["ㄕㄙㄤㄨ"], k["ㄖㄥㄩ"]], gap=0.35, after=0.6)
    c3 = d.cands()
    code3 = d.preedit()
    check(code3 == "ㄓㄨㄥ" and first(c3) == "中", f"点 ㄓ 再打 ㄨㄥ：码行「{code3}」，候选 {c3[:4]}")
    d.bksp(4)
    return f"码行 {code}，音节条 {strip[:4]}，点 ㄇㄧ 后 {taken}；不打声调 {code2}，框里「{got}」；ㄓ 条 {zh[:6]}，{code3}"


def held_cells(d, key):
    """[key] (a centre) held: the popup's cells (texts shown outside the keyboard's own keys, with where
    they are); let go where it went down, then nothing typed is left (cleared)"""
    kb = d.need_keyboard()
    on_keys = {t for n in kb.walk() if n.clickable for t in n.texts()}
    d.touch(("down", *key), ("sleep", 0.9))
    cells = [n for n in d.screen().nodes if n.text and not n.clickable and n.text not in on_keys]
    d.shot("full", "长按 2：手指下一行是六个字母（A 在手指下，a 在最左），符号在上面，没有 2")
    d.touch(("up", *key))
    time.sleep(0.5)
    d.clear()
    return cells


def nine_two_row(cells, key, where):
    """the popup of 2 after its 2 deleted and a moved to its row's left end: the letters one row, a the first of it,
    A the nearest the finger, the marks above, no 2 anywhere"""
    got = {n.text: n for n in cells}
    row = [got.get(t) for t in ("A", "B", "C", "a", "b", "c")]
    check(all(row), f"{where}长按 2 的弹出没有 A B C a b c 全部：{[n.text for n in cells][:20]}")
    ys = [n.c[1] for n in row]
    check(max(ys) - min(ys) < 10, f"{where}A B C a b c 不在一行：{ys}")
    check(min(row, key=lambda n: n.c[0]).text == "a", f"{where}最左不是 a：{[(n.text, n.c[0]) for n in row]}")
    check(min(row, key=lambda n: abs(n.c[0] - key[0])).text == "A", f"{where}手指下不是 A：{[(n.text, n.c[0]) for n in row]}，手指 x={key[0]}")
    marks = [n for n in cells if n not in row and n.c[1] >= min(ys)]
    check(not marks, f"{where}那一行下面还有 {[n.text for n in marks]}")
    check("2" not in got, f"{where}删掉的 2 还在弹出里")


@case("T9-62", base="B0-设置", mutates=True, visual=True)
def t962(d):
    from uat import add_im, choose, gear, pinyin_keyboard, shuangpin_keyboard
    st = script("14-settings")
    pinyin_keyboard(d, "九键")
    add_im(d, "双拼")
    gear(d, "双拼")
    choose(d, "双拼方案", "微软")
    shuangpin_keyboard(d, "九键")
    st.slots_tab(d, "九键")
    st.key_dialog(d, "2")
    st.dialog_pick(d, "2")
    d.tap_text("删除", scroll=False, after=0.4)
    st.dialog_pick(d, "a")
    for _ in range(6):
        d.tap_text("左移", scroll=False, after=0.3)
    d.shot("app", "九键 2：删了 2，a 挪到那一行最左，带框的首选是 A，左移变灰")
    d.tap_text("确定", where="all", scroll=False, after=1.0)
    d.open_page("text")
    d.switch_im("拼音")
    d.clear()
    two = d.face("ABC")
    d.shot("kb", "拼音九键 2 的键角是 A")
    check(two.alt == "A" or two.desc.endswith("A"), f"2 键的键角读作「{two.alt or two.desc}」，应是 A")
    x, y = two.c
    d.swipe((x, y), (x, y - 120), 150, after=0.6)
    idle = d.field_text() or ""
    check(idle == "A", f"没打字时上滑 2 打出「{idle}」，应是 A")
    d.clear()
    d.step("打字中上滑")
    k = d.keys(refresh=True)
    d.tap(k["6"], 0.3)
    d.tap(k["4"], 0.3)
    first_cand = (d.cands() or [""])[0]
    d.swipe((x, y), (x, y - 120), 150, after=0.6)
    typing = d.field_text() or ""
    check(first_cand and typing == first_cand + "A", f"打 64 后上滑 2 打出「{typing}」，应是首选「{first_cand}」加 A")
    d.clear()
    d.step("长按 2")
    nine_two_row(held_cells(d, (x, y)), (x, y), "拼音九键")
    d.step("双拼九键长按 2")
    d.switch_im("双拼")
    two = d.face("ABC")
    nine_two_row(held_cells(d, two.c), two.c, "双拼九键")
    return f"没打字上滑「{idle}」，打字中上滑「{typing}」，两个九键的弹出一样"




@case("T9-68", base="B0-九键")
def t968(d):
    # the second 9 tapped at 8% of its height, toward 6 above it: 96, wo, 我 first; both in the middle not
    keys_at(d, "99", [None, (0.5, 0.08)])
    c = d.cands()
    code = d.preedit()
    d.shot("kb", "9、9 靠上边缘：首选「我」，编码行是 wo")
    d.clear()
    keys_at(d, "99", [None, None])
    mid = d.preedit()
    d.clear()
    check(c[:1] == ["我"] and code.replace(" ", "") == "wo", f"第二个 9 靠 6 点：编码行「{code}」，候选 {c[:6]}")
    check(mid.replace(" ", "") != "wo", f"两个 9 都点在正中，编码行是「{mid}」")
    return f"靠边「{code}」{c[:3]}；正中「{mid}」"


@case("T9-69", base="B0-九键", mutates=True)
def t969(d):
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    d.open_page("text")
    d.clear()
    dp = d.dpx()
    t9(d, "9264")
    k = d.keys(refresh=True)
    one, three = k["1"], k["3"]
    before = d.preedit()
    # a 横 from 1 across 2 to 3, as one starting on 2
    d.swipe(one, (three[0], one[1]), 250, after=0.8)
    heng = d.preedit()
    d.shot("kb", "9264 后从 1 往右划到 3：编码行末尾是一笔横")
    d.clear()
    t9(d, "9264")
    # a 点 from 1 down and right, 40dp each way
    d.swipe(one, (one[0] + int(40 * dp), one[1] + int(40 * dp)), 200, after=0.8)
    dian = d.preedit()
    d.clear()
    t9(d, "9264")
    # straight up from 1, 40dp: a stroke read as none, dropped; 1's up slot (the first candidate) not reached
    d.swipe(one, (one[0], one[1] - int(40 * dp)), 200, after=0.8)
    up = d.preedit()
    up_typed = d.field_text() or ""
    d.clear()
    # a tap on 1 while typing: the separator as ever (T9-05's 94 1 26, xi'an)
    t9(d, "94")
    d.tap(one, 0.4)
    t9(d, "26")
    sep = d.preedit()
    typed = d.field_text() or ""
    cands = d.cands()
    d.clear()
    check(heng.endswith("一") and heng[:-1].rstrip() == before.rstrip(), f"9264（{before!r}）后从 1 划到 3，编码行「{heng}」，末尾不是一笔横")
    check(dian.endswith("丶"), f"9264 后从 1 往右下划，编码行「{dian}」，末尾不是一点")
    check(up.rstrip() == before.rstrip() and not up_typed, f"9264（{before!r}）后在 1 上往上划，编码行「{up}」、框里「{up_typed}」，上滑打出了东西")
    check(sep.replace(" ", "") == "xi'an" and "西安" in cands and not typed, f"94 1 26：编码行「{sep}」、候选 {cands[:6]}、框里「{typed}」，1 不是分词")
    return f"横：「{heng}」；点：「{dian}」；上滑：「{up}」；94 1 26：「{sep}」"


def fast_touch(d, steps):
    """steps: ("d"|"m"|"u", x, y) of one finger in screen pixels, each event frame written straight into the
    emulator's touchscreen by a cat of its own, ~20 ms apart: sendevent, a process an event, is far slower"""
    import os
    import struct
    import tempfile
    from mt_taps import screen, touchscreen
    dev, (w, h) = touchscreen(d.serial), screen(d.serial)

    def ev(t, c, v):
        return struct.pack("<qqHHi", 0, 0, t, c, v)

    def frame(kind, x, y):
        at = ev(3, 53, x * 32767 // (w - 1)) + ev(3, 54, y * 32767 // (h - 1))
        if kind == "d":
            # the android-36 emulator drops a contact with no pressure
            return ev(3, 47, 0) + ev(3, 57, 9) + at + ev(3, 58, 50) + ev(1, 330, 1) + ev(0, 0, 0)
        if kind == "m":
            return at + ev(0, 0, 0)
        return ev(3, 57, -1) + ev(1, 330, 0) + ev(0, 0, 0)
    with tempfile.TemporaryDirectory(prefix="uat-touch-") as tmp:
        for i, st in enumerate(steps):
            with open(os.path.join(tmp, f"f{i}"), "wb") as f:
                f.write(frame(*st))
        d.adb("shell", "rm -rf /data/local/tmp/uat-touch")
        d.adb("push", tmp + "/.", "/data/local/tmp/uat-touch/", check=True)
    d.sh("cd /data/local/tmp/uat-touch; " + "; ".join(f"cat f{i} > {dev}" for i in range(len(steps))))


@case("T9-101", base="B0-九键", mutates=True)
def t9101(d):
    home(d, "通用输入")
    choose(d, "在键上划", "笔画/声调筛选")
    d.open_page("text")
    d.clear()
    t9(d, "426")
    k = d.keys(refresh=True)
    two, five, eight = k["abc"], k["jkl"], k["tuv"]
    # 0.6 of a row down toward 8, past 中's 24dp, short of 0.75 of a key's height; four moves (~120 ms on an idle emulator,
    # six came to 195 ms, past 0.2 s under load)
    drift = int(0.6 * (five[1] - two[1]))
    slide = [("d", *two)] + [("m", two[0], two[1] + drift * i // 4) for i in range(1, 5)] + [("u", two[0], two[1] + drift)]
    # 8 down one frame (~20 ms) after the lift
    fast_touch(d, slide + [("d", *eight), ("m", *eight), ("m", *eight), ("u", *eight)])
    time.sleep(0.8)
    tapped = d.preedit()
    d.clear()
    t9(d, "426")
    fast_touch(d, slide)
    time.sleep(0.8)
    stroked = d.preedit()
    d.clear()
    letters = tapped.replace(" ", "").replace("'", "")
    check("丨" not in tapped and len(letters) == 5, f"426 后在 2 上往下滑 {drift}px、紧接着点 8，编码行「{tapped}」，不是五个键的拼音")
    check(stroked.endswith("丨"), f"426 后在 2 上往下滑 {drift}px 后不再按键，编码行「{stroked}」，末尾不是一笔竖")
    return f"接着点 8：「{tapped}」；不点：「{stroked}」"


@case("T9-112", base="B0-九键", mutates="learn", visual=True)
def t9112(d):
    p = script("04-panels")
    d.open_page("text")
    t9(d, "223")
    letters = p.column_all(d)
    a = None
    for _ in range(8):
        a = next((n for t, n in p.column(d) if t == "A"), None)
        if a:
            break
        p.column_scroll(d)
    said = a.desc if a else None
    d.shot("kb", "2 2 3：左列在音节、声母后面是大写的 A B C")
    for t in ("A", "B", "D"):
        p.column_tap(d, t, after=0.8)
    c = d.cands()
    d.shot("kb", "逐个定了 A B D：候选第一个是 abd")
    d.space()
    got = d.field_text()
    check(letters[-3:] == ["A", "B", "C"], f"2 2 3 的左列 {letters}")
    check(said == "字母 A", f"读屏念左列的 A 是「{said}」")
    check(first(c) == "abd", f"定了 A B D 后候选 {c[:4]}")
    check(got == "abd", f"空格后框里「{got}」")
    return f"左列末尾 {letters[-3:]}，A 读作「{said}」；候选 {c[:2]}，框里「{got}」"


def _nine_column(d):
    """the nine keys' column (List nine-side) and its items in view, [(index, text, (l, t, r, b))] top down: the layout
    gives an item's bounds cut at the list's, the face's padding included"""
    from uat import _layout_nodes
    nodes = _layout_nodes(d.hdc.layout(), "nine-side")
    box = lambda n: tuple(int(v) for v in re.findall(r"-?\d+", n["bounds"]))
    if "nine-side" not in nodes:
        raise Blocked("鸿蒙的键盘上没有九键左列")
    items = sorted(((int(k.rsplit("-", 1)[1]), n.get("text", ""), box(n)) for k, n in nodes.items() if k != "nine-side"),
                   key=lambda i: i[2][1])
    return box(nodes["nine-side"]), items


@case("T9-115", base="B0-九键", visual=True, platforms="harmony")
def t9_115(d):
    t9(d, "42")
    col, _ = _nine_column(d)
    x, top, bottom = (col[0] + col[2]) // 2, col[1], col[3]
    d.hdc.sh(f"uitest uiInput fling {x} {bottom - 40} {x} {top + 40} 8000")
    time.sleep(2)
    t9(d, "6")
    col, items = _nine_column(d)
    d.shot("kb", "426：左列从 hao 开始，字都在灰色底里")
    check(items and items[0][0] == 0, f"甩过再点 6，左列最上面是 {items[:1]}，不是第一个音节")
    check(len(items) >= 2, f"左列只有 {items}")
    h = items[0][2][3] - items[0][2][1]
    whole = [i for i in items if i[2][3] - i[2][1] >= h - 2]
    pad = items[0][2][1] - col[1]
    check(pad > 0, f"第一项 {items[0][2]} 顶着列的上边 {col}，没留出键之间的空隙")
    # as many as fit above the bottom padding, whatever the screen and the keyboard's height
    pitch = items[1][2][1] - items[0][2][1]
    fit = (col[3] - pad - items[0][2][1] + pitch - h) // pitch
    check(len(whole) == fit and whole[-1][2][3] <= col[3] - pad + 2, f"整项 {whole}，放得下 {fit} 项（列 {col}）")
    # a tap in the gap above or below the face: the item in sight beside it, not the one out of sight there
    def gap(y, beside):
        d.hdc.sh(f"uitest uiInput click {x} {y}")
        time.sleep(0.5)
        code = d.preedit()
        check(re.split(r"[ ']", code)[0] == beside[1], f"点列的空隙（y {y}），码行「{code}」，不是看得见的挨着的那一项 {beside[1]}")
        d.clear()
        t9(d, "426")
        return beside[1]
    check(len(items) > len(whole), f"左列只有 {len(items)} 项，下边没有滚出去的")
    below = gap(col[3] - pad // 2, whole[-1])
    d.hdc.sh(f"uitest uiInput fling {x} {bottom - 40} {x} {top + 40} 8000")
    time.sleep(2)
    col, flung = _nine_column(d)
    d.shot("kb", "往上甩停稳：上下两头都不露出灰色底")
    rest = [i for i in flung if i[2][1] >= col[1] + pad - 2]
    check(rest and abs(rest[0][2][1] - (col[1] + pad)) <= 2, f"甩停后整项从 {rest[:1]} 起，不在列的底色上边 {col[1] + pad}")
    check(rest[0][0] > 0, "往上甩没滚动")
    above = gap(col[1] + pad // 2, rest[0])
    return f"426 最上面 {items[0][1]}，离列顶 {pad} px；点下边空隙选中 {below}，甩停后点上边空隙选中 {above}"


@case("T9-102", base="B0-九键", visual=True)
def t9102(d):
    p = script("04-panels")
    d.open_page("text")
    seen = []
    nodes = [n for _, n in p.column(d)]
    size = max(n.b[3] - n.b[1] for n in nodes)
    # at rest the next item shows only in the few pixels the whole ones leave over: that sliver is no half item
    sliver = max((n.b[3] - n.b[1] for n in nodes if n.b[3] - n.b[1] < size - 3), default=0)
    for items in (0.5, 2.5):
        col = p.column_node(d)
        x, y = (col.b[0] + col.b[2]) // 2, col.b[1] + (col.b[3] - col.b[1]) * 3 // 4
        # past the touch slop at once (no long press), then slowly and held still before the lift (no fling)
        to = y - int(size * items)
        d.touch(("down", x, y), ("move", x, y - 40), *[st for i in range(1, 6) for st in (("sleep", 0.08), ("move", x, y - 40 + (to - y + 40) * i // 5))],
                ("sleep", 0.3), ("up", x, to))
        time.sleep(1.2)
        col = p.column_node(d)
        nodes = [n for _, n in p.column(d)]
        cut = [(t, n.b[3] - n.b[1]) for t, n in p.column(d) if sliver + 3 < n.b[3] - n.b[1] < size - 3]
        d.shot("kb", f"左列拖了 {items} 项后松手：上下两头都是整项，没有露半个")
        seen.append(f"拖 {items} 项后最上一项从 {nodes[0].b[1] - col.b[1]} px 起，{len(nodes)} 项")
        check(not cut, f"拖 {items} 项停下后有露半截的项 {cut}（整项 {size} px）")
    whole = [n for n in nodes if n.b[3] - n.b[1] >= size - 3]

    def typed(y):
        had = d.field_text() or ""
        d.tap(((col.b[0] + col.b[2]) // 2, y), 0.8)
        return (d.field_text() or "")[len(had):]

    # the padding above and below: the item in sight beside it, as that item itself types
    for where, y, n in (("上", (col.b[1] + whole[0].b[1]) // 2, whole[0]), ("下", (whole[-1].b[3] + col.b[3]) // 2, whole[-1])):
        want, got = typed(n.c[1]), typed(y)
        check(want and got == want, f"点{where}边的空隙打出 {got!r}，挨着的那一项是 {want!r}")
        seen.append(f"点{where}边的空隙打出 {got!r}")
    return "；".join(seen)


def _retype_types_nothing(d):
    p = script("04-panels")
    p.testbed_page(d, "types")
    p.tb_field(d, "text")
    text = lambda: d.testbed_state()["text"]["text"]
    seen = []

    def retype(what):
        d.tap(d.keys(refresh=True)["重输"], 0.8)
        t = text()
        check("\x1b" not in t, f"{what}：框里有 U+001B {t!r}")
        seen.append(f"{what} {t!r}")
        return t

    check(retype("空框点重输") == "", f"空框点重输后框里 {text()!r}")
    t9(d, "64426")
    c = d.cands()
    d.pick(first(c))
    word = text()
    d.cands(timeout=3)
    shown = d.candidates()
    retype("联想时点重输")
    check(not d.candidates() or d.candidates() != shown, f"联想时点重输，联想没关：{d.candidates()[:4]}")
    check(retype("再点重输") == word, f"再点重输后框里 {text()!r}，上屏的是 {word!r}")
    return "；".join(seen)


@case("T9-103", base="B0-九键", mutates=True)
def t9103(d):
    return _retype_types_nothing(d)


@case("T9-70", base="B0-九键", mutates="learn", visual=True, platforms="android,ios,harmony")
def t970(d):
    return script("06-pinyin").latin_mix(d, t9, "9633474663", "474663", "96636546842678244326")


def text_digits(d, way, digits):
    """the open key dialog's [way] (上滑, 下滑) set to the text [digits], typed on the keyboard's 123 page"""
    st = script("14-settings")
    ed = st.dialog_text_field(d, way)
    d.tap((ed.b[2] - 12, ed.c[1]), 0.8)
    k = d.keys(refresh=True)
    for _ in range(len(ed.text) + 2 if ed.text else 0):
        d.tap(k["bksp"], 0.15)
    if "123" not in k:
        raise Blocked(f"键盘上没有 123：{sorted(k)[:20]}")
    d.tap(k["123"], 0.8)
    d.type(digits)
    d.sh("input keyevent 4")
    time.sleep(0.8)
    st.dialog_ok(d)


def corner_height(im, b):
    """the height in px of the ink in the top third of key box b's right half (its 右上 mark), against the key's
    colour there"""
    x0, y0, x1, y1 = b
    box = (x0 + (x1 - x0) // 2, y0 + 3, x1 - 3, y0 + (y1 - y0) // 3)
    g = im.crop(box).convert("L")
    w, h = g.size
    px = g.load()
    bg = statistics.mode(px[x, y] for x in range(w) for y in range(h))
    rows = [y for y in range(h) if any(abs(px[x, y] - bg) > 60 for x in range(w))]
    return rows[-1] - rows[0] + 1 if rows else 0


@case("T9-71", base="B0-九键", mutates=True, visual=True)
def t971(d):
    st = script("14-settings")

    def heights():
        d.open_page("text")
        d.clear()
        kb = d.need_keyboard()
        descs = {n.desc: n.b for n in kb.walk() if n.clickable and n.desc}
        # as a screen reader says them: 1 by its marks (「：；～」), 2 「ABC，2」, the space 「空格，拼音」
        said = {"1": lambda t: t.startswith("：；"), "2": lambda t: t.endswith("，2"), "3": lambda t: t.endswith("，3"),
                "空格": lambda t: t.startswith("空格")}
        keys = {k: next((b for t, b in descs.items() if f(t)), None) for k, f in said.items()}
        if None in keys.values():
            raise Blocked(f"键盘上找不到 1、2、3、空格：{sorted(descs)[:20]}")
        im = d.png()
        return {k: corner_height(im, b) for k, b in keys.items()}

    st.slots_tab(d, "九键")
    st.key_dialog(d, "1")
    text_digits(d, "上滑", "1")
    st.slots_tab(d, "功能键")
    st.key_dialog(d, "空格")
    text_digits(d, "上滑", "0")
    one = heights()
    d.shot("kb", "1 上的「1」、空格上的「0」和 2、3 的键角小字一样大、一样粗")
    d.step("1 键改成「12」")
    st.slots_tab(d, "九键")
    st.key_dialog(d, "1")
    text_digits(d, "上滑", "12")
    twelve = heights()
    d.shot("kb", "1 上的「12」是快捷键文字的样子，比 2 的「2」小、细")
    check(abs(one["1"] - one["2"]) <= 1 and abs(one["空格"] - one["2"]) <= 1 and one["2"] > 0,
          f"墨迹高度 1「{one['1']}」空格「{one['空格']}」，2「{one['2']}」3「{one['3']}」")
    check(0 < twelve["1"] < twelve["2"] - 1, f"「12」墨迹高 {twelve['1']}，「2」{twelve['2']}")
    return f"墨迹高度：设「1」时 {one}；设「12」时 {twelve}"


@case("T9-72", base="B0-九键", mutates=True)
def t972(d):
    from uat import gear
    p = script("04-panels")
    d.hide_keyboard()
    d.open_settings()
    gear(d, "英文")
    choose(d, "键盘", "九键")
    d.open_page("text")
    pinyin = p.column_all(d)
    d.switch_im("英文")
    english = p.column_all(d)
    check(english == [",", ".", "?", "!", "'", "-", ":", ";", "@"], f"英文九键左列是 {english}")
    p.hold_item(d, p.item_of(d, "@"), pick=p.REMOVE)
    after = p.column_all(d)
    check("@" not in after, f"删了 @ 后英文左列 {after}")
    d.switch_im("拼音")
    back = p.column_all(d)
    check(back == pinyin and "@" in back, f"拼音九键左列 {back}（之前 {pinyin}）")
    return f"英文 {english} → 删 @ {after}；拼音 {back}"


@case("T9-78", base="B0-九键", visual=True)
def t978(d):
    p = script("04-panels")
    t9(d, "94664")
    code = d.preedit()
    bar = p.column_all(d)
    check(d.preedit() == code, f"滑拼音栏后编码行从「{code}」变成「{d.preedit()}」")
    d.shot("kb", "94664：拼音栏 zhong、xiong 在最上面")
    d.clear()
    t9(d, "82424")
    code2, c2 = d.preedit(), d.cands()
    bar2 = p.column_all(d)
    d.shot("kb", "82424：编码行 ta hai，拼音栏 ta 在最上面，tai 跟着")
    d.clear()
    check(code.replace(" ", "") == "zhong", f"94664 编码行「{code}」")
    check(bar == ["zhong", "xiong", "xin", "yin", "yi", "zi", "xi", "w", "x", "y", "z", "W", "X", "Y", "Z"], f"94664 拼音栏 {bar}")
    check(code2 == "ta hai" and first(c2) == "他还", f"82424 编码行「{code2}」，候选 {c2[:3]}")
    check(bar2 == ["ta", "tai", "t", "T", "U", "V"], f"82424 拼音栏 {bar2}")
    return f"94664 {bar}；82424「{code2}」{bar2}"


@case("T9-79", base="B0-九键", mutates="learn")
def t979(d):
    p = script("04-panels")
    t9(d, "94")
    fresh = p.column_texts(d)[:3]
    d.clear()
    for _ in range(3):
        t9(d, "94")
        p.column_tap(d, "xi")
        d.pick(1)
        d.clear()
    t9(d, "94")
    learned = p.column_texts(d)[:3]
    d.clear()
    t9(d, "9426")
    bar = p.column_all(d)
    d.clear()
    check(fresh == ["yi", "zi", "xi"], f"一开始 94 的拼音栏 {fresh}")
    check(learned[:1] == ["xi"], f"点过三次 xi 后 94 的拼音栏 {learned}")
    two = [s for s in bar if len(s) == 2]
    check(bar[:6] == ["xiao", "zhao", "xian", "zhan", "xia", "zha"] and two[:1] == ["xi"], f"9426 的拼音栏 {bar}")
    return f"94：{fresh} → {learned}；9426：{bar}"


# five taps of a user's log on 237 x 167 px keys, four points each: down, past the slop, off the key, the lift; each rolled toward 3 and lifted over 5
T9_85_LOST = [
    [(172, 135), (218, 115), (266, 89), (266, 89)],
    [(189, 132), (239, 101), (292, 71), (292, 71)],
    [(216, 129), (268, 97), (268, 96), (355, 61)],
    [(205, 104), (301, 64), (301, 63), (355, 48)],
    [(207, 132), (302, 69), (302, 68), (307, 66)],
]


def roll(d, b, path, w=237, h=167, fill=True):
    """path in the log key's pixels, scaled to the key of bounds b: one shell of input motionevent.
    [fill]: in steps of 12 px at most, as a jump injected milliseconds after the last is resampled ahead of
    where it went (the upward ones crossed the up swipe's threshold now and then); not for a long way on
    the key, whose many steps, slow on a loaded host, outlast the long press."""
    pts = [(b[0] + x / w * (b[2] - b[0]), b[1] + y / h * (b[3] - b[1])) for x, y in path]
    steps = [pts[0]]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        n = max(1, int(max(abs(x1 - x0), abs(y1 - y0)) // 12) + 1) if fill else 1
        steps += [(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n) for i in range(1, n + 1)]
    steps = [(int(x), int(y)) for x, y in steps]
    d.touch(("down", *steps[0]), *(("move", *p) for p in steps[1:]), ("up", *steps[-1]))
    time.sleep(0.6)


@case("T9-85", base="B0-九键")
def t985(d):
    b = next((n.b for n in d.need_keyboard().walk() if n.clickable and n.key == "4"), None)
    if not b:
        raise Blocked("键盘上没有 4 键的边界")
    d.clear()
    t9(d, "2")
    two = d.preedit()
    t9(d, "4")
    want = d.preedit()
    check(want and want != two, f"点 2 再点 4 的拼音行「{want}」")
    got = []
    for path in T9_85_LOST:
        d.clear()
        t9(d, "2")
        before = d.preedit()
        if before != two:
            raise Blocked(f"清空后点 2，拼音行「{before}」不是「{two}」")
        roll(d, b, path)
        got.append(d.preedit())
    check(all(p == want for p in got), f"滑出 4 的五次拼音行 {got}，点 2 4 是「{want}」")
    d.clear()
    t9(d, "2")
    roll(d, b, [(118, 83), (260, 83), (420, 83), (520, 83)], fill=False)
    far = d.preedit()
    check(far == two, f"滑到 6 上（1.7 个键）拼音行「{far}」，只点 2 是「{two}」")
    d.clear()
    return f"五次都是「{want}」（点 2 4 同），滑到 6 上那次只剩「{two}」"


@case("T9-96", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的按键字母页")
def t9_96(d):
    from uat import _layout_text, _layout_texts, _middle
    d.settings(pinyin_keyboard="NineKeys")
    d.app_page("t9-letters")
    time.sleep(1)
    d._tap_node("nine-key-7")
    title = [t for t in _layout_texts(d.hdc.layout()) if t]
    d.fill("nine-field", "prs")
    d._tap_node("nine-ok")
    time.sleep(0.8)
    # the keyboard the field raised may still cover the page's foot
    for _ in range(2):
        if d._node("nine-reset-all"):
            break
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(0.8)
    edited = [t for t in _layout_texts(d.hdc.layout()) if t]
    d._tap_node("nine-reset-all")
    time.sleep(0.6)
    sure = _layout_text(d.hdc.layout(), "确定")
    if not sure:
        raise Blocked("全部恢复默认没问")
    d._click(*_middle(sure["bounds"]))
    time.sleep(0.8)
    reset = [t for t in _layout_texts(d.hdc.layout()) if t]
    check("7 键的字母" in title, f"7 的对话框：{title}")
    check("不在任何键上：Q" in edited and "全部恢复默认" in edited, f"改 7 后：{edited}")
    check(not any(t.startswith("不在任何键上") for t in reset) and "全部恢复默认" not in reset, f"恢复后：{reset}")
    return "7 改成 prs 后说 Q 不在任何键上，全部恢复默认后没了"

case("T9-116", platforms="ios", needs="iosunit:harness 的 NineColumnHarnessTests.testNineColumnInItsFace，SceneBytesTests.testASlotsFaceIsItsFillsNotItsShadowNorItsText")(lambda d: None)
case("T9-117", platforms="ios", needs="iosunit:NineColumnHarnessTests 的 testTheOtherNinesColumns")(lambda d: None)
case("T9-95", platforms="ios", needs="ios:ios/tools/sim-test.sh 的 testNineKeyLetters")(lambda d: None)

case("T9-97", platforms="ios", needs="manual:iOS 按键字母填大写和重复后九键打字；归一由 typist 的 the_nine_keys_spell_by_the_users_letters 断言")(lambda d: None)
case("T9-98", platforms="harmony", needs="manual:鸿蒙按键字母填大写和重复后九键打字；归一由 typist 的 the_nine_keys_spell_by_the_users_letters 断言")(lambda d: None)
case("T9-99", platforms="ios", needs="manual:iOS 英文九键在没有引擎时用自定义布局的 letters 打字；由 youmo-engine-ios 的 english_nine_keys_cycle_their_letters_where_they_do_not_guess 断言")(lambda d: None)
case("T9-100", platforms="harmony", needs="manual:鸿蒙英文九键在没有引擎时用自定义布局的 letters 打字；由 youmo-engine-ohos 的 boards 测试 a_key_with_no_engine_is_lost_only_where_it_spells_nothing 断言")(lambda d: None)


@case("T9-110", base="B0-九键")
def t9_110(d):
    t9(d, "74")
    shown = d.preedit()
    t9(d, "1")
    once = d.preedit()
    t9(d, "1")
    twice = d.preedit()
    d.press("bksp", after=0.6)
    back = d.preedit()
    check(once == f"{shown}'" and twice == once, f"74 是「{shown}」，点 1 后「{once}」，再点 1「{twice}」")
    check(back == shown, f"⌫ 后「{back}」，不是「{shown}」")
    d.press("bksp", 2, after=0.6)
    t9(d, "64")
    ni = next((n for t, n in script("04-panels").column(d) if t == "ni"), None)
    if ni is None:
        raise Blocked(f"左列没有 ni：{script('04-panels').column_texts(d)}")
    d.tap(ni.c, 0.6)
    taken = d.preedit()
    check("'" not in taken, f"点音节栏的 ni 后「{taken}」多出了分词")
    t9(d, "1")
    then = d.preedit()
    check(then == f"{taken}'", f"定下 ni「{taken}」后点 1 是「{then}」，不是「{taken}'」")
    return f"「{shown}」→ 1「{once}」→ 1「{twice}」→ ⌫「{back}」；定下 ni「{taken}」→ 1「{then}」"


@case("T9-111", base="B0-九键", platforms="harmony")
def t9_111(d):
    t9(d, "74")
    shown = d.preedit()
    t9(d, "1")
    once = d.preedit()
    t9(d, "1")
    twice = d.preedit()
    d.press("bksp", after=0.6)
    back = d.preedit()
    check(once == f"{shown}'" and twice == once and back == shown, f"「{shown}」→ 1「{once}」→ 1「{twice}」→ ⌫「{back}」")
    return f"「{shown}」→ 1「{once}」→ 1「{twice}」→ ⌫「{back}」"

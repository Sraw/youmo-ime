"""uat/09-handwriting.md (B0-手写: the toolbar's 手写 on). The .md is the source of truth; each function follows its
case's 前提/操作/预期. "写「X」" is X drawn over the letters, q to m, with input motionevent strokes (hw_strokes.py)."""
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from hw_strokes import STROKES  # noqa: E402

from uat import Blocked, block_candidate, case, check, handwriting, script  # noqa: E402


def letters_box(d):
    """the three rows of letters, q to m: left, top, right, bottom"""
    k = d.keys(refresh=True)
    for c in "qpm":
        if c not in k:
            raise Blocked(f"键盘上找不到 {c}")
    return k["q"][0], k["q"][1], k["p"][0], k["m"][1]


def key_strokes(d, strokes, gap=0.05, box=None):
    x0, y0, x1, y1 = box or letters_box(d)
    cmds = []
    for st in strokes:
        pts = [(int(x0 + (x1 - x0) * x), int(y0 + (y1 - y0) * y)) for x, y in st]
        cmds.append("input motionevent DOWN %d %d" % pts[0])
        # three moves a segment: each input call takes ~55 ms on the emulator
        for (a, b), (c, e) in zip(pts, pts[1:]):
            for i in range(1, 4):
                cmds.append("input motionevent MOVE %d %d" % (a + (c - a) * i / 3, b + (e - b) * i / 3))
        cmds.append("input motionevent UP %d %d" % pts[-1])
        cmds.append(f"sleep {gap}")
    return cmds


def write(d, ch, wait=1.6, strokes=None):
    """write ch over the letters and stop the pen (the default pause, then a margin)"""
    d.sh("; ".join(key_strokes(d, strokes if strokes is not None else STROKES[ch])))
    time.sleep(wait)


def lit(d):
    """the 手写 button on screen (the toolbar's or the candidate bar's): whether it is lit, None when there is none"""
    b = d.screen().find(desc="手写", where="ime")
    return b.checked if b else None


@case("HW-03", base="B0-手写", mutates="learn")
def hw03(d):
    write(d, "大")
    write(d, "人")
    d.space()
    t = d.field_text()
    check(t == "大人", f"框里「{t}」")
    return f"「{t}」"


@case("HW-59", base="B0-手写")
def hw59(d):
    write(d, "氿")
    c = d.cands()
    check("氿" in c, f"候选 {c[:10]}")
    return f"候选 {''.join(c[:5])}"


case("HW-25", needs="jvm:HostCasesUatTest.aTapInTheFieldPutsTheWrittenInAsItIs、"
              "HostCasesUatTest.aTapElsewhereInTheFieldPutsTheWrittenInAtTheNewCursor")(lambda d: None)


@case("HW-31", base="B0-手写", mutates=True)
def hw31(d):
    write(d, "天")
    first = d.long_pick("天")
    d.shot("full", "写「天」，长按「天」的菜单")
    check("屏蔽" in first, "长按「天」的菜单里没有屏蔽")
    # closed by the confirmation's 取消: back would hide the keyboard
    d.tap_text("屏蔽", where="all", scroll=False, after=0.6)
    d.tap_text("取消", where="all", scroll=False, after=0.6)
    write(d, "人")
    c = d.cands()
    check("人" in c, f"写「天人」的候选 {c[:6]}")
    block_candidate(d, "人", "接着写「人」，长按「人」的菜单")
    time.sleep(1.5)
    after = d.cands()
    d.shot("kb", "屏蔽「人」后")
    check("人" not in after, f"屏蔽后候选还有「人」：{after[:6]}")
    check(after, "屏蔽后候选空了")
    return f"「天」「人」的菜单都有屏蔽；屏蔽后候选 {after[:4]}（设置里恢复由 JVM 管）"




@case("HW-32", base="B0-手写", mutates="learn")
def hw32(d):
    write(d, "人")
    c = d.cands()
    check("人" in c[:5], f"候选 {c[:5]}")
    d.space()
    t = d.field_text()
    check(t == "人", f"框里「{t}」")
    return f"「{t}」（短划由 JVM 管）"


case("HW-37", needs="jvm:KeyHandwritingUatTest.urlAndEmailFieldsAreWrittenOn、KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores、"
              "KeyHandwritingUatTest.englishKeysGoStraightOnTheRecognizerNotMade")(lambda d: None)




@case("HW-41", base="B0", mutates="learn")
def hw41(d):
    check(lit(d) is False, f"新装时工具栏的手写：{lit(d)}（应在、没亮）")
    handwriting(d, True)
    d.shot("kb", "手写打开：按钮亮、字母淡")
    write(d, "人")
    c = d.cands()
    check("人" in c[:5], f"候选 {c[:5]}")
    d.space()
    t = d.field_text()
    check(t == "人", f"框里「{t}」")
    handwriting(d, False)
    d.press("q", after=0.6)
    p = d.preedit()
    check(p.replace(" ", "").lower().startswith("q"), f"关掉后点 q：编码「{p}」")
    return f"写「{t}」，关后打 q →「{p}」"


@case("HW-42", base="B0-手写", mutates="learn")
def hw42(d):
    x0, y0, x1, y1 = letters_box(d)
    dot = STROKES["主"][0][0]
    at = (int(x0 + (x1 - x0) * dot[0]), int(y0 + (y1 - y0) * dot[1]))
    # the letter key under the dot (t or y on most boards): the one a tap that typed would have typed
    tapped = min(((ch, c) for ch, c in d.keys().items() if len(ch) == 1 and ch.isascii() and ch.isalpha()),
                 key=lambda kc: (kc[1][0] - at[0]) ** 2 + (kc[1][1] - at[1]) ** 2)[0]
    d.sh("; ".join(["input tap %d %d" % at, "sleep 0.1"] + key_strokes(d, STROKES["主"][1:])))
    time.sleep(1.6)
    c, f, p = d.cands(), d.field_text(), d.preedit()
    check(tapped.lower() not in (p + f).lower(), f"点的那下（{tapped} 键上）打出了字母：「{p}」「{f}」")
    check("主" in c[:5], f"点一下再写「主」，候选 {c[:5]}")
    return f"候选 {c[:3]}"


case("HW-44", needs="jvm:KeyHandwritingUatTest.theOtherKeyboardsAreWrittenOnToo、KeyHandwritingUatTest.anotherInputMethodAndBackTheToggleIsKept、"
              "HandwritingModeTest.offeredInEveryChineseInputMethodNotEnglishNorAPassword")(lambda d: None)


@case("HW-45", base="B0-手写", mutates="learn")
def hw45(d):
    write(d, "人")
    c = d.cands()
    check("人" in c[:5], f"候选 {c[:5]}")
    check(lit(d) is True, f"写着字时候选栏的手写：{lit(d)}（应在、亮着）")
    d.shot("kb", "写着字：候选栏右端亮着的手写")
    b = d.screen().find(desc="手写", where="ime")
    d.tap(b.c, 0.8)
    p = d.preedit()
    check(lit(d) is None, "点了以后候选栏上还有手写按钮")
    check(p.replace(" ", "") != "", "关掉手写后写好的字没了（应留着、不替用户上屏）")
    # a letter typed with the written text still there puts it in first (InkOver.letter), then types
    d.press("q", after=0.6)
    t = d.field_text()
    q = d.preedit()
    check(t == p.replace(" ", ""), f"关掉后点 q：框里「{t}」（应是先上屏的「{p}」）")
    check(q.replace(" ", "").lower().startswith("q"), f"关掉后点 q：编码「{q}」")
    return f"关后留着「{p}」，点 q 先上屏 →「{t}」，编码「{q}」"


case("HW-46", needs="jvm:EngineCasesUatTest.aStrokeWhilePinyinIsTypedPutsItsFirstCandidateInThenIsWritten")(lambda d: None)


@case("HW-48", base="B0-手写", mutates="learn")
def hw48(d):
    d.hide_keyboard()
    time.sleep(0.8)
    d.open_page("text")
    check(lit(d) is True, f"键盘回来时工具栏的手写：{lit(d)}（应亮着）")
    write(d, "人")
    c = d.cands()
    check("人" in c[:5], f"收起再打开后写「人」，候选 {c[:5]}")
    return f"候选 {c[:3]}"


case("HW-49", needs="jvm:KeyHandwritingUatTest.notInAPasswordFieldNorEnglishNorQuickInputNorWhileTalkBackExplores、"
              "KeyHandwritingUatTest.outOfQuickInputTheLettersAreWrittenOnAgain")(lambda d: None)

case("HW-50", needs="jvm:KeyHandwritingUatTest.glideTypingWaitsWhileHandwritingIsOn、KeyHandwritingUatTest.aShortSwipeIsAStrokeNotTheKeysCorner、"
              "KeyHandwritingUatTest.strokeFilteringWaitsWhileHandwritingIsOn")(lambda d: None)

case("HW-51", needs="jvm:EngineCasesUatTest.aWrittenCharacterShowsAllItsReadingsOneLookedUpItsOwn")(lambda d: None)


case("HW-53", needs="jvm:KeyHandwritingUatTest.aFingerRestingThroughSeveralStrokesIsNoInk、KeyHandwritingUatTest.aThumbHoldingSpaceLetsTheLettersBeWrittenOn、"
              "KeyHandwritingUatTest.theThumbLiftedMidStrokeLeavesTheStrokeAlone、KeyHandwritingUatTest.aFingerDownAndUpWhileWritingIsNotHeard")(lambda d: None)


def _hm_marks(d, keys):
    """how far each key's label stands out from its face on a screenshot"""
    d.type("")
    im = script("19-motion-notices")._hm_screen(d).convert("L")
    out = {}
    for k in keys:
        d._place(k, "看")
        x1, y1, x2, y2 = d._boxes[k]
        px = sorted(im.crop((x1 + (x2 - x1) // 4, y1 + (y2 - y1) // 4, x2 - (x2 - x1) // 4, y2 - (y2 - y1) // 4)).getdata())
        face = px[len(px) // 2]
        out[k] = max(px[-1] - face, face - px[0])
    return out


def _hm_colour(d, id):
    """how coloured a button's icon is on a screenshot: 0 for greys, some 200 for the blue of one that is on"""
    im = script("19-motion-notices")._hm_screen(d)
    node = d._node(id)
    check(node, f"没有 {id}")
    return max(max(p) - min(p) for p in im.crop(tuple(map(int, re.findall(r"-?\d+", node["bounds"])[:4]))).getdata())


@case("HW-54", mutates="learn", platforms="harmony", needs="harmony:画的键盘上写字",
      covers="HW-01 HW-03 HW-32 HW-41")
def hw54(d):
    keys = ("q", "h", "m", "shift", "backspace", "numbers", "enter")
    plain, off = _hm_marks(d, keys), _hm_colour(d, "bar-handwriting")
    d.bar("handwriting")
    time.sleep(1)
    d.shot("kb", "手写开着，字母变淡")
    on = _hm_colour(d, "bar-handwriting")
    check(off < 40 and on > 100, f"工具栏的手写没亮：颜色深浅关着 {off}，开着 {on}")
    faded = {k: v / plain[k] for k, v in _hm_marks(d, keys).items()}
    check(all(faded[k] < 0.6 for k in keys[:4]), f"字母和 ⇧ 没变淡，和关着时的深浅比：{faded}")
    check(all(faded[k] > 0.9 for k in keys[4:]), f"别的键也变淡了：{faded}")
    # a short stroke on w, which shut is the 2 of its corner
    d.write([[(0.112, 0), (0.112, 0.45)]])
    time.sleep(1.5)
    stroke = d.preedit(), d.cands()[:3], d.field_text()
    check(stroke[1] and "2" not in stroke[0] + stroke[2], f"w 上往下短划：编码处「{stroke[0]}」，候选 {stroke[1]}，框里「{stroke[2]}」")
    d.clear()
    d.write(STROKES["人"][:1])
    d.shot("kb", "写了一笔")
    time.sleep(1.5)
    d.press("backspace")
    d.write(STROKES["大"])
    c = d.cands()
    check(d._node("handwriting-on"), "有候选时，栏上没有亮着的手写")
    check(c[0] == "大" and d.preedit() == "大" and d.field_text() == "", f"候选 {c[:5]}，编码处「{d.preedit()}」，框里「{d.field_text()}」")
    time.sleep(1)
    d.write(STROKES["人"])
    time.sleep(1.5)
    d.press("space")
    d.expect_field("大人")
    d._tap_node("handwriting-on") if d._node("handwriting-on") else d.bar("handwriting")
    time.sleep(0.6)
    d.type("ni")
    p = d.preedit()
    check(p == "ni", f"关掉手写后打 ni，拼音行「{p}」")
    d.clear()
    # greyed in its place on the numbers
    d.bar("handwriting")
    at = d._node("bar-handwriting")["bounds"]
    d.press("numbers")
    d.shot("kb", "数字键盘上，手写灰着")
    grey = _hm_colour(d, "bar-handwriting")
    check(grey < 40 and d._node("bar-handwriting")["bounds"] == at, f"数字键盘上手写的颜色深浅 {grey}，位置 {at} → {d._node('bar-handwriting')['bounds']}")
    d._tap_node("bar-handwriting")
    said = (d._node("said") or {}).get("text", "")
    check(said.startswith("这里不能手写：数字"), f"点灰着的手写，说「{said}」")
    d.press("back")
    lit = _hm_colour(d, "bar-handwriting")
    check(lit > 100, f"回到字母后手写没亮：{lit}")
    d.bar("handwriting")
    return f"候选 {c[:5]}，框里「大人」，关掉后拼音行「{p}」，数字键盘上灰着"


@case("HW-55", mutates="learn", platforms="harmony", needs="harmony:画的键盘上写字")
def hw55(d):
    # the case's reset emptied the settings the keyboard once read: it keeps no switch till it read them so thrice
    # (Settings.ets's LOST_READS), and the other field's read can turn 手写 off
    for _ in range(3):
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(0.6)
        d.open_field("text")
        time.sleep(2)
    d.bar("handwriting")
    time.sleep(1)
    # the first stroke a tap
    d.write([STROKES["主"][0][:1]] + STROKES["主"][1:])
    c = d.cands()
    check("主" in c[:5], f"点一下再写「主」，候选 {c[:5]}")
    d.press("space")
    d.clear()
    # 二's second stroke from Shift, the first read and shown by then
    d.write([[(0.2, 0.3), (0.7, 0.3)], 0.3, [(0.03, 1), (0.9, 1)]])
    time.sleep(1.2)
    two = d.cands()
    check("二" in two[:3] and "'" not in d.preedit() and d.field_text() == "",
          f"写一横，再从 Shift 划一横，候选 {two[:5]}，编码处「{d.preedit()}」，框里「{d.field_text()}」")
    d.press("backspace")
    # a tap there writes a dot
    d.press("shift")
    time.sleep(1.2)
    check(d.cands() and d.field_text() == "", f"点 Shift，候选 {d.cands()[:5]}")
    d.press("backspace")
    d.slide("t", 0, 6)
    time.sleep(1.2)
    down = d.cands()
    check(down and " " not in d.field_text(), f"从 t 划过空格，候选 {down[:5]}，框里「{d.field_text()}」")
    d.press("backspace")
    d.open_field("url")
    time.sleep(3)
    d.write(STROKES["人"])
    time.sleep(1)
    d.shot("kb", "网址框里写「人」")
    url = d.cands()
    check(url[:1] == ["人"], f"网址框里写「人」，候选 {url[:5]}，框里「{d.field_text()}」")
    d.press("space")
    d.expect_field("人")
    return f"主 {c[:3]}，Shift 起的第二横 {two[:3]}，网址框「人」"


@case("HW-56", mutates="learn", platforms="harmony", needs="harmony:画的键盘上写字")
def hw56(d):
    d.bar("handwriting")
    time.sleep(1)
    # all within the pause: 大 short of its last stroke, two ⌫, and a key that waits for the reading
    d.write(STROKES["大"][:2], "backspace", "backspace")
    time.sleep(1)
    check(not d.preedit() and d.field_text() == "", f"撤掉两笔后编码处「{d.preedit()}」，框里「{d.field_text()}」")
    d.write(STROKES["大"], "space")
    d.expect_field("大")
    d.write(STROKES["大"], "space")
    d.expect_field("大大")
    d.write(STROKES["人"])
    time.sleep(1.5)
    check(d._node("handwriting-on"), "候选栏上没有手写按钮")
    d._tap_node("handwriting-on")
    time.sleep(0.6)
    check(d.preedit() == "人" and not d._node("handwriting-on"), f"关掉手写后编码处「{d.preedit()}」")
    node = d._node(d.field)
    # on the first 大: a tap where the cursor is already moves nothing, and which half of a glyph a fixed offset
    # lands on depends on the field's font and padding; past the first 大 the cursor is after the second
    left, top = map(int, re.findall(r"-?\d+", node["bounds"])[:2])
    d._click(left + 20, top + 60)
    time.sleep(1)
    t = d.field_text()
    check(sorted(t) == sorted("大大人") and not d.preedit(), f"点一下输入框，框里「{t}」，编码处「{d.preedit()}」")
    return f"撤两笔后框里是空的，马上点空格上屏「大」，点一下输入框后「{t}」"


@case("HW-57", mutates=True, platforms="harmony", needs="harmony:剪贴板和手写")
def hw57(d):
    d.fill(d.field, "hello")
    for keys in ("2072 2017", "2072 2019", "2055"):
        d.hdc.sh(f"uitest uiInput keyEvent {keys}")
        time.sleep(0.4)
    d.expect_field("")
    d.bar("handwriting")
    time.sleep(1)
    d.bar("clipboard")
    d.shot("kb", "手写开着，打开剪贴板")
    d._tap_node("clip-paste")
    d.expect_field("hello")
    d.write(STROKES["大"])
    time.sleep(1.5)
    d.press("space")
    d.expect_field("hello大")
    return "手写开着，粘贴键点得动，粘贴后接着写「大」"


@case("HW-58", mutates=True, platforms="harmony", needs="harmony:画的表情面板")
def hw58(d):
    d.bar("handwriting")
    time.sleep(1)
    d.bar("emoji")
    d._await("emoji-list", "表情面板")
    d.press("search")
    d.type("xiao")
    q = d._await("emoji-query", "搜索行")["text"]
    check(q == "xiao" and d.field_text() == "", f"搜索行「{q}」，框里「{d.field_text()}」")
    d.press("back")
    return f"搜索行「{q}」"


case("HW-60", platforms="harmony", needs="manual:真机上看手写一个线程跟不跟手")(lambda d: None)
case("HW-62", needs="jvm:KeyHandwritingRestartUatTest.theFieldRestartedTheCharacterHalfWrittenStaysAndInAnotherFieldItGoes、"
     "KeyHandwritingRestartUatTest.theFieldRestartedThePieceWrittenIsTakenBackBeforeTheFocusOutAndGivenAgainAfter、"
     "HostCasesUatTest.theFieldRestartedTheCharacterHalfWrittenGoesInOnce")(lambda d: None)
case("HW-65", platforms="harmony", needs="harmonyunit:鸿蒙 harness 的 KeySwipesHarness 的 strokeKeysAreWrittenOnAndTypeAgain")(lambda d: None)


case("HW-70", platforms="harmony",
     needs="harmonyunit:鸿蒙 harness 的 TypingHarness 的 whatIsWrittenIsOfferedInTheNextBoxNotPutIn、"
     "whatWasLeftIsOfferedInItsOrderTillPutInOnce、"
     "anOfferGoesAfterEightSecondsAtAKeyATapAndInANumbersField；在键上手写再换框的手工看")(lambda d: None)

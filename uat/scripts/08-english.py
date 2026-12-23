"""uat/08-english.md (B0-英文). The .md is the source of truth; each function follows its case's
前提/操作/预期."""

import time

import uat
from uat import Blocked, block_candidate, case, check, choose, gear, glide_on, keys_at


def en_settings(d):
    gear(d, "英文")


def sym_comma(d):
    """the , of the bottom row (English)"""
    d.press(",")


@case("EN-02", base="B0-英文", mutates="learn", platforms="android,ios,harmony")
def en02(d):
    d.type("teh")
    c = d.cands()
    d.space()
    t = d.field_text()
    check(c[:2] == ["the", "teh"], f"候选 {c[:4]}")
    check(t == "the ", f"框里「{t}」")
    return f"候选 {c[:3]}，框里「{t}」"


case("EN-37", base="B0-英文", platforms="harmony", needs="harmonyunit:BoardsHarness 的 englishWordInTheFieldWhileTyped")(lambda d: None)


def harmony_web(d, key="4"):
    """the UAT build's web page with its one plain field, tapped: the keyboard up with key on it; gives the field's text,
    | at the cursor"""
    b = uat.HARMONY_BUNDLE
    d.hdc.sh(f"hilog -r; aa force-stop {b}; aa start -a EntryAbility -b {b} --ps uat web")
    time.sleep(4)
    web = d._node("uat-web")
    if not web:
        raise Blocked("这个鸿蒙包没有网页框页（要 UAT=1 的包）")
    d._click(*uat._middle(web["bounds"]))
    end = time.time() + 15
    d._keys = d._key_places()
    while key not in d._keys and time.time() < end:
        time.sleep(0.5)
        d._keys = d._key_places()
        # the keyboard comes back in pinyin, its English the nine keys chosen
        if "space" in d._keys and key not in d._keys:
            d.press("lang", after=1.5)
            d._keys = d._key_places()
    if key not in d._keys:
        raise Blocked(f"网页框里的键盘没有 {key}：{sorted(d._keys)[:8]}")
    return lambda: ([l.split("youmo-web: ", 1)[1].rstrip() for l in d.hdc.sh("hilog -x -D 0x5971 | grep 'youmo-web: '")
                     .splitlines() if "youmo-web: " in l] or [None])[-1]


@case("EN-39", base="B0-英文", mutates=True, platforms="harmony", needs="harmony:UAT 包的网页框")
def en39(d):
    d.choose_keyboard("english", "九键")
    shown = harmony_web(d)
    for _ in range(3):
        d.burst(["4", "6", "6", "3", "space"])
        time.sleep(1.5)
    t = shown()
    d.shot("ime", "网页框里快打三遍 4663 空格")
    check(t == "good good good |", f"网页框里是「{t}」")
    return f"网页框里是「{t}」"


@case("EN-38", base="B0-英文", mutates=True, platforms="harmony", needs="harmony:鸿蒙的设置页")
def en38(d):
    d.switch("engine/EnglishSuggest", True)
    d.switch("engine/EnglishSuggest", False, True)
    d.type("teh")
    c = d.cands()
    check("the" in c[:3], f"候选 {c[:4]}")
    return f"候选 {c[:3]}"


@case("EN-19", base="B0-设置", mutates=True)
def en19(d):
    glide_on(d, "英文", "nosuggest")
    d.glide("helo")
    t1 = d.field_text()
    en_settings(d)
    d.switch("单词提示", False)
    d.open_page("text")
    d.switch_im("英文")
    d.glide("helo")
    t2 = d.field_text()
    d.clear()
    d.type("abc")
    d.glide("helo")
    t3 = d.field_text()
    d.bksp()
    t4 = d.field_text()
    d.glide("helo")
    sym_comma(d)
    s = d.screen()
    t5, c5 = d.field_text(s), d.candidates(s)
    check(t1 == "hello ", f"不要提示框里划出「{t1}」")
    check(t2 == "hello ", f"关掉单词提示后划出「{t2}」")
    check(t3 == "abc hello ", f"打 abc 再划「{t3}」")
    check(t4 == "abc", f"退格后「{t4}」")
    check(t5 == "abc hello, " and not c5, f"再划接逗号「{t5}」，候选 {c5[:3]}")
    return f"「{t1}」「{t2}」「{t3}」「{t4}」「{t5}」"


@case("EN-27", base="B0-英文", mutates=True, platforms="android,ios,harmony")
def en27(d):
    d.type("th")
    c = d.cands()
    check("the" in c, f"th 的候选 {c[:6]}")
    block_candidate(d, "the", "长按英文「the」的菜单")
    d.clear()
    d.type("th")
    again = d.cands()
    d.clear()
    check("the" not in again, f"屏蔽后 th 还有 the：{again[:6]}")
    d.type("thw")
    d.cands()
    d.space()
    t = d.field_text()
    check(t != "the ", f"thw 空格后框里「{t}」")
    return f"屏蔽前 {c[:4]}，屏蔽后 {again[:4]}，thw 空格「{t}」（设置里恢复由 JVM 管）"


@case("EN-30", base="B0-英文", mutates="learn")
def en30(d):
    # a capitalised word is corrected only for a key beside: b tapped toward v reads Steve, in the middle as typed
    def typed(at):
        keys_at(d, "hi", [None, None])
        d.space()
        d.tap(d.keys(refresh=True)["shift"], 0.6)
        keys_at(d, "stebe", at)
        d.space()
        return d.field_text() or ""
    edge = typed([None, None, None, (0.05, 0.5), None])
    d.shot("kb", "b 点在靠 v 的边上打 hi Stebe、空格：上屏「hi Steve 」")
    d.clear()
    mid = typed([None] * 5)
    d.clear()
    check(edge.endswith(" Steve "), f"b 靠 v 点的 Stebe 空格后框里「{edge}」，该改成 Steve")
    check(mid.endswith(" Stebe "), f"正中点的 Stebe 空格后框里「{mid}」，该照打的留着")
    return f"靠边「{edge}」；正中「{mid}」"


@case("EN-31", base="B0-英文", mutates=True)
def en31(d):
    d.hide_keyboard()
    gear(d, "英文")
    choose(d, "键盘", "九键")
    d.open_page("text")
    d.switch_im("英文")
    d.clear()
    # when (9436) with 4 slipped onto 5's edge by 4: when; in the middle each key's first letter
    keys_at(d, "9536", [None, (0.03, 0.5), None, None])
    # English's nine keys compose in the field (no code row)
    edge = d.field_text()
    c = d.cands()
    d.shot("kb", "9、5 贴着靠 4 的左边、3、6：框里正在打的是 when，首选 when")
    d.clear()
    keys_at(d, "9536", [None] * 4)
    mid = d.field_text()
    d.clear()
    check(edge == "when" and "when" in c[:3], f"5 贴左边点的 9536：框里「{edge}」，候选 {c[:4]}")
    check(mid == "wjdm", f"四个键都点在正中的 9536：框里「{mid}」")
    return f"贴边「{edge}」{c[:3]}；正中「{mid}」"


def at_sign(d):
    """the @ of a's upward flick (full keyboard)"""
    x, y = d.keys(refresh=True)["a"]
    d.swipe((x, y), (x, y - 120), 150, after=0.6)


@case("EN-32", base="B0-英文", mutates="learn")
def en32(d):
    # a plain text field (no email type): English suggests and spaces there, but not inside the address
    d.type("me")
    at_sign(d)
    d.type("qq")
    d.press(".")
    d.type("com")
    d.space()
    t = d.field_text()
    d.shot("kb", "普通文本框里英文打 me@qq.com 再按空格：框里「me@qq.com 」，点号后没有空格")
    check(t == "me@qq.com ", f"框里「{t}」")
    return f"框里「{t}」"


@case("EN-33", base="B0-英文", mutates="learn")
def en33(d):
    d.type("www")
    d.press(".")
    d.type("qq")
    d.press(".")
    d.type("com")
    d.space()
    t = d.field_text()
    check(t == "www.qq.com ", f"框里「{t}」")
    return f"框里「{t}」"


@case("EN-34", base="B0-英文", mutates="learn")
def en34(d):
    d.type("me")
    at_sign(d)
    d.type("hel")
    d.cands(want="help")
    d.pick("help")
    picked = d.field_text()
    d.press(".")
    d.type("co")
    d.press(".")
    d.type("uk")
    d.space()
    t = d.field_text()
    check(picked == "me@help ", f"点 help 后框里「{picked}」")
    check(t == "me@help.co.uk ", f"接着打 .co.uk 空格后框里「{t}」")
    return f"「{picked}」→「{t}」"


@case("EN-35", base="B0-英文", mutates="learn")
def en35(d):
    d.type("me")
    at_sign(d)
    d.type("qq")
    d.press(".")
    d.type("com")
    d.space()
    d.type("hi")
    d.press(".")
    t = d.field_text()
    check(t == "me@qq.com hi. ", f"框里「{t}」")
    return f"框里「{t}」"


@case("EN-36", base="B0-英文", mutates="learn")
def en36(d):
    from uat import TESTBED
    d.sh(f"am force-stop {TESTBED}")
    d.testbed("search")
    seen = []
    for name in ("autocomplete", "search_framework", "search_appcompat"):
        n = d.wait(lambda s: next((x for x in s.app() if x.rid == name and x.pkg == TESTBED), None), 15,
                   what=f"测试台的 {name} 框")
        d.tap(n.c, 1.5)
        d.page = None
        d.host = None
        d._keys = None
        d.switch_im("英文")
        d.type("teh")
        c = d.cands()
        d.space()
        time.sleep(0.5)
        t = d.testbed_state()[name]["text"]
        seen.append(f"{name}: 候选 {c[:3]}，框里「{t}」")
        check("the" in c[:3], f"{name} 候选 {c[:4]}")
        check(t == "the ", f"{name} 框里「{t}」")
    return "；".join(seen)
case("EN-40", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 testEnglishWebSent；真的聊天网页手工看")(lambda d: None)


@case("EN-41", base="B0-英文", mutates=True)
def en41(d):
    en_settings(d)
    d.switch("句首自动大写", True)
    field = uat.script("02-keyboard").testbed_field
    seen = []
    for rid, page in (("no_suggestions", "types"), ("pw_visible", "types"), ("uri", "types"), ("email", "types"), ("terminal", "behavior")):
        field(d, rid, page=page)
        d.page = None
        d.host = None
        d._keys = None
        d.switch_im("英文")
        d.type("teh")
        code = rid != "no_suggestions"
        c = d.cands(timeout=2) if code else d.cands(want="he")
        if not code:
            d.space()
        time.sleep(0.5)
        f = d.testbed_state()[rid]
        t = f.get("text", f.get("value"))
        seen.append(f"{rid}: 候选 {c[:3]}，框里「{t}」")
        if code:
            check(not c, f"{rid} 候选 {c[:4]}")
            check(t == "teh" or f.get("length") == 3, f"{rid} 框里 {f}")
        else:
            check("The" in c[:3], f"{rid} 候选 {c[:4]}")
            check(t == "The ", f"{rid} 框里「{t}」")
    return "；".join(seen)


@case("EN-43", base="B0-英文", mutates=True)
def en43(d):
    en_settings(d)
    d.switch("自动加空格", False)
    d.open_page("text")
    d.switch_im("英文")
    d.type("teh")
    d.cands(want="the")
    d.pick("the")
    t1 = d.field_text()
    d.space()
    offered = d.cands()
    d.space()
    t2 = d.field_text()
    d.type("teh")
    sym_comma(d)
    t3 = d.field_text()
    check(t1 == "the", f"点候选后框里「{t1}」")
    check(offered, "点候选后按空格没出联想")
    check(t2 == "the. ", f"再按空格后框里「{t2}」")
    check(t3 == "the. the,", f"接逗号后框里「{t3}」")
    return f"「{t1}」联想 {offered[:3]}「{t2}」「{t3}」"


case("EN-61", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 testEnglishFullWebField、testEnglishFieldsOfTheAppsOwn，harness 的 EditingHarnessTests.testFullPage、testPageWithRoom；Safari 里的网页框手工看")(lambda d: None)


@case("EN-60", base="B0-英文", mutates=True, platforms="harmony", needs="harmony:鸿蒙的英文词库页",
      covers="EN-04")
def en60(d):
    d.type("teh ")
    d.expect_field("the ")
    d.press("backspace")
    d.expect_field("teh")
    d.type(" ")
    d.type("teh ")
    d.expect_field("teh teh ")
    # the page asks for the list, and the keyboard answers at its next field
    d.app_page("words-english")
    d.back_to_field()
    d.app_page("words-english")
    time.sleep(1)
    layout = d.hdc.layout()
    texts = [t for t in uat._layout_texts(layout) if t]
    at = next((k.rsplit("-", 1)[1] for k in uat._layout_nodes(layout, "english-restore-")), None)
    check("teh" in texts and at is not None, f"英文词库里没有不再自动改的「teh」：{texts}")
    said = [t for t in texts if "不再自动改" in (t or "") or "不自动改" in (t or "")]
    d.shot("full", "英文词库：teh 标着不再自动改")
    d._tap_node(f"english-restore-{at}")
    time.sleep(1)
    d.back_to_field()
    d.clear()
    # the keyboard may have come up on its first input method
    d.type("teh")
    if d.cands()[:1] != ["the"]:
        d.clear()
        d.press("lang", after=0.5)
        d.type("teh")
    d.type(" ")
    t = d.expect_field("the ")
    check(said, "「teh」没标着不再自动改")
    return f"退格恢复原样、以后不改（{said[0]}）；恢复后又改成「{t}」"

"""uat/11-quick-unicode.md. The .md is the source of truth; each function follows its case's
前提/操作/预期."""
import os
import tempfile
import time

import uat
from uat import PKG, Blocked, app_prefs, case, check, script, BAR_BOTTOM


def bar_label(d, s=None):
    if d.platform != "android":
        return d.bar_texts()
    s = s or d.screen()
    return [n.text for n in s.ime() if n.text and n.c[1] < BAR_BOTTOM]


# the 符 key's name on the keyboards that log or label keys by name
QUICK_KEY = {"harmony": "symbols", "ios": "symbols"}


def quick(d):
    if d.platform != "android":
        d.hold_key(QUICK_KEY[d.platform])
        return
    k = d.key_node("符")
    d.hold(k.c, 900)
    time.sleep(0.6)


@case("QU-01", platforms="android,ios,harmony")
def qu01(d):
    quick(d)
    lab = bar_label(d)
    check(any("快速输入" in x for x in lab), f"栏上 {lab}")
    return f"栏上 {lab[:3]}"


case("QU-12", needs="jvm:NineSceneGesturesTest.eachKeyIsWiredAsCommitted、KeyHandwritingUatTest.outOfQuickInputTheLettersAreWrittenOnAgain、"
              "QuickPhraseKeyboardUatTest.theZhuyinKeyboardsLendTheirPlaceToTheFullKeyboard")(lambda d: None)


case("QU-20", needs="release:要一份 v0.5.0 正式版做的「备份全部」")(lambda d: None)


case("QU-302", needs="manual:点、长按编码行移光标，看还在不在快速输入；规则由 Rust 的测试断言",
     platforms="android,ios,harmony")(lambda d: None)
case("QU-24", needs="manual:要切到别的输入法后在后台杀掉应用进程再让系统恢复编辑框")(lambda d: None)


# fcitx's data is in the app's own files: root copies the file in, the app's owner and label given
QUICK_DIR = f"/data/data/{PKG}/files/host-data/data/quickphrase.d"


def put_mine(d, text):
    """[text] as the user's mine.mb, the app stopped first (the keyboard reads the file at its start)"""
    d.sh(f"am force-stop {PKG}")
    with tempfile.TemporaryDirectory() as tmp:
        src = os.path.join(tmp, "mine.mb")
        with open(src, "w", encoding="utf-8") as f:
            f.write(text)
        d.adb("push", src, "/data/local/tmp/mine.mb", check=True)
    owner = f"$(stat -c %u:%g /data/data/{PKG})"
    out = d.root(f"mkdir -p {QUICK_DIR} && cp /data/local/tmp/mine.mb {QUICK_DIR}/mine.mb && "
                 f"chown -R {owner} /data/data/{PKG}/files/host-data && restorecon -R /data/data/{PKG}/files/host-data "
                 f"&& echo copied; rm -f /data/local/tmp/mine.mb")
    if "copied" not in out:
        raise Blocked(f"mine.mb 没有复制进去：{out.strip()[:200]}")
    d.open_page("text")


@case("QU-25", mutates=True, visual=True)
def qu25(d):
    # a file of before (version 1): the notes typed into the keys, converted as it is read
    put_mine(d, "#wz百度 www.baidu.com\n#wz新浪 www.sina.com.cn\n")
    quick(d)
    # a note makes a candidate wider: the bar holds one of the two, the list opened holds both
    s = d.screen()
    more = s.find(desc="展开候选词列表", where="ime")
    if more:
        d.tap(more.c, 0.8)
        s = d.screen()
    lab = [n.text for n in s.ime() if n.text]
    d.shot("kb", "快速输入什么都不打，候选展开：两条，旁边是注释")
    check(any("www.baidu.com" in x for x in lab) and any("www.sina.com.cn" in x for x in lab), f"候选 {lab}")
    check(any("百度" in x for x in lab) and any("新浪" in x for x in lab), f"注释没在候选旁边：{lab}")
    check(not any("#wz" in x for x in lab), f"关键词没拆开：{lab}")
    sina = next(n for n in s.ime() if n.text and "www.sina.com.cn" in n.text)
    d.tap(sina.c, 0.6)
    got = d.field_text()
    check(got == "www.sina.com.cn", f"框里是 {got!r}")
    return f"候选 {lab[:4]}，点新浪上屏 {got}"


@case("QU-29", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的快速输入")
def qu29(d):
    d.app_page("quick-phrases")
    for key, content in (("dz", "addr-1"), ("ml", "mail-2")):
        d._tap_node("quick-add")
        d.fill("quick-key", key)
        d.fill("quick-content", content)
        d._tap_node("quick-ok")
    d.shot("kb", "快速输入页：两条")
    d.back_to_field()
    d.bar("quick_input")
    c = d.cands(want="mail-2")
    d.shot("kb", "快速输入什么都不打")
    at = [next((i for i, t in enumerate(c) if w in t), None) for w in ("mail-2", "addr-1")]
    check(None not in at and at[0] < at[1], f"候选 {c[:5]}")
    d.type("d")
    c = d.cands(want="addr-1")
    check("addr-1" in c[0] and not any("mail-2" in t for t in c), f"打 d 的候选 {c[:5]}")
    d.pick(1)
    d.expect_field("addr-1")
    d.bar("quick_input")
    c = d.cands(want="addr-1")
    mine = [t for t in c if "addr-1" in t or "mail-2" in t]
    check("addr-1" in mine[0], f"再打开的候选 {c[:5]}")
    d.pick(next(i for i, t in enumerate(c, 1) if "添加" in t))
    time.sleep(2)
    check(d._node("quick-key"), "＋添加没打开新加快速输入")
    d.app_page("quick-phrases")
    d._tap_node("quick-0")
    d.fill("quick-note", "note3")
    d._tap_node("quick-ok")
    d.app_page("quick-phrases")
    d._tap_node("quick-0")
    note = (d._node("quick-note") or {}).get("text")
    check(note == "note3", f"改过的注释是「{note}」")
    d._tap_node("quick-delete")
    d.app_page("quick-phrases")
    check(d._node("quick-0") and not d._node("quick-1"), "删一条后剩的不是一条")
    return f"打 d 出 addr-1，用过的在最前 {mine}"


@case("QU-30", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的快速输入")
def qu30(d):
    d.app_page("quick-phrases")
    for key, content in (("dz", "addr-1"), ("dz9", "work-9")):
        d._tap_node("quick-add")
        d.fill("quick-key", key)
        d.fill("quick-content", content)
        d._tap_node("quick-ok")
    d.back_to_field()
    d.bar("quick_input")
    d.type("dz")
    d.press("numbers", after=1)
    d._keys = None
    d.press("9", after=1)
    code, typed, c = d.preedit(), d.field_text(), d.cands(want="work-9")
    d.shot("kb", "快速输入里点数字键盘的 9")
    check(typed == "" and code.endswith("dz9"), f"框里是 {typed!r}，码行 {code!r}")
    d.pick(next(i for i, t in enumerate(c, 1) if "work-9" in t))
    d.expect_field("work-9")
    d.press("back", after=1)
    d._keys = None
    d.bar("quick_input")
    d.type("dz")
    d.press("numbers", after=1)
    d._tap_node("side--")
    minus, typed = d.preedit(), d.field_text()
    check(typed == "work-9" and minus.endswith("dz-"), f"点左列的 - 后框里是 {typed!r}，码行 {minus!r}")
    return f"码行 {code}，候选 {c[:3]}"


def _hm_hold_key(d, name):
    if not d._keys or name not in d._keys:
        d._keys = d._key_places()
    if name not in d._keys:
        raise Blocked(f"鸿蒙的键盘上没有键 {name!r}")
    x, y = d._keys[name]
    d.hdc.sh(f"uitest uiInput longClick {x} {y}")
    time.sleep(0.8)


@case("QU-301", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的快速输入")
def qu301(d):
    d.app_page("quick-phrases")
    d._tap_node("quick-add")
    d.fill("quick-key", "dz")
    d.fill("quick-content", "addr-1")
    d._tap_node("quick-ok")
    d.back_to_field()
    _hm_hold_key(d, "numbers")
    d._keys = None
    d.type("degree")
    c = d.cands(want="°")
    check(any(t.split(" ", 1)[0] == "°" for t in c), f"Unicode 打 degree 后候选 {c[:5]}")
    d.pick("°")
    check(d.field_text() == "°", f"点「°」后框里是 {d.field_text()!r}")
    _hm_hold_key(d, "symbols")
    d.type("dz")
    c = d.cands(want="addr-1")
    check(any("addr-1" in t for t in c), f"快速输入打 dz 后候选 {c[:5]}")
    d.pick(next(t for t in c if "addr-1" in t))
    check(d.field_text() == "°addr-1", f"点 addr-1 后框里是 {d.field_text()!r}")
    return f"Unicode 候选 {c[:3]}"


@case("QU-31", mutates=True, visual=True)
def qu31(d):
    put_mine(d, "#wz｜百度 www.baidu.com\n#wz｜新浪 www.sina.com.cn\n")
    app_prefs(d, {"quick_phrase_list": True})
    d.open_page("text")
    quick(d)
    s = d.screen()
    rows = [n.text for n in s.ime() if n.text and n.text.startswith(("百度", "新浪"))]
    check(len(rows) == 2, f"列表里的行：{rows}")
    check(not d.key_node("q", s), "列表打开时键盘还在")
    d.shot("kb", "键盘的位置一条条列出")
    row = next(n for n in s.ime() if n.text and n.text.startswith("新浪"))
    d.tap(row.c, 0.8)
    t = d.field_text(d.screen())
    check(t == "www.sina.com.cn", f"点了「新浪」框里「{t}」")
    check(d.key_node("q"), "上屏后没有回到键盘")
    quick(d)
    back = d.screen().find(desc="返回键盘", where="ime")
    check(back, "列表的栏上没有 ←")
    d.tap(back.c, 0.8)
    check(d.key_node("q"), "点 ← 后没有回到键盘")
    app_prefs(d, {"quick_phrase_list": False})
    d.open_page("text")
    quick(d)
    check(d.key_node("q"), "关掉列表后键盘不在")
    return f"列表两行 {rows}，点一行上屏「{t}」；← 回到键盘；关掉后照旧是候选栏"


@case("QU-32", mutates=True)
def qu32(d):
    script("05-toolbar").copy_word(d, "公园")
    p = script("04-panels")
    p.testbed_page(d, "types")
    seen = []
    for rid in ("text", "pw_text", "no_learning"):
        p.tb_field(d, rid)
        k = d.key_node("123")
        d.hold(k.c, 900)
        time.sleep(0.8)
        lab = bar_label(d)
        c = d.cands(timeout=2)
        check(any("Unicode" in x for x in lab), f"{rid}：栏上 {lab}")
        check(not any("公" in t or "园" in t for t in c), f"{rid}：Unicode 一打开就列出了剪贴板 {c[:5]}")
        check(not c, f"{rid}：候选区不空 {c[:5]}")
        d.bksp()
        seen.append(f"{rid} 栏上 {[x for x in lab if 'Unicode' in x][:1]}、候选 {len(c)} 个")
    return "；".join(seen)


@case("QU-33", mutates=True)
def qu33(d):
    d.open_page("text")
    d.tap(d.key_node("123").c, 0.6)
    check(d.key_node("=") and not d.key_node("q"), "点 123 后不是数字键盘")
    quick(d)
    lab = bar_label(d)
    check(any("快速输入" in x for x in lab), f"栏上 {lab}")
    check(d.key_node("q") and not d.key_node("="), "数字键盘上进快速输入后不是字母键盘")
    d.shot("kb", "从数字键盘进快速输入：字母键盘")
    d.bksp()
    lab = bar_label(d)
    check(not any("快速输入" in x for x in lab), f"退格后栏上 {lab}")
    check(d.key_node("q"), "退出快速输入后不在字母键盘")
    return "数字键盘上长按「符」进快速输入换到字母键盘，退出后留在字母键盘"


case("QU-310", platforms="harmony", needs="manual:鸿蒙展开候选和快速输入列表里的小字、长按菜单")(lambda d: None)
case("QU-330", platforms="ios", needs="iosunit:QuickInputHarnessTests 的 testNotesAllTheWayDown")(lambda d: None)
case("QU-331", platforms="ios", needs="iosunit:QuickInputHarnessTests 的 testAddSavesTheSelectionOrTheCopy、testAddSaysWhatAPasteSays、testAPasswordShownIsNotSaved、testTheListIsSeenByFolders，FullAccessHarnessTests 的 testQuickPhrasesSayWhy")(lambda d: None)
case("QU-332", platforms="ios", needs="iosunit:QuickInputHarnessTests 的 testAnEntryHeldIsDeletedAndPutBack，FullAccessHarnessTests 的 testQuickPhrasesSayWhy")(lambda d: None)


@case("QU-320", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的快速输入",
      covers="QU-27")
def qu320(d):
    words = script("13-words")
    d.app_page("quick-phrases")
    with tempfile.TemporaryDirectory() as tmp:
        p = os.path.join(tmp, "old.mb")
        with open(p, "w", encoding="utf-8") as f:
            f.write("#wz百度 www.baidu.com\n#wz新浪 www.sina.com.cn\n地址 北京市海淀区\n")
        words.hm_import(d, "quick-import", p)
    rows = words.hm_rows(d, "quick-")
    chip = (d._node("quick-keyless") or {}).get("text", "")
    why = (d._node("quick-keyless-why") or {}).get("text", "")
    d.shot("full", "快速输入：导入的三条，一条待补关键词")
    d.back_to_field()
    d.bar("quick_input")
    d._await("cand-0", "快速输入的候选", 8)
    # a long phrase alone fills the bar
    d._tap_node("expand")
    time.sleep(1)
    listed = [t for t in uat._layout_texts(d.hdc.layout()) if t]
    d.shot("kb", "什么都不打，展开候选")
    d.app_page("quick-phrases")
    d._tap_node("quick-keyless")
    d._tap_node("quick-0")
    note = (d._node("quick-note") or {}).get("text")
    d.fill("quick-key", "dz")
    d._tap_node("quick-ok")
    time.sleep(1)
    left = d._node("quick-keyless") or d._node("quick-keyless-why")
    d.back_to_field()
    d.bar("quick_input")
    d.type("dz")
    c = d.cands(want="北京市海淀区")
    text = " ".join(rows)
    check(len(rows) == 3 and "#wz" in text and "百度" in text and "新浪" in text and "没有关键词" in text, f"导入后列着 {rows}")
    check("(1)" in chip and "待补关键词" in chip, f"目录条里是「{chip}」")
    check("有 1 条没有关键词" in why, f"目录条上面写的是「{why}」")
    check(any("北京市海淀区" in t for t in listed), f"什么都不打时键盘上没列出没有关键词的那条：{listed[:5]}")
    check(note == "地址", f"那一条的注释是「{note}」")
    check(left is None, "补上关键词后「待补关键词」还在")
    check("北京市海淀区" in c[0], f"打 dz 的候选 {c[:3]}")
    return f"导入 {rows}；「{chip}」；补上后打 dz 出 {c[0]}"

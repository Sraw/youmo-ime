"""uat/01-setup.md. The .md is the source of truth; each function follows its case's 前提/操作/预期."""
import os
import re
import tempfile
import time

from uat import HARMONY_BUNDLE, IME, PKG, Blocked, _layout_texts, add_im, case, check, import_packs, in_picker, install, open_url


@case("SET-01", base="B0", mutates=True)
def set01(d):
    # 前提: the version under test reinstalled, another keyboard current
    path = d.sh(f"pm path {PKG}").strip().replace("package:", "").splitlines()[0]
    copied = d.sh(f"cp {path} /data/local/tmp/uat-youmo.apk && cmp {path} /data/local/tmp/uat-youmo.apk && echo same")
    if "same" not in copied:
        raise Blocked(f"复制安装包失败：{copied.strip()[:120]}")
    d.sh(f"pm uninstall {PKG}")
    out = d.sh("pm install -r /data/local/tmp/uat-youmo.apk")
    if "Success" not in out:
        install(d, d.voice, voice_fun=d.voice_fun)   # the host's APK back and its packs: the rest of the run needs them
        raise Blocked(f"重装失败：{out.strip()}")
    d.sh("ime set com.android.inputmethod.latin/.LatinIME")
    d.sh(f"am start -W -n {PKG}/org.fcitx.fcitx5.android.ui.main.MainActivity")
    time.sleep(1.5)
    s = d.screen()
    t0 = s.texts()
    # a debug build's title ends in 「 (调试)」
    check(any(t.startswith("欢迎使用幽默输入法") for t in t0) and s.find(text="开始"), f"引导第一页是 {t0[:8]}")
    d.tap(s.find(text="开始").c, 1.0)
    s = d.screen()
    t1 = s.texts()
    check(any("启用输入法" in t for t in t1), f"向导第一步是 {t1[:8]}")
    # formerly PR-29: the restore offer is a line under step 1, not a dialog, and opens the file picker
    d.step("从备份恢复一行")
    row = s.find(text="以前用过？从备份恢复")
    check(row, f"向导第一步没有「以前用过？从备份恢复」：{t1[:8]}")
    check(not any(n.rid == "button1" for n in s.nodes), "向导第一步弹了对话框")
    d.tap(row.c, 0.5)
    in_picker(d)
    top = d.top_activity()
    check("documentsui" in top, f"点了以后是 {top}，不是文件选择器")
    d.back(1.5)
    d.step("启用输入法")
    s = d.screen()
    t1 = s.texts()
    check(any("启用输入法" in t for t in t1), f"从文件选择器返回后是 {t1[:8]}")
    btn = next((n for n in s.app() if n.cls == "Button" and n.text == "去启用"), None)
    if not btn:
        raise Blocked(f"向导第一步没有按钮：{t1[:8]}")
    d.tap(btn.c, 2.0)
    # the system's 屏幕键盘 page: our row's switch, then the warning's 确定
    s = d.screen()
    sws = [n for n in s.nodes if n.cls == "Switch"]
    ours = next((n for n in s.nodes if n.text.startswith("幽默")), None)
    sw = next((w for w in sws if ours and w.b[1] >= ours.b[1] - 60), sws[-1] if sws else None)
    if not sw:
        raise Blocked(f"系统屏幕键盘页没有开关：{s.texts(where='all')[:10]}")
    d.tap(sw.c, 1.2)
    for _ in range(3):
        s = d.screen()
        ok = next((n for n in s.nodes if n.text in ("确定", "OK") and n.clickable), None)
        if not ok:
            break
        d.tap(ok.c, 1.0)
    d.back(1.5)
    s = d.screen()
    nxt = s.find(text="下一步")
    if not nxt:
        raise Blocked(f"回到向导第一步后 {s.texts(where='all')[:8]}")
    d.tap(nxt.c, 1.2)
    s = d.screen()
    t2 = s.texts()
    check(any("选为默认输入法" in t for t in t2) and s.find(text="选择输入法"),
          f"向导第二步是 {t2[:8]}")
    d.tap(s.find(text="选择输入法").c, 1.5)
    s = d.screen()
    pick = [n for n in s.nodes if n.text.startswith("幽默")]
    if not pick:
        raise Blocked(f"选择输入法里没有幽默输入法：{s.texts(where='all')[:10]}")
    d.tap(pick[-1].c, 2.0)
    # the rest of the guide skipped: no packs yet, the input methods kept, the feature pages
    d.step("跳过引导的其余几页")
    for title, skip in (("默认输入法", "下一步"), ("导入文字包", "跳过"), ("选中文输入法", "跳过"), (None, "跳过介绍")):
        s = d.wait(lambda x: x if x.find(text=skip) and (title is None or x.find(contains=title)) else None,
                   timeout=15, what=f"{title or '功能介绍'}的「{skip}」")
        d.tap(next(n for n in s.app() if n.text == skip).c, 1.2)
    s = d.screen()
    check(d.at_home(s), f"跳过介绍后是 {s.texts()[:8]}")
    cur = d.sh("settings get secure default_input_method").strip()
    check(cur == IME, f"系统当前输入法是 {cur}")
    d.open_page("text")
    # a fresh install has no packs: the keyboard asks for the text pack, then types once it is imported
    d.step("没有文字包时键盘上提示导入")
    d.wait(lambda x: x.find(contains="需要导入文字包", where="ime"), 20, what="键盘上的「需要导入文字包」")
    import_packs(d, d.voice, d.voice_fun)
    # a release build imports through the 资源包 page and is left on the settings: the field again
    d.open_page("text")
    # then it loads its data: the space key reads （不可用） for a while
    end = time.time() + 60
    while "拼音" not in d.im_label() and time.time() < end:
        time.sleep(1.0)
    lab = d.im_label()
    check("拼音" in lab, f"空格键上是「{lab}」")
    return "引导的启用、选为默认两步，其余跳过后是设置首页；键盘先提示导入文字包，导入后是幽默输入法（拼音）"


@case("SET-09", base="B0", mutates=True)
def set09(d):
    g = d.keys(refresh=True)["globe"]
    d.hold(g, 900)
    time.sleep(1.0)
    s = d.screen()
    t = s.texts(where="all")
    check(any("选择输入法" in x for x in t), f"长按后屏幕上 {t[:10]}")
    # ours lists each added input method, then the other keyboard apps
    i = next(i for i, x in enumerate(t) if "选择输入法" in x)
    items = t[i + 1:i + 8]
    # the other: AOSP's keyboard on redroid, Gboard on the emulator's google_apis image
    check(any(x == "拼音" for x in items) and any(x == "英文" for x in items)
          and any("Android" in x or "键盘" in x or "Gboard" in x for x in items)
          and any("系统输入法设置" in x for x in t), f"选择框里 {items}")
    d.back(0.8)
    return f"选择输入法框：{items[:4]}"


@case("SET-26", base="B0", mutates=True)
def set26(d):
    add_im(d, "五笔")
    d.open_page("text")
    check("拼音" in d.im_label(), f"开始时空格键上是「{d.im_label()}」")
    g = d.keys(refresh=True)["globe"]
    # two taps well inside 1.5 s: the coordinates once, no screen read between them
    d.tap(g, 0.3)
    d.tap(g, 1.0)
    run = d.im_label()
    check("五笔" in run, f"连点两下后空格键上是「{run}」（应是五笔，经过英文）")
    # the password field's own English must not become the one gone back to
    open_url(d, "password")
    time.sleep(0.6)
    d._keys = None
    pw = d.im_label()
    check("英文" in pw, f"「密码」框里空格键上是「{pw}」")
    d.open_page("text")
    back = d.im_label()
    check("五笔" in back, f"回到「普通文本」空格键上是「{back}」（应是五笔）")
    g = d.keys(refresh=True)["globe"]
    said = []
    for _ in range(3):
        time.sleep(2.0)
        d.tap(g, 1.0)
        said.append(d.im_label())
    want = ["拼音", "五笔", "拼音"]
    check(all(w in x for w, x in zip(want, said)), f"隔 2 秒的三下：{said}（应是 {want}）")
    # back to 五笔, then at once on from 拼音 past it: 英文, not 拼音 again
    time.sleep(2.0)
    d.tap(g, 0.3)
    d.tap(g, 1.0)
    on = d.im_label()
    check("英文" in on, f"隔一会儿再连点两下后空格键上是「{on}」（应是英文：五笔之后接着从拼音往下数）")
    return f"连点两下到「{run}」，进出密码框「{pw}」→「{back}」，隔一会儿的三下 {said}，再连点两下到「{on}」"


case("SET-11", needs="manual:要上游 Fcitx5 for Android 导出的备份")(lambda d: None)
case("SET-16", needs="release:要 0.7.0 的正式包覆盖安装，Android 14 以上；发版时手动跑")(lambda d: None)
case("SET-31", needs="release:要上一版的正式包覆盖安装（先回桌面，装完等 5 秒再回输入框）；发版时手动跑")(lambda d: None)
case("SET-28", needs="manual:鸿蒙、iOS 上照 SET-26 点地球键；规则是同一份 Rust，cargo test 查")(lambda d: None)
case("SET-17", needs="release:全新安装这一版正式版，导入文字包前各页不崩溃、词库各页说先导入文字包，导入后能打字，开发者页只有出错次数；发版时手动跑")(lambda d: None)


def harmony_typed(d, keys, want):
    d.type(keys)
    c = d.cands(want=want)
    check(want in c, f"{keys} 的候选 {c[:5]}，键盘上的提示「{d.gate()}」")
    return c


def harmony_pinned(d):
    """ni's second candidate pinned first, the field empty again"""
    d.type("ni")
    word = d.cands()[1]
    d.hold(2)
    d.menu_tap("固定首位")
    d.clear()
    return word


def harmony_first(d, word):
    d.type("ni")
    c = d.cands()
    check(c[:1] == [word], f"固定的是「{word}」，候选 {c[:4]}，键盘上的提示「{d.gate()}」")


HARMONY_PACK = "harmony:鸿蒙的首页导入文字包"
HARMONY_NO_PACK = "harmony,nopack:鸿蒙的首页导入文字包，用不带文字包的测试包"
NO_PACK = "需要导入文字包才能打字"
OWN_PACK = "随应用自带，v"


def harmony_own(d, own):
    """the build with its text pack or the one without, by the modules installed: the home page says the same of a pack that
    is not there and of one that does not read"""
    dump = d.hdc.sh(f"bm dump -n {HARMONY_BUNDLE}")
    if '"entry"' not in dump:
        raise Blocked(f"bm dump 没列出装着的鸿蒙包：{dump.strip()[:80]}")
    if ('"textpack"' in dump) != own:
        raise Blocked("这个鸿蒙包没带文字包：用 TEXT_PACK=… 编，HAP 之后再装 HSP" if own else "这个鸿蒙包自带文字包：不给 TEXT_PACK 编一个，卸掉原来的再装")


@case("SET-18", base="B0", mutates=True, platforms="harmony", needs=HARMONY_NO_PACK,
      covers="ST-60")
def set18(d):
    harmony_own(d, False)
    d.delete_pack()
    check(d.gate() == NO_PACK, f"键盘上的提示「{d.gate()}」")
    d._tap_node("gate-title")
    time.sleep(1.5)
    state = d.pack_state()
    check(state == "还没有文字包，导入后才能打字", f"首页「{state}」")
    # the browser and 123's page are looked at by hand (the emulator may have no network)
    check(d.home_node("pack-download"), "首页没有文字包的下载说明")
    for page in ("GitHub 下载", "123 云盘下载"):
        check(d.home_node(f"pack-download-{page}"), f"首页没有「{page}」")
    if not d.gate():
        d._refocus()
    d._tap_node("gate-switch")
    time.sleep(1.5)
    check(not d.gate(), f"切换后还是「{d.gate()}」")
    return f"「{NO_PACK}」，首页「{state}」，能切走"


@case("SET-19", base="B0", mutates=True, platforms="harmony", needs=HARMONY_NO_PACK,
      covers="ST-62")
def set19(d):
    harmony_own(d, False)
    d.delete_pack()
    said = d.import_pack()
    check(said.startswith("已导入文字包 v"), f"说「{said}」")
    state = d.pack_state()
    check(state.startswith("文字包 v"), f"首页「{state}」")
    voice = (d.home_node("voice-pack-state") or {}).get("text", "")
    check(voice.startswith("还没有语音包"), f"首页语音包一行「{voice}」")
    c = harmony_typed(d, "nihao", "你好")
    return f"「{said}」，「{voice}」，候选 {c[:3]}"


@case("SET-20", base="B0", mutates=True, platforms="harmony", needs=HARMONY_NO_PACK)
def set20(d):
    harmony_own(d, False)
    word = harmony_pinned(d)
    said = d.import_pack()
    check(said.startswith("已导入文字包 v"), f"说「{said}」")
    harmony_first(d, word)
    return f"「{said}」，固定的「{word}」还在第 1 个"


@case("SET-21", base="B0", mutates=True, platforms="harmony", needs=HARMONY_NO_PACK,
      covers="ST-63")
def set21(d):
    harmony_own(d, False)
    with tempfile.TemporaryDirectory() as tmp:
        cut = os.path.join(tmp, "cut.youmopack")
        with open(d.pack_file(), "rb") as whole, open(cut, "wb") as f:
            f.write(whole.read(1 << 20))
        said = d.import_pack(cut)
        other = os.path.join(tmp, "note.youmopack")
        with open(other, "w") as f:
            f.write("not a pack")
        none = d.import_pack(other)
    check(said.startswith("导入失败：包里的文件坏了"), f"说「{said}」")
    check(none == "导入失败：不是幽默输入法的资源包", f"选了不是资源包的文件，说「{none}」")
    state = d.pack_state()
    check(state.startswith("文字包 v"), f"首页「{state}」")
    c = harmony_typed(d, "nihao", "你好")
    again = d.import_pack()
    check(again.startswith("已导入文字包 v"), f"同一个包再导入一次，说「{again}」")
    return f"「{said}」「{none}」「{again}」，候选 {c[:3]}"


@case("SET-22", base="B0", mutates=True, platforms="harmony", needs=HARMONY_NO_PACK)
def set22(d):
    harmony_own(d, False)
    word = harmony_pinned(d)
    d.delete_pack()
    check(d.gate() == NO_PACK, f"键盘上的提示「{d.gate()}」")
    d.import_pack()
    harmony_first(d, word)
    return f"固定的「{word}」还在第 1 个"


@case("SET-41", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PACK)
def set41(d):
    harmony_own(d, True)
    check(not d.gate(), f"键盘上的提示「{d.gate()}」")
    c = harmony_typed(d, "nihao", "你好")
    state = d.pack_state()
    check(state.startswith(OWN_PACK), f"首页「{state}」")
    # what is not there is looked for beside what is, both on the screen
    d._home()
    d._scroll_to("pack-import")
    button = (d._node("pack-import") or {}).get("text", "")
    check(button == "导入更新的文字包", f"文字包的按钮是「{button}」")
    check(d._node("pack-state") and not d._node("pack-delete"), "没导入过文字包，首页却有「删除」（或看不到文字包那一行）")
    d._scroll_to("open-settings", back=True)
    check(d._node("home-step-on") and not d._node("home-step-pack"), "「开始使用」里还有导入文字包（或看不到那几步）")
    return f"首页「{state}」，候选 {c[:3]}"


@case("SET-47", base="B0", mutates=True, platforms="harmony", needs="harmony:鸿蒙的首页",
      covers="SET-01")
def set47(d):
    b, system = HARMONY_BUNDLE, "com.huawei.hmos.inputmethod"

    def looks():
        d.hdc.sh(f"aa start -a EntryAbility -b {b}")
        # with the keyboard off the first-run guide is over the home page (GD-24): 跳过 leaves it
        d.at_home()
        time.sleep(1)
        d._home()
        layout = d.hdc.layout()
        return {"title": next((t for t in _layout_texts(layout) if t in ("开始使用", "已经可以用了")), ""),
                **{i: d._node(i, layout) is not None for i in ("home-step-on", "home-system-settings", "home-pick-keyboard")}}
    d.hdc.sh(f"ime -s {system}; ime -d {b}; aa force-stop {b}")
    try:
        new = looks()
        d.shot("full", "没打开过：两步都没打勾，有「去系统设置」")
        d._tap_node("home-system-settings")
        time.sleep(3)
        settings = d.hdc.layout()
        d.shot("full", "系统设置里打开幽默输入法的地方")
        left = d._node("home-step-on", settings) is None
    finally:
        d.hdc.sh(f"ime -e {b} -f; aa force-stop com.huawei.hmos.settings")
    on = looks()
    d.hdc.sh(f"ime -s {b}")
    done = looks()
    d._refocus()
    d._keys = None
    c = harmony_typed(d, "nihao", "你好")
    check(new == {"title": "开始使用", "home-step-on": True, "home-system-settings": True, "home-pick-keyboard": False}, f"没打开过，首页是 {new}")
    check(left, "点「去系统设置」没离开首页")
    check(on == {"title": "开始使用", "home-step-on": True, "home-system-settings": False, "home-pick-keyboard": True}, f"打开以后，首页是 {on}")
    check(done["title"] == "已经可以用了", f"选作当前输入法以后，首页是 {done}")
    return f"没打开 → 打开 → 选作当前，首页跟着变；候选 {c[:3]}"


case("SET-42", needs="release:鸿蒙，要装着 0.7.3、导入过它的文字包、学过词，再更新到这一版，两种先后各一遍；发版时手动跑")(lambda d: None)
case("SET-43", needs="release:鸿蒙，要认测试密钥的测试包和测试密钥签的更新的文字包（做法见 uat/README.md）；发版时手动跑")(lambda d: None)
case("SET-45", platforms="harmony", needs="manual:鸿蒙，要两个测试包，一个能读下一种格式的文字包（做法见 uat/README.md）")(lambda d: None)
case("SET-48", platforms="harmony", needs="manual:鸿蒙，要测试密钥签的新旧两个文字包和语音包")(lambda d: None)
case("SET-46", platforms="harmony", needs="manual:鸿蒙，要自带文字包、没有数据组的测试包")(lambda d: None)


@case("SET-44", base="B0", mutates=True, platforms="harmony", needs=HARMONY_PACK)
def set44(d):
    harmony_own(d, True)
    said = d.import_pack()
    check(re.search(r"应用自带的文字包（v\d+）不比这个（v\d+）旧，不用导入", said), f"说「{said}」")
    state = d.pack_state()
    check(state.startswith(OWN_PACK), f"首页「{state}」")
    c = harmony_typed(d, "nihao", "你好")
    return f"「{said}」，候选 {c[:3]}"


case("SET-23", needs="manual:鸿蒙真机，有锁屏密码，自带文字包的包，开机第一次解锁前")(lambda d: None)
case("SET-23b", needs="manual:鸿蒙真机，有锁屏密码，自带文字包的包，开机第一次解锁前开着繁体")(lambda d: None)
case("SET-24", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 testNoFullAccess 和 fresh；harness 的 FullAccessHarnessTests")(lambda d: None)
case("SET-25", platforms="ios", needs="ios,iosunit:ios/tools/sim-test.sh 的 test1Import；harness 的 TypingHarnessTests.test2Nihao")(lambda d: None)
case("SET-32", platforms="ios", needs="ios,iosunit:TypingUITests 的 testSetupSteps、testLicenses，fresh；harness 的 FullAccessHarnessTests.testTellsTheAppItCameUp；没开完全访问时打勾、系统设置那一页真机看")(lambda d: None)
case("SET-36", platforms="ios", needs="ios,iosunit:TypingUITests 的 testSetupSteps、testLowFieldStaysInSight；FieldInSightTests")(lambda d: None)


case("SET-29", needs="release:要 GitHub 正式包加旧文字包，再盖上 bundletool 出的 Google Play 版；发 Play 版时手动跑")(lambda d: None)


case("SET-33", needs="release:要 root 模拟器上的 Google Play 版，改它记下的下载状态；发 Play 版时手动跑")(lambda d: None)
case("SET-34", needs="release:要装着旧文字包、还没打开过的 Google Play 版；发 Play 版时手动跑")(lambda d: None)
case("SET-35", needs="release:要 Play 封闭测试装的版本，真机、只用移动网络；发 Play 版时手动跑")(lambda d: None)
case("SET-30", needs="release:要装着旧文字包的 Google Play 版，占满空间、导入中强行停止；发 Play 版时手动跑")(lambda d: None)
case("SET-40", platforms="ios", needs="release:iOS 发版前手动跑一次：App Store 的包装到 iPad 上（兼容模式）")(lambda d: None)

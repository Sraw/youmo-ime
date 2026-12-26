"""uat/21-guide.md. The .md is the source of truth; each function follows its case's 前提/操作/预期."""
import os
import re
import time

import uat
from uat import HARMONY_BUNDLE, IME, MAIN, PKG, REPO, Blocked, app_prefs, case, check, gear, import_packs, in_picker, pack_files, to_downloads


def newest():
    """the newest version intro, as IntroPages lists them (old to new)"""
    src = open(os.path.join(REPO, "app/src/main/java/org/fcitx/fcitx5/android/ui/guide/IntroPages.kt"), encoding="utf-8").read()
    found = re.findall(r'"(\d+\.\d+\.\d+)" to listOf', src)
    if not found:
        raise Blocked("IntroPages.kt 里读不到版本介绍")
    return found[-1]


def as_new(d, **more):
    """the state a new install's first start writes (the packs kept)"""
    app_prefs(d, {"guide_pending": True, "intro_seen": newest(), "intro_never": False, "guide_step": "", **more})
    # app_prefs force-stops the app, and the system then makes another keyboard the default
    d.sh(f"ime enable {IME}; ime set {IME}")


def as_upgrade(d):
    """an app upgraded from 0.6: nothing seen, no guide"""
    app_prefs(d, {"guide_pending": False, "intro_seen": "", "intro_never": False, "guide_step": ""})
    d.sh(f"ime enable {IME}; ime set {IME}")


def open_app(d, after=1.5):
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(0.5)
    d.sh(f"am start -W -n {MAIN}")
    time.sleep(after)


# a debug build's app name, so its titles and buttons that name the app
DEBUG = " (调试)"


def reads(s, t):
    """a node of the app reads [t]: whole, as its first line (an input method's row) or but the debug build's suffix"""
    return any(n.text and t in (n.text, n.text.split("\n")[0], n.text.replace(DEBUG, "")) for n in s.app())


def on(d, *texts, contains=False, timeout=10):
    """the screen once each of [texts] shows (contained in a node's text where [contains])"""
    def has(s):
        found = all((s.find(contains=t) if contains else reads(s, t)) for t in texts)
        return s if found else None
    return d.wait(has, timeout=timeout, what="、".join(texts))


def from_recents(d, after=2.0):
    """back to the app as the recents' card brings it: its task as left, not the launcher's new start"""
    d.sh("input keyevent KEYCODE_APP_SWITCH")
    time.sleep(1.5)
    w, h = (int(x) for x in d.sh("wm size").strip().splitlines()[-1].split()[-1].split("x"))
    # a loaded machine is slow to bring the cards up, and a tap before them is lost
    for _ in range(4):
        d.tap((w // 2, h // 2), after)
        if f" {PKG}/" in d.sh("dumpsys activity activities | grep -m1 topResumedActivity"):
            return
    raise Blocked("最近任务里点中间那张卡，没有回到应用")


def radio(s, text):
    return next((n for n in s.app() if n.text == text and n.cls == "RadioButton"), None)


def button(d, text, after=0.8):
    s = d.screen()
    b = next((n for n in s.app() if n.text == text and n.cls == "Button" and n.enabled), None)
    if not b:
        raise Blocked(f"没有可点的「{text}」：{s.texts()[:10]}")
    d.tap(b.c, after)


def ims_page(d):
    """from the guide's start to 选中文输入法, its rows read"""
    on(d, "开始")
    button(d, "开始")
    for _ in range(3):
        button(d, "下一步")
    return on(d, "选中文输入法", "拼音", timeout=15)


def row(s, name):
    """the check box whose first line is [name]"""
    return next((n for n in s.app() if n.cls.endswith("CheckBox") and n.text.split("\n")[0] == name), None)


def tick(d, name):
    s = d.screen()
    n = row(s, name)
    # the page scrolled down by a tick before, or the row below
    for up in (True, False, False):
        if n:
            break
        d.scroll(s, up=up)
        s = d.screen()
        n = row(s, name)
    if not n:
        raise Blocked(f"输入法页没有「{name}」：{s.texts()[:12]}")
    d.tap(n.c, 0.5)


def number(s, name):
    """the ①②③ beside a row, "" for none"""
    n = row(s, name)
    if not n or not n.parent:
        return ""
    return next((k.text for k in n.parent.kids if k.text and k.text in "①②③④⑤⑥⑦⑧"), "")


def enabled(d):
    return [x for x in d.sh("ime list -s").split() if x.startswith(PKG)]


@case("GD-01", base="B0-设置", mutates=True)
def gd01(d):
    as_new(d)
    open_app(d)
    s = on(d, "欢迎使用幽默输入法", "跳过引导", "开始")
    check(not s.find(text="上一步"), "欢迎页有「上一步」")
    d.step("系统两步和文字包")
    button(d, "开始")
    s = on(d, "启用输入法", "已启用", "以前用过？从备份恢复")
    check(not s.find(text="去启用"), "已启用还显示「去启用」")
    button(d, "下一步")
    on(d, "选为默认输入法", "已选好", "打开系统的输入法设置")
    button(d, "下一步")
    s = on(d, "已导入文字包 v", contains=True)
    said = [t for t in s.texts() if "已导入" in t]
    check(len(said) == 1, f"文字包页说了不止一次：{said}")
    check(not s.find(contains="不导入的话"), "已导入还显示「不导入的话键盘不能打字」")
    button(d, "下一步")
    d.step("输入法页、返回键、上一步")
    on(d, "选中文输入法", "拼音")
    d.back(0.8)
    on(d, "导入文字包")
    button(d, "下一步")
    on(d, "选中文输入法")
    button(d, "上一步")
    on(d, "导入文字包")
    button(d, "下一步")
    on(d, "选中文输入法")
    d.step("功能介绍")
    button(d, "下一步", after=1.2)
    for title in ("笔画/声调筛选", "拆字", "上滑和下滑"):
        s = on(d, title, "跳过介绍")
        if title != "上滑和下滑":
            button(d, "下一步")
    check(s.find(text="完成"), f"最后一页没有「完成」：{s.texts()[:8]}")
    button(d, "完成", after=1.5)
    s = d.screen()
    check(d.at_home(s), f"完成后是 {s.texts()[:8]}")
    d.step("再打开")
    open_app(d)
    s = d.screen()
    check(d.at_home(s), f"再打开是 {s.texts()[:8]}")


@case("GD-20", base="B0-设置", mutates=True)
def gd20(d):
    as_new(d)
    open_app(d)
    on(d, "开始")
    button(d, "开始")
    s = on(d, "启用输入法", "已启用")
    check(not s.find(text="打开系统的输入法设置"), "启用页也有「打开系统的输入法设置」")
    button(d, "下一步")
    on(d, "选为默认输入法", "打开系统的输入法设置")
    d.tap_text("打开系统的输入法设置", after=1.5)
    s = d.screen()
    pkgs = {n.pkg for n in s.app()}
    check(PKG not in pkgs and any("settings" in p for p in pkgs), f"点了以后是 {sorted(pkgs)}：{s.texts()[:8]}")
    d.back(1.0)
    on(d, "选为默认输入法", "已选好")
    return f"系统设置页：{s.texts()[:4]}"


@case("GD-02", base="B0-设置", mutates=True)
def gd02(d):
    as_new(d)
    open_app(d)
    s = ims_page(d)
    check(number(s, "拼音") == "①", f"拼音旁是「{number(s, '拼音')}」")
    tick(d, "双拼")
    d.tap_text("首道", after=0.5)
    s = d.screen()
    check(radio(s, "首道") and radio(s, "首道").checked, f"点了首道后亮着的是 {[n.text for n in s.app() if n.cls == 'RadioButton' and n.checked]}")
    d.tap_text("九键", after=0.5)
    s = d.screen()
    check(radio(s, "九键") and radio(s, "九键").checked, f"点了九键后亮着的是 {[n.text for n in s.app() if n.cls == 'RadioButton' and n.checked]}")
    d.step("勾选和取消")
    tick(d, "拼音")
    tick(d, "五笔")
    s = d.screen()
    check(number(s, "双拼") == "①" and number(s, "五笔") == "②", f"双拼「{number(s, '双拼')}」、五笔「{number(s, '五笔')}」")
    button(d, "下一步", after=1.5)
    on(d, "跳过介绍")
    button(d, "跳过介绍", after=1.5)
    d.step("输入法页")
    d.goto("输入法")
    s = d.screen()
    names = [n.text for n in s.app() if n.text in ("拼音", "双拼", "五笔", "英文")]
    check(names == ["双拼", "五笔", "英文"], f"输入法列表是 {names}")
    gear(d, "双拼")
    s = d.screen()
    check(s.find(text="首道") or s.find(contains="首道"), f"双拼的方案不是首道：{s.texts()[:12]}")


@case("GD-05", base="B0", mutates=True)
def gd05(d):
    # the keyboard used before the app was opened: its first start judged it new, nine keys chosen since
    as_new(d, pinyin_keyboard="NineKeys")
    open_app(d)
    on(d, "欢迎使用幽默输入法")
    s = ims_page(d)
    check(row(s, "拼音") and row(s, "拼音").checked and number(s, "拼音") == "①", f"拼音没勾上：{s.texts()[:10]}")
    nine = next((n for n in s.app() if n.text == "九键" and n.cls == "RadioButton"), None)
    check(nine and nine.checked, f"拼音的键盘不是九键：{[(n.text, n.checked) for n in s.app() if n.cls == 'RadioButton']}")


@case("GD-06", base="B0-设置", mutates=True)
def gd06(d):
    as_new(d)
    open_app(d)
    on(d, "开始")
    button(d, "开始")
    button(d, "下一步")
    button(d, "下一步")
    on(d, "导入文字包")
    d.step("Home 键后再打开")
    open_app(d)
    on(d, "导入文字包")
    button(d, "下一步")
    on(d, "选中文输入法", "拼音", timeout=15)
    tick(d, "双拼")
    d.step("杀进程，从最近任务回来")
    d.sh("input keyevent KEYCODE_HOME")
    # its state is saved as it stops: the system drops a page whose process died before, as it kills none itself
    d.wait(lambda _: "state=STOPPED" in d.sh("dumpsys activity activities | grep -A40 'Hist .*SetupActivity' | grep -m1 -o ' state=[A-Z]*'"),
           timeout=15, step=0.5, what="引导页停下")
    # am kill leaves it: the current keyboard's service holds the process
    pid = d.sh(f"pidof {PKG}").strip()
    check(pid, "应用没在跑")
    d.sh(f"kill -9 {pid}")
    time.sleep(1.0)
    check(d.sh(f"pidof {PKG}").strip() != pid, f"进程 {pid} 没杀掉")
    from_recents(d)
    # the rows come once the engine answers the restarted process
    s = d.wait(lambda x: x if number(x, "双拼") else None, timeout=15, what="双拼的序号")
    check(row(s, "双拼") and row(s, "双拼").checked and number(s, "双拼") == "②", f"双拼「{number(s, '双拼')}」")
    check(number(s, "拼音") == "①", f"拼音「{number(s, '拼音')}」")


@case("GD-07", base="B0-设置", mutates=True)
def gd07(d):
    as_new(d)
    open_app(d)
    ims_page(d)
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(0.5)
    d.sh(f"ime disable {IME}")
    try:
        d.sh(f"am start -W -n {MAIN}")
        s = on(d, "启用输入法", "去启用")
        check(not s.find(text="已启用"), "停用后启用页还是 ✓")
        d.step("重新启用")
        d.sh(f"ime enable {IME}; ime set {IME}")
        # the page reads the system's state when it is back in front
        d.sh("input keyevent KEYCODE_HOME")
        time.sleep(0.5)
        from_recents(d)
        on(d, "已启用")
        button(d, "下一步")
        on(d, "已选好")
        button(d, "下一步")
        on(d, "导入文字包")
        button(d, "下一步")
        on(d, "选中文输入法", "拼音", timeout=15)
        button(d, "下一步", after=1.5)
        on(d, "跳过介绍")
    finally:
        d.sh(f"ime enable {IME}; ime set {IME}")
    button(d, "跳过介绍", after=1.5)
    d.goto("输入法")
    s = d.screen()
    names = [n.text for n in s.app() if n.text in ("拼音", "双拼", "五笔", "英文")]
    check(names == ["拼音", "英文"], f"输入法列表是 {names}")


@case("GD-09", base="B0-设置", mutates=True)
def gd09(d):
    path, _ = pack_files(voice=False)["text"]
    name = os.path.basename(path)
    if not d.sh(f"ls /sdcard/Download/{name} 2>/dev/null").strip():
        d.adb("push", path, f"/sdcard/Download/{name}", check=True, timeout=600)
    d.sh(f"touch /sdcard/Download/{name}; "
         f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{name}")
    for p in re.findall(r"package:(\S*documentsui\S*)", d.sh("pm list packages documentsui")):
        d.sh(f"am force-stop {p}")
    as_new(d, guide_step="pack")
    open_app(d)
    s = on(d, "导入文字包")
    check(s.find(contains="已导入文字包 v"), f"文字包页没有 ✓：{s.texts()[:10]}")
    d.step("选文件导入")
    button(d, "选择文件", after=1.0)
    in_picker(d)
    s = d.screen()
    if s.find(text="近期的文件") or not s.find(text=name):
        to_downloads(d, s)
    d.tap_text(name, after=0.5)
    on(d, "导入文字包", timeout=15)
    d.step("翻走再翻回来")
    button(d, "下一步")
    on(d, "选中文输入法", timeout=15)
    button(d, "上一步")
    s = d.wait(lambda x: x if x.find(contains="没有变化") or x.find(contains="导入完成") else None,
               timeout=180, step=1.0, what="导入结果")
    check(s.find(contains="导入文字包"), f"导入结果不在文字包页：{s.texts()[:10]}")


@case("GD-13", base="B0-设置", mutates=True)
def gd13(d):
    as_upgrade(d)
    open_app(d)
    # after the engine read for the input methods in use, waited for on the home page (a cold engine: tens of seconds)
    s = on(d, "跳过介绍", "以后不再显示", timeout=90)
    check(not reads(s, "欢迎使用幽默输入法"), "升级后出的是完整引导")
    d.step("以后不再显示")
    d.tap_text("以后不再显示", after=0.5)
    open_app(d)
    s = d.screen()
    check(d.at_home(s), f"勾了不再显示后再打开是 {s.texts()[:8]}")
    d.step("⋮ → 关于 → 版本介绍")
    more = next((n for n in d.screen().app() if n.desc in ("更多选项", "More options")), None)
    if not more:
        raise Blocked("首页右上角没有 ⋮")
    d.tap(more.c, 1.0)
    d.tap_text("关于", where="all", scroll=False, after=1.5)
    d.goto("版本介绍")
    # the 0.7.0 pages a user of any keyboard can see, the two 拆字 stand-ins included
    want = ["长句联想", "增强语音包和语音写法", "双拼也能拆字", "九键、14 键、18 键也能拆字"]
    s = on(d, "0.7.0")
    check(s.find(text="、".join(want)), f"版本介绍里 0.7.0 一行没写这四页：{s.texts()[:10]}")
    d.tap_text("0.7.0", after=1.5)
    s = on(d, "长句联想")
    check(not s.find(text="以后不再显示"), "关于里打开的介绍有「以后不再显示」")
    d.step("一页页翻完")
    titles = []
    for _ in range(8):
        titles.append(next((n.text for n in s.app() if n.rid == "title_text"), ""))
        if s.find(text="完成"):
            break
        button(d, "下一步")
        s = d.screen()
    check(titles == want, f"关于里 0.7.0 的页是 {titles}")
    button(d, "完成", after=1.5)
    s = d.screen()
    check(s.find(text="0.7.0"), f"点完成后不是版本介绍：{s.texts()[:8]}")
    return f"关于里的页 {titles}"


@case("GD-12", base="B0-设置", mutates=True)
def gd12(d):
    # 前提 as an upgrade from 0.6.3 leaves it: 五笔 and 英文 (set through the guide's page), then nothing seen
    as_new(d)
    open_app(d)
    ims_page(d)
    tick(d, "五笔")
    tick(d, "拼音")
    s = d.screen()
    check(number(s, "五笔") == "①" and not number(s, "拼音"), f"五笔「{number(s, '五笔')}」、拼音「{number(s, '拼音')}」")
    button(d, "下一步", after=1.5)
    on(d, "跳过介绍")
    button(d, "跳过介绍", after=1.5)
    as_upgrade(d)
    d.step("升级后打开")
    open_app(d)
    s = on(d, "长句联想", "跳过介绍", timeout=15)
    check(not reads(s, "欢迎使用幽默输入法"), "升级后出的是完整引导")
    check(not any(n.rid == "version_label" for n in s.app()), "只有一版却写了版本号")
    titles = ["长句联想"]
    button(d, "下一步")
    s = on(d, "跳过介绍")
    titles.append(next((n.text for n in s.app() if n.rid == "title_text"), ""))
    check(not reads(s, "双拼也能拆字") and s.find(text="完成"), f"第二页是 {s.texts()[:8]}")
    button(d, "完成", after=1.5)
    s = d.screen()
    check(d.at_home(s), f"看完是 {s.texts()[:8]}")
    d.step("输入法页")
    d.goto("输入法")
    s = d.screen()
    names = [n.text for n in s.app() if n.text in ("拼音", "双拼", "五笔", "英文")]
    check(names == ["五笔", "英文"], f"输入法列表是 {names}")
    return f"介绍页 {titles}，列表 {names}"


@case("GD-15", base="B0-设置", mutates=True)
def gd15(d):
    try:
        d.sh(f"pm clear {PKG}")
        d.sh(f"ime enable {IME}; ime set {IME}")
        open_app(d)
        on(d, "欢迎使用幽默输入法", "跳过引导", timeout=15)
    finally:
        # the packs went with the data: the rest of the run needs them
        import_packs(d, d.voice, voice_fun=d.voice_fun)


@case("GD-17", base="B0-设置", mutates=True, visual=True)
def gd17(d):
    as_new(d, guide_step="f:stroke_filter")
    open_app(d)
    on(d, "笔画/声调筛选")
    d.shot("full", "竖屏：图在上、字在下")
    try:
        d.rotate(1)
        s = on(d, "笔画/声调筛选")
        title = s.find(text="笔画/声调筛选")
        image = next((n for n in s.app() if n.rid == "page_image"), None)
        check(image and title and image.b[2] <= title.b[0], f"横屏图不在字的左边：图 {image and image.b}、字 {title and title.b}")
        check(image.b[2] - image.b[0] <= 0.45 * 2340 + 2, f"横屏图宽 {image.b[2] - image.b[0]}")
        d.shot("full", "横屏：图在左、字在右")
        d.sh("cmd uimode night yes")
        time.sleep(2.0)
        on(d, "笔画/声调筛选")
        d.shot("full", "横屏深色：深色的图")
    finally:
        d.sh("cmd uimode night no")
        d.rotate(0)


for gid, why in (
        ("GD-08", "manual:要一份真的学习备份文件（导出前加了五笔），在引导的启用页恢复"),
        ("GD-14", "release:要 0.6.x 和 0.7.0 导出的两份整份备份"),
        ("GD-16", "manual:重启后在锁屏下用键盘，要设锁屏密码的真机"),
        ("GD-18", "manual:TalkBack 读出的话手工听（探索触摸在模拟器上自动摸不了，见 20-accessibility.md）"),
        ("GD-19", "manual:youmo29 上测试页打不开，运行器做不了基线，照 GD-01、GD-02 手工走"),
):
    case(gid, needs=why)(lambda d: None)


@case("GD-24", base="B0", mutates=True, visual=True, platforms="harmony", covers="GD-01 GD-13 GD-17 GD-20")
def gd24(d):
    def go(want):
        d._tap_node("guide-next")
        time.sleep(1)
        said = d._text("guide-title", "引导页")
        check(said == want, f"这一页是「{said}」，不是「{want}」")

    # not d.settings, which waits for the field the guide covers
    d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa start -a EntryAbility -b {HARMONY_BUNDLE} "
             "--ps uat set --ps key guide_pending --ps value true --ps type bool")
    time.sleep(2)
    d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa start -a EntryAbility -b {HARMONY_BUNDLE}")
    time.sleep(3)
    said = d._text("guide-title", "引导页")
    check(said == "欢迎使用幽默输入法", f"第一页是「{said}」")
    go("启用输入法")
    check(d._node("guide-done") and d._node("guide-restore"), "启用页没有 ✓ 或从备份恢复那一行")
    go("选为默认输入法")
    d._tap_node("guide-system")
    time.sleep(2)
    check(not d._node("guide-title"), "没打开系统的输入法设置")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(1.5)
    check(d._text("guide-title", "引导页") == "选为默认输入法", "返回后不在选为默认那一页")
    go("选中文输入法")
    d.shot("full", "选中文输入法")
    go("笔画/声调筛选")
    d.shot("full", "竖屏")
    d.look(dark="on")
    d.shot("full", "深色")
    d.turn(True)
    d.shot("full", "横屏")
    check(d._text("guide-title", "引导页") == "笔画/声调筛选", "转屏后换了页")
    d.turn(False)
    d.look(dark="system")
    d.hdc.sh("uitest uiInput keyEvent Back")
    time.sleep(1)
    check(d._text("guide-title", "引导页") == "选中文输入法", "返回键没有回到上一页")
    go("笔画/声调筛选")
    go("拆字")
    check("部分" in d._text("guide-body", "引导页"), "拆字那页的正文还是上一页的")
    check(d._node("guide-skip"), "没有跳过介绍")
    d._tap_node("guide-skip")
    time.sleep(1.5)
    check(not d._node("guide-title"), "跳过介绍后没回首页")
    d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa start -a EntryAbility -b {HARMONY_BUNDLE}")
    time.sleep(3)
    check(not d._node("guide-title"), "走完以后又出了引导")
    return "引导走完，横屏、深色、系统设置都对"


@case("GD-25", base="B0", mutates=True, platforms="harmony")
def gd25(d):
    def opened():
        d.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        time.sleep(3)

    def back():
        d.hdc.sh("uitest uiInput keyEvent Back")
        time.sleep(1.5)

    def there(id, what):
        end = time.time() + 10
        while not d._node(id):
            if time.time() > end:
                d.shot("full", what)
                check(False, what)
            time.sleep(0.5)

    for _ in range(3):
        # the app just installed now and then does not take it
        d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa start -a EntryAbility -b {HARMONY_BUNDLE} "
                 "--ps uat set --ps key guide_pending --ps value true --ps type bool")
        time.sleep(4)
        d.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
        opened()
        if d._node("guide-title"):
            break
    check(d._text("guide-title", "引导页") == "欢迎使用幽默输入法", "没出引导")
    for want in ("启用输入法", "选为默认输入法", "选中文输入法"):
        d._tap_node("guide-next")
        time.sleep(1)
        check(d._text("guide-title", "引导页") == want, f"没到「{want}」")
    said = want
    # in another app the keyboard's microphone, whose notice opens the home page
    d.testbed("behavior", "address")
    if not d._node("bar-voice"):
        # the first tap now and then comes before the page takes it
        d._tap_node("address")
    there("bar-voice", "测试台的框里没弹出键盘")
    # the notice is gone in 3 s, a look at the page takes most of that: looked at once, tapped at its next showing
    mic, act = uat._middle(d._node("bar-voice")["bounds"]), None
    for _ in range(4):
        d._click(*mic)
        act = d._node("undo-act")
        if act:
            break
    check(act, "点麦克风没有提示")
    # cut by the screen's edge
    if int(re.findall(r"-?\d+", act["bounds"])[2]) >= 1320:
        raise Blocked("系统字号调大了，提示的按钮出了屏，点不到")
    time.sleep(4)
    if not d._node("open-settings"):
        d._click(*mic)
        time.sleep(0.8)
        d._click(*uat._middle(act["bounds"]))
        time.sleep(2)
    there("open-settings", "没到首页")
    check(not d._node("guide-title"), "首页还在引导下面")
    d.hdc.sh("uitest uiInput keyEvent Home")
    time.sleep(1.5)
    opened()
    check(not d._node("guide-title"), "引导上面又出了一个引导")
    back()
    check(d._text("guide-title", "引导页") == said, f"返回后不是原来那一页「{said}」")
    d._tap_node("guide-next")
    time.sleep(1)
    d._tap_node("guide-skip")
    time.sleep(2)
    check(d._node("open-settings"), "跳过介绍后没到首页")
    d.hdc.sh("uitest uiInput keyEvent Home")
    time.sleep(1.5)
    opened()
    check(d._node("open-settings"), "走完以后又出了引导")
    return "首页提到引导上面以后，引导只有一个，关得掉"

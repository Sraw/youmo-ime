"""uat/21-guide.md. The .md is the source of truth; each function follows its case's 前提/操作/预期."""
import os
import re
import time

from uat import IME, MAIN, PKG, REPO, Blocked, app_prefs, case, check, import_packs, in_picker, pack_files, to_downloads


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


def as_upgrade(d):
    """an app upgraded from 0.6: nothing seen, no guide"""
    app_prefs(d, {"guide_pending": False, "intro_seen": "", "intro_never": False, "guide_step": ""})


def open_app(d, after=1.5):
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(0.5)
    d.sh(f"am start -W -n {MAIN}")
    time.sleep(after)


def on(d, *texts, contains=False, timeout=10):
    """the screen once each of [texts] shows (contained in a node's text where [contains])"""
    def has(s):
        found = all((s.find(contains=t) if contains else s.find(text=t)) for t in texts)
        return s if found else None
    return d.wait(has, timeout=timeout, what="、".join(texts))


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
    if not n:
        d.scroll(s)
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
    on(d, "已启用")
    on(d, "中启用", contains=True)
    button(d, "下一步")
    on(d, "已选好")
    button(d, "下一步")
    on(d, "导入文字包")
    on(d, "已导入文字包 v", contains=True)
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
    for title in ("笔画筛选", "拆字", "上滑和下滑"):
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


@case("GD-02", base="B0-设置", mutates=True)
def gd02(d):
    as_new(d)
    open_app(d)
    s = ims_page(d)
    check(number(s, "拼音") == "①", f"拼音旁是「{number(s, '拼音')}」")
    tick(d, "双拼")
    d.tap_text("首道", after=0.5)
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
    d.tap_text("双拼", after=1.0)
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
    d.step("杀进程")
    d.sh("input keyevent KEYCODE_HOME")
    time.sleep(1.0)
    d.sh(f"am kill {PKG}")
    time.sleep(1.0)
    d.sh(f"am start -W -n {MAIN}")
    s = on(d, "选中文输入法", "双拼", timeout=15)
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
        s = on(d, "启用输入法")
        check(not s.find(text="已启用"), "停用后启用页还是 ✓")
        d.step("重新启用")
        d.sh(f"ime enable {IME}; ime set {IME}")
        # the page reads the system's state when its window has the focus again
        d.sh("input keyevent KEYCODE_HOME")
        time.sleep(0.5)
        d.sh(f"am start -W -n {MAIN}")
        on(d, "已启用")
        button(d, "下一步")
        button(d, "下一步")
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
    s = on(d, "跳过介绍", "以后不再显示", timeout=15)
    check(not s.find(text="欢迎使用幽默输入法"), "升级后出的是完整引导")
    d.step("以后不再显示")
    d.tap_text("以后不再显示", after=0.5)
    open_app(d)
    s = d.screen()
    check(d.at_home(s), f"勾了不再显示后再打开是 {s.texts()[:8]}")
    d.step("关于 → 版本介绍")
    d.goto("关于", "版本介绍")
    d.tap_text(newest(), after=1.5)
    s = on(d, "长句联想")
    check(not s.find(text="以后不再显示"), "关于里打开的介绍有「以后不再显示」")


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
    on(d, "笔画筛选")
    d.shot("full", "竖屏：图在上、字在下")
    try:
        d.rotate(1)
        s = on(d, "笔画筛选")
        title = s.find(text="笔画筛选")
        image = next((n for n in s.app() if n.rid == "page_image"), None)
        check(image and title and image.b[2] <= title.b[0], f"横屏图不在字的左边：图 {image and image.b}、字 {title and title.b}")
        check(image.b[2] - image.b[0] <= 0.45 * 2340 + 2, f"横屏图宽 {image.b[2] - image.b[0]}")
        d.shot("full", "横屏：图在左、字在右")
        d.sh("cmd uimode night yes")
        time.sleep(2.0)
        on(d, "笔画筛选")
        d.shot("full", "横屏深色：深色的图")
    finally:
        d.sh("cmd uimode night no")
        d.rotate(0)


for gid, why in (
        ("GD-08", "manual:要一份真的学习备份文件（导出前加了五笔），在引导的启用页恢复"),
        ("GD-12", "release:要 0.6.3 正式包覆盖装成 0.7.0"),
        ("GD-14", "release:要 0.6.x 和 0.7.0 导出的两份整份备份"),
        ("GD-16", "manual:重启后在锁屏下用键盘，要设锁屏密码的真机"),
        ("GD-18", "manual:TalkBack 读出的话手工听（探索触摸在模拟器上自动摸不了，见 20-accessibility.md）"),
        ("GD-19", "manual:youmo29 上测试页打不开，运行器做不了基线，照 GD-01、GD-02 手工走"),
):
    case(gid, needs=why)(lambda d: None)

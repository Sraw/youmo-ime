"""uat/16-landscape-split.md (B0-横屏). The .md is the source of truth; each function follows its
case's 前提/操作/预期. Landscape is the display resized to (as on redroid, whose display did not turn)
2340x1080 (851 dp wide, Device.rotate), which the app sees as a landscape screen."""
import re

from uat import Blocked, case, check


def kb_keys(d, s=None):
    """the keyboard's keys: (label, bounds) in reading order"""
    s = s or d.screen()
    kb = s.find(rid="keyboard_view", where="ime")
    if not kb:
        raise Blocked("没有键盘")
    out = []
    for n in kb.walk():
        if n.clickable:
            # a canvas key's node has its label as text and "w，2" as words: the label, as a view's text was
            out.append((n.text or n.desc or ([m.text for m in n.walk() if m.text] or [""])[0], n.b))
    return out


def tap_side(d, label, side):
    ks = [b for lab, b in kb_keys(d) if lab == label]
    mid = screen_w(d) / 2
    ks = [b for b in ks if (b[0] < mid) == (side == "L")]
    if not ks:
        raise Blocked(f"{'左' if side == 'L' else '右'}半边没有 {label}")
    b = ks[0]
    d.tap(((b[0] + b[2]) // 2, (b[1] + b[3]) // 2), 0.25)


def screen_w(d):
    return int(d.sh("wm size").strip().splitlines()[-1].split()[-1].split("x")[0])




@case("LS-03", base="B0-横屏", mutates="learn")
def ls03(d):
    for k, side in (("w", "L"), ("o", "R"), ("m", "R"), ("e", "L"), ("n", "R")):
        tap_side(d, k, side)
    c = d.cands()
    d.space()
    t = d.field_text()
    check(t == "我们" or t == (c[0].split(" ")[0] if c else None), f"框里「{t}」（候选 {c[:2]}）")
    return f"「{t}」"




def size(box):
    """(width, height) of 14-settings' keys_box / preview_box"""
    return box[2] - box[0], box[3] - box[1]



case("LS-33", needs="jvm:WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned、WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh、"
     "WideScreenUatTest.theExpandedCandidatesTakeTheTurnedColumnsUpright")(lambda d: None)
case("LS-35", needs="manual:wm size 在外屏和内屏尺寸之间换（无窗口模拟器上 adb emu fold 不换尺寸）时键盘马上重排、编码还在；没写成脚本")(lambda d: None)
case("LS-60", needs="jvm:FoldableUatTest.aPadBesideTheNineKeysTypesAsTheNumberPad、FoldableUatTest.panelsStayDockedWithoutAPad、FoldableUatTest.theSideAreaStartsAfterTheSideMargin")(lambda d: None)
case("LS-61", needs="jvm:FoldableUatTest.halfTypedPinyinStaysThroughAFoldAndAnUnfold、FoldableUatTest.anAppRemadeForTheFoldKeepsTheCodeForItsSameField、FoldableUatTest.aFoldToAScreenOfAnotherDensityKeepsTheCode")(lambda d: None)
case("LS-62", needs="jvm:FoldableUatTest.aKeyHeldThroughAFoldTypesNothing、FoldableUatTest.aLongPressPopupUpThroughAFoldIsCancelled、"
     "FoldableUatTest.anEmojiTonePickerUpThroughAFoldIsCancelled、FoldableUatTest.theCandidateMenuUpThroughAFoldCloses、"
     "FoldableUatTest.expandedCandidatesThroughAFoldClose")(lambda d: None)
case("LS-63", needs="jvm:FoldableUatTest.theSwapButtonMovesTheKeysAndThePadTogether")(lambda d: None)
case("LS-64", needs="jvm:FoldableUatTest.columnsCentreTheNineKeys、FoldableUatTest.theSideAreaStartsAfterTheSideMargin")(lambda d: None)
case("LS-65", needs="jvm:FoldableUatTest.noneAndFullLeaveNoSideArea")(lambda d: None)
case("LS-66", needs="jvm:FoldableUatTest.noneAndFullLeaveNoSideArea")(lambda d: None)
case("LS-67", needs="jvm:FoldableUatTest.oneHandedOrFloatingHasNoSideArea")(lambda d: None)
case("LS-68", platforms="harmony", needs="harmonyunit:KeyboardActs 的 splitLettersInHalvesOthersDock")(lambda d: None)
case("LS-69", needs="manual:自定义九键布局展开后的侧区和数字键盘页改的长按")(lambda d: None)
case("LS-70", needs="manual:带 layouts/wide-pad.xml 的主题包")(lambda d: None)
case("LS-71", needs="manual:备份往返")(lambda d: None)
case("LS-72", needs="jvm:FoldableUatTest.aTabletTurnedIsLarge、FoldableUatTest.theOuterScreenHasNoSideArea")(lambda d: None)
case("LS-83", needs="jvm:FoldableUatTest.aPhoneOnItsSideHasThePadToo、FoldableUatTest.aPhoneOnItsSideHasTheColumnsToo")(lambda d: None)
case("LS-84", needs="jvm:BoardStylesUatTest.theNineKeysSplitAloneAndEnglishFillsTheWidthInTheSameView、BoardStylesUatTest.aBoardOfItsOwnNormalFillsTheWidthWhileTheRestSplit、"
     "BoardStylesUatTest.theOtherPanelsAreOfferedForOneBoardsSplit")(lambda d: None)
case("LS-85", needs="jvm:BoardStylesUatTest.thePanelsGoWithTheLetterKeyboard")(lambda d: None)
case("LS-86", needs="jvm:BoardStylesUatTest.oneHandedHoldsForEveryBoardAndGivesEachItsOwnBack")(lambda d: None)
case("LS-87", needs="jvm:BoardStylesUatTest.aUsersNineKeysSplitWhileTheTwentySixStayFull、BoardStylesUatTest.aUsersNeverTakesItsBasesOwn、"
     "BoardStylesUatTest.aLayoutThatDoesNotSplitFillsTheWidth、BoardStylesUatTest.groupedKeysThatSplitAreInHalves、"
     "BoardStylesUatTest.aLayoutNotReadGoesByItsBasesOwn")(lambda d: None)
case("LS-88", needs="jvm:BoardStylesPageTest.theAppsBoardsThenTheUsersAnInputMethodHas、BoardStylesPageTest.aBackupBringsEachBoardsOwnBack、"
     "BoardStylesUatTest.aLayoutDeletedOffersNothingAndItsChoiceIsThereWhenImportedAgain")(lambda d: None)


case("LS-90", platforms="ios", needs="manual:iPhone 真机横过来看、点")(lambda d: None)


@case("LS-89", base="B0-九键", platforms="harmony")
def ls89(d):
    d.settings(keyboard_style_landscape="SPLIT", keyboard_style_landscape_under="SPLIT", split_dock="Left", wide_side="Columns")
    try:
        d.turn(True)
        d.open_field("text")
        d.press("5", after=1)
        code = d.preedit()
        d.shot("kb", "横屏，九键在两列标点中间")
        check(code != "", "九键中间的 5 没打出编码")
        d.clear()
        # the left column's first of five marks, as wide as a fifth of the nine keys
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", d._node("wide-side")["bounds"]))
        d._click(x1 + (x2 - x1) // 14, y1 + (y2 - y1) // 10)
        d.expect_field("，", timeout=3)
    finally:
        d.turn(False)
    return f"5 → {code}；左列第一格 → ，"


case("LS-44", needs="manual:折叠屏模拟器或 wm size 673×841 dp：展开两个方向都用横屏键盘样式，外屏用竖屏的；没写成脚本")(lambda d: None)
case("LS-47", needs="jvm:ImeRoomViewTest.theAppKeeps120dpUnderTheBar、"
     "ImeRoomViewTest.theBarsInsetsComingWorkTheKeysOutAgain")(lambda d: None)
case("LS-49", needs="jvm:WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned、WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh、"
     "WideScreenUatTest.aTabletUprightIsTurnedAndSplits、KeyboardAreaTest.aTabletAShortSideOver600IsLargeWhicheverWayHeld、"
     "KeyboardScreensTest.aLargeScreenIsTheDisplaysShortSideNotTheWindows")(lambda d: None)
case("LS-50", needs="jvm:ImeRoomViewTest.aSmallPhonesZhuyinKeepsItsFiveRows、LowLandscapeScreenshotTest.thePanelsAtTheFloor、LowLandscapeScreenshotTest.zhuyinsFiveRowsOf36")(lambda d: None)
case("LS-51", needs="manual:五档每行的高看截图，转屏 20 次看键盘不先矮后高；2026-11-14 在 API 33/36 模拟器上量过（061-landscape-height-impl-report）")(lambda d: None)
case("LS-55", needs="manual:新进程里第一次弹出键盘时 VideoActivity 的 ime 只报一个值（手势导航、结束进程后看 logcat）；2026-11-30 在 API 36 模拟器上量过")(lambda d: None)


case("LS-53", needs="jvm:SettingsCardsLayoutTest.onItsSide、KeyShortcutsPageScreenshotTest.landscape、KeyShortcutsPageScreenshotTest.theLargestFont、"
               "RareCharsCardsUatTest.theCardsAtNight、RareCharsCardsUatTest.theCardsInTheLargestFont、RareCharsCardsUatTest.theCardsOnTheSide")(lambda d: None)
case("LS-56", platforms="harmony", needs="manual:鸿蒙折叠屏；外屏、展开、折回各看一次九键左边的符号栏")(lambda d: None)
case("LS-57", platforms="harmony", needs="manual:鸿蒙折叠屏；符号面板外屏、展开、折回、再展开各看一次格子底色")(lambda d: None)


def under_cutout(d, on):
    """外观 → 大小与样式 → 横屏时铺到刘海下面 set [on]"""
    from uat import script
    script("14-settings").appearance_tab(d, "大小与样式")
    d.switch("横屏时铺到刘海下面", on)


def turned_with_a_hole(d, note):
    """the emulator's hole cutout, the screen truly turned 90° then 270° with the keyboard up in 普通文本: for each,
    (rotation, the keyboard's bounds, the keys' left and right edge, the screen's width, the screenshot, the keyboard
    window's left, right and top edge)"""
    import time
    hole = "com.android.internal.display.cutout.emulation.hole"
    auto = d.sh("settings get system accelerometer_rotation").strip()
    d.sh(f"cmd overlay enable-exclusive --category {hole}; settings put system accelerometer_rotation 0")
    seen = []
    try:
        for r in (1, 3):
            d.sh(f"settings put system user_rotation {r}")
            time.sleep(2.5)
            d._keys = d._kb_at = None
            d.open_page("text")
            s = d.screen()
            kb = s.find(rid="keyboard_view", where="ime")
            if not kb:
                raise Blocked(f"转 {r * 90}° 后没有键盘")
            keys = [b for _, b in kb_keys(d, s)]
            w = max(n.b[2] for n in s.nodes)
            d.shot("kb", f"挖孔屏转 {r * 90}°：{note}")
            ime = s.ime()
            seen.append((r, kb.b, min(b[0] for b in keys), max(b[2] for b in keys), w, d.png(),
                         (min(n.b[0] for n in ime), max(n.b[2] for n in ime), min(n.b[1] for n in ime))))
    finally:
        d.sh(f"settings put system user_rotation 0; settings put system accelerometer_rotation {auto or 0}; cmd overlay disable {hole}")
        time.sleep(2)
        d._keys = d._kb_at = None
    return seen


@case("LS-58", base="B0", mutates=True, visual=True)
def ls58(d):
    under_cutout(d, True)
    seen = []
    for r, kb, _, _, w, _, _ in turned_with_a_hole(d, "键盘铺到挖孔那一边的屏幕边上，没有露出一条应用"):
        seen.append(f"{r * 90}° {kb[0]}–{kb[2]}/{w}")
        # the hole is on the left turned 90°, on the right turned 270°
        check(kb[0] <= 0 if r == 1 else kb[2] >= w, f"转 {r * 90}° 键盘在 {kb[0]}–{kb[2]}，屏宽 {w}：挖孔那一边让出了一条")
    under_cutout(d, False)
    return "，".join(seen)


@case("LS-59", base="B0", mutates=True, visual=True)
def ls59(d):
    off = turned_with_a_hole(d, "开关关着：按键让开挖孔，那一条是键盘背景")
    under_cutout(d, True)
    on = turned_with_a_hole(d, "开关打开：按键铺到挖孔下面")
    under_cutout(d, False)
    seen = []
    for (r, kb, left, right, w, im, win), (_, _, left_on, right_on, _, _, _) in zip(off, on):
        # the strip on the hole's side: off, the keys start that much further in
        gap = left - left_on if r == 1 else right_on - right
        x = 20 if r == 1 else w - 20
        y = (kb[1] + kb[3]) // 2
        strip, app = im.getpixel((x, y)), im.getpixel((x, max(win[2] - 60, 0)))
        seen.append(f"{r * 90}° 按键 {left}–{right}（打开时 {left_on}–{right_on}），那一条 {strip}，上面的应用 {app}")
        check(gap >= 60, f"转 {r * 90}° 关着时按键只让开 {gap} px")
        # the window, not keyboard_view: off, the view itself starts past the strip
        check(win[0] <= 0 if r == 1 else win[1] >= w, f"转 {r * 90}° 键盘窗口在 {win[0]}–{win[1]}：挖孔那一边露出了应用")
        check(sum(abs(a - b) for a, b in zip(strip, app)) > 8, f"转 {r * 90}° 挖孔那一条 {strip} 和上面的应用 {app} 一个颜色")
    return "；".join(seen)


def top_over(d, page):
    """the testbed's full-screen page held upright, [page] 深色 or 浅色, its field tapped under a tall cutout: the colours
    along the screen's top as high as the cutout, with the keyboard up, then with it hidden"""
    import time
    from uat import TESTBED
    d.sh(f"am force-stop {TESTBED}")
    d.testbed()
    d.sh(f"am start -W -n {TESTBED}/.VideoActivity --ez upright true --ez light {str(page == '浅色').lower()}")
    field = lambda s: next((x for x in s.app() if x.cls == "EditText" and x.pkg == TESTBED), None)
    d.wait(field, 15, what="全屏页的弹幕框")
    time.sleep(1.5)   # the bars hide after the page is up, and the field goes down with them
    d._keys = d._kb_at = None
    d.tap(d.wait(field, 5, what="全屏页的弹幕框").c, 0.5)
    d.wait(lambda s: s.find(rid="keyboard_view", where="ime"), 10, what=f"{page}的全屏页上的键盘")
    d.shot("full", f"竖着的全屏{page}页：屏幕最上面没有一条浅色")
    tops = []
    for shown in (True, False):
        im = d.png()
        tops.append([im.getpixel((x, y)) for x in (20, im.width // 4, im.width - 20) for y in (4, 40, 80)])
        if shown:
            d.sh("input keyevent 4")
            time.sleep(1.5)
    d.page = d.host = d._keys = d._kb_at = None
    return tops


@case("LS-80", base="B0", visual=True)
def ls80(d):
    tall = "com.android.internal.display.cutout.emulation.tall"
    # the system's own "full screen" notice covers the top the first time an app hides the status bar
    d.sh(f"settings put secure immersive_mode_confirmations confirmed; cmd overlay enable-exclusive --category {tall}")
    seen = []
    try:
        for page in ("深色", "浅色"):
            up, hidden = top_over(d, page)
            seen.append(f"{page} {up[0]}")
            check(up == hidden, f"{page}页上键盘弹出时屏幕最上面是 {sorted(set(up))}，收起时是 {sorted(set(hidden))}")
    finally:
        d.sh(f"cmd overlay disable {tall}")
    return "；".join(seen)


case("LS-73", platforms="harmony",
     needs="harmonyunit:TypingHarness 的 foldKeepsTheCodeForTheSameField、foldThenAnotherFieldDropsTheCode、aFoldsLaterEventKeepsTheCode")(lambda d: None)
case("LS-74", platforms="harmony", needs="harmonyunit:KeyboardActs 的 foldLetsGoOfTheFinger")(lambda d: None)
case("LS-75", platforms="harmony", needs="harmonyunit:KeyboardActs 的 densityChangeMakesTheTouchesAnew、densityChangeBuildsAnew")(lambda d: None)
case("LS-76", platforms="harmony", needs="manual:鸿蒙 Mate X7 模拟器展开后的数字侧区、两侧符号栏、换边箭头")(lambda d: None)
case("LS-77", platforms="harmony", needs="harmonyunit:KeyboardActs 的 floatingKeysAreTheStylesShape")(lambda d: None)
case("LS-79", platforms="harmony", needs="manual:鸿蒙 Mate X7 模拟器展开后宽屏侧区滑动列的长按菜单、停在整项、换边关菜单、点列边缘的缝；页面不在 harness 里")(lambda d: None)
case("LS-82", platforms="harmony", needs="harmonyunit:PanelHarness 的 theSystemsRowTakesTheThemesColours")(lambda d: None)

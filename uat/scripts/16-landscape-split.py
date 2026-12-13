"""uat/16-landscape-split.md (B0-横屏). The .md is the source of truth; each function follows its
case's 前提/操作/预期. Landscape is the display resized to (as on redroid, whose display did not turn)
2340x1080 (851 dp wide, Device.rotate), which the app sees as a landscape screen."""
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
case("LS-35", needs="manual:折叠屏模拟器上 adb emu fold/unfold（或 wm size 在 412 和 673 dp 宽之间换）时键盘马上重排；没写成脚本")(lambda d: None)
case("LS-44", needs="manual:折叠屏模拟器或 wm size 673×841 dp：展开两个方向都用横屏键盘样式，外屏用竖屏的；没写成脚本")(lambda d: None)
case("LS-47", needs="jvm:ImeRoomViewTest.theAppKeeps120dpUnderTheBar、KeyboardHeightCapTest.whereTheFloorBindsTheKeysGiveWay、"
     "ImeRoomViewTest.theBarsInsetsComingWorkTheKeysOutAgain")(lambda d: None)
case("LS-49", needs="jvm:WideScreenUatTest.anUnfoldedFoldableUprightIsLaidOutTurned、WideScreenUatTest.theUnfoldedFoldableTurnedIsAsHigh、"
     "WideScreenUatTest.aTabletUprightIsTurnedAndSplits、KeyboardAreaTest.aTabletAShortSideOver600IsLargeWhicheverWayHeld、"
     "KeyboardScreensTest.aLargeScreenIsTheDisplaysShortSideNotTheWindows")(lambda d: None)
case("LS-50", needs="jvm:KeyboardHeightCapTest.theRowsWinOverTheFloor、ImeRoomViewTest.aSmallPhonesZhuyinKeepsItsFiveRows、"
     "ImeRoomTest.flushAndFullScreenAndASideBar、LowLandscapeScreenshotTest.thePanelsAtTheFloor、LowLandscapeScreenshotTest.zhuyinsFiveRowsOf36")(lambda d: None)
case("LS-51", needs="manual:五档每行的高看截图，转屏 20 次看键盘不先矮后高；2026-11-14 在 API 33/36 模拟器上量过（061-landscape-height-impl-report）")(lambda d: None)
case("LS-55", needs="manual:新进程里第一次弹出键盘时 VideoActivity 的 ime 只报一个值（手势导航、结束进程后看 logcat）；2026-11-30 在 API 36 模拟器上量过")(lambda d: None)


case("LS-53", needs="jvm:SettingsCardsLayoutTest.onItsSide、KeyShortcutsPageScreenshotTest.landscape、KeyShortcutsPageScreenshotTest.theLargestFont、"
               "RareCharsCardsUatTest.theCardsAtNight、RareCharsCardsUatTest.theCardsInTheLargestFont、RareCharsCardsUatTest.theCardsOnTheSide")(lambda d: None)
case("LS-56", platforms="harmony", needs="manual:鸿蒙折叠屏；外屏、展开、折回各看一次九键左边的符号栏")(lambda d: None)
case("LS-57", platforms="harmony", needs="manual:鸿蒙折叠屏；符号面板外屏、展开、折回、再展开各看一次格子底色")(lambda d: None)


@case("LS-58", base="B0", mutates=True, visual=True)
def ls58(d):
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
            w = max(n.b[2] for n in s.nodes)
            d.shot("kb", f"挖孔屏转 {r * 90}°：键盘铺到挖孔那一边的屏幕边上，没有露出一条应用")
            seen.append(f"{r * 90}° {kb.b[0]}–{kb.b[2]}/{w}")
            # the hole is on the left turned 90°, on the right turned 270°
            check(kb.b[0] <= 0 if r == 1 else kb.b[2] >= w, f"转 {r * 90}° 键盘在 {kb.b[0]}–{kb.b[2]}，屏宽 {w}：挖孔那一边让出了一条")
    finally:
        d.sh(f"settings put system user_rotation 0; settings put system accelerometer_rotation {auto or 0}; cmd overlay disable {hole}")
        time.sleep(2)
        d._keys = d._kb_at = None
    return "，".join(seen)

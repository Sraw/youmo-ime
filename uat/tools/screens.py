#!/usr/bin/env python3
"""The same screens on Android, iOS and HarmonyOS side by side, one picture a screen, for a person to look at: nothing
here compares pixels (the fonts and the sizes are each platform's). Letters, nine keys, symbols and candidates, light
and dark, in the theme a fresh install of the release has (a debug APK's own default is another).

    P=~/.local/share/youmo-uat-venv/bin/python
    $P uat/tools/screens.py take android --port 5560          # an emulator with the debug APK and the text pack (uat.py packs)
    $P uat/tools/screens.py take ios --sim <name> --pack <text.youmopack>      # after ios/tools/build.sh
    $P uat/tools/screens.py take harmony --hdc 127.0.0.1:5555 --mode light     # the uat HAP installed, as uat.py run wants
    $P uat/tools/screens.py sheet

Android and iOS are turned dark and back here. HarmonyOS has no command for it: switch the emulator in its 设置, then
take again with --mode dark. Each take clears the app's data on its device, as uat.py's cases do. The shots go to
dev/uat-out/screens/<platform>/, the pictures beside them; a screen a platform could not show is said in its place, with
why."""
import argparse
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import uat  # noqa: E402

OUT = os.path.join(uat.REPO, "dev/uat-out/screens")
PLATFORMS = {"android": "Android", "ios": "iOS", "harmony": "鸿蒙"}
MODES = {"light": "浅色", "dark": "深色"}
# what each shows, whether on the nine keys, and how it is reached
SCREENS = {
    "letters": ("全键盘", False, lambda d: None),
    "candidates": ("全键盘候选", False, lambda d: typed(d, "nihao")),
    "symbols": ("符号", False, lambda d: d.press("符" if isinstance(d, uat.Device) else "symbols", after=1.0)),
    "expanded": ("展开候选", False, lambda d: (typed(d, "nihao"), tapped(d, "展开候选词列表", "expand"))),
    "predictions": ("联想", False, lambda d: (typed(d, "nihao"), d.pick(1, after=1.0))),
    "toolbar": ("工具栏", False, lambda d: tapped(d, "展开工具栏", "bar-menu")),
    "emoji": ("表情", False, lambda d: tapped(d, "表情", "bar-emoji")),
    "nine": ("九键", True, lambda d: None),
    "nine-candidates": ("九键候选", True, lambda d: typed(d, "64426")),
}
LETTERS = {"2": "abc", "4": "ghi", "6": "mno"}
WIDTH, GAP, HEAD = 540, 24, 56
# of the screen's height, from the bottom: the keyboard, its bar and a little of the app
SHOWN = 0.52


def typed(d, keys):
    if isinstance(d, uat.Device) and keys.isdigit():
        # by the letters: the app restarted for its theme does not tell a key's corner apart
        k = d.keys(refresh=True)
        d.taps([k[LETTERS[c]] for c in keys], after=0.5)
    else:
        d.type(keys, after=0.5)
    if not d.cands(want="你好"):
        raise uat.Blocked(f"打 {keys} 没有候选")


def tapped(d, desc, id):
    """a button of the bar: by what Android's screen reader says, by HarmonyOS's and iOS's id"""
    if isinstance(d, uat.Device):
        n = d.screen().find(desc=desc, where="ime")
        if not n:
            raise uat.Blocked(f"栏上没有「{desc}」")
        d.tap(n.c, 1.0)
    elif isinstance(d, uat.HarmonyDriver):
        # ⋯ alone where no button of the toolbar works yet
        d._tap_node("bar-more" if id == "bar-menu" and not d._node(id) else id)
        time.sleep(1)
    elif isinstance(d, uat.IosDriver):
        d._do(f"点「{desc}」", "tap", id=id)
        time.sleep(1)
    else:
        raise uat.Blocked(f"这个平台还没有点「{desc}」的办法")


def path(platform, screen, mode, ext="png"):
    return os.path.join(OUT, platform, f"{screen}-{mode}.{ext}")


class Android:
    def __init__(self, a):
        self.d = uat.Device(a.port, voice=False)
        self.modes = list(MODES)

    def begin(self, mode, nine):
        uat.reset(self.d, "B0-九键" if nine else "B0", "text")
        uat.app_prefs(self.d, {"light_mode_theme": "pixel#light", "dark_mode_theme": "pixel#dark"})
        self.d.sh(f"cmd uimode night {'yes' if mode == 'dark' else 'no'}")
        time.sleep(2)
        self.d.open_page("text")

    def png(self):
        return self.d.png()

    def end(self):
        self.d.sh("cmd uimode night no")


class Ios:
    def __init__(self, a):
        self.udid = uat.ios_sim(a.sim)
        self.loop = uat.ios_up(self.udid, os.path.expanduser(a.pack), os.path.join(OUT, "ios-run", "loop"))
        self.loop.call("ready", timeout=300)
        self.d = uat.IosDriver(self.udid, None, self.loop)
        self.modes = list(MODES)

    def begin(self, mode, nine):
        subprocess.run(["xcrun", "simctl", "ui", self.udid, "appearance", mode], check=True)
        self.loop.call("terminate")
        self.d.forget_learned()
        self.loop.call("launch", args=["-pinyinKeyboard", "NineKeys" if nine else "Full"], timeout=240)
        time.sleep(1)

    def png(self):
        from PIL import Image
        at = path("ios", "now", "raw")
        subprocess.run(["xcrun", "simctl", "io", self.udid, "screenshot", "--type=png", at], check=True, capture_output=True)
        with Image.open(at) as im:
            shot = im.convert("RGB")
        os.remove(at)
        return shot

    def end(self):
        try:
            self.loop.call("quit", timeout=10)
        except uat.Blocked:
            pass
        self.loop.proc.terminate()
        subprocess.run(["xcrun", "simctl", "ui", self.udid, "appearance", "light"], capture_output=True)
        subprocess.run(["xcrun", "simctl", "shutdown", self.udid], capture_output=True)


class Harmony:
    def __init__(self, a):
        if not a.hdc.startswith(("127.0.0.1:", "localhost:")):
            sys.exit(f"{a.hdc} is not an emulator: a take clears the app's data there")
        self.d = uat.HarmonyDriver(a.hdc, None, uat.HdcShell(a.hdc))
        self.modes = [a.mode]

    def begin(self, mode, nine):
        self.d.reach("B0", "text")
        if nine:
            back = lambda: (self.d.hdc.sh("uitest uiInput keyEvent Back"), time.sleep(0.8))
            back()
            self.d._tap_node("open-settings")
            if self.d._node("settings-no-group"):
                raise uat.Blocked("这个鸿蒙包没有应用数据组，键盘看不到设置")
            self.d._tap_node("settings-pinyin-keyboard")
            key = uat._layout_text(self.d.hdc.layout(), "九键")
            if not key:
                raise uat.Blocked("鸿蒙的设置页上没有「九键」")
            self.d._click(*uat._middle(key["bounds"]))
            time.sleep(0.8)
            back()
            self.d.hdc.sh("hilog -r")
            self.d.open_field("text")
            time.sleep(2.5)
            self.d._keys = self.d._key_places()
            if not self.d._keys or "a" in self.d._keys:
                raise uat.Blocked("设置里选了九键，打开键盘还不是")
        time.sleep(2)

    def png(self):
        from PIL import Image
        at = path("harmony", "now", "raw")
        self.d.hdc.sh("uitest screenCap -p /data/local/tmp/screens.png")
        self.d.hdc.recv("/data/local/tmp/screens.png", at)
        with Image.open(at) as im:
            shot = im.convert("RGB")
        os.remove(at)
        return shot

    def end(self):
        pass


def take(a):
    os.makedirs(os.path.join(OUT, a.platform), exist_ok=True)
    at = {"android": Android, "ios": Ios, "harmony": Harmony}[a.platform](a)
    missing = 0
    try:
        for mode in at.modes:
            for screen in a.screens.split(","):
                _, nine, reach = SCREENS[screen]
                # an older shot beside a failure would pass for this build's
                for ext in ("png", "txt"):
                    if os.path.exists(path(a.platform, screen, mode, ext)):
                        os.remove(path(a.platform, screen, mode, ext))
                try:
                    at.begin(mode, nine)
                    reach(at.d)
                    time.sleep(0.5)
                    at.png().save(path(a.platform, screen, mode))
                    print(f"{a.platform} {screen} {mode}")
                except (uat.Blocked, uat.Fail) as e:
                    missing += 1
                    with open(path(a.platform, screen, mode, "txt"), "w", encoding="utf-8") as f:
                        f.write(str(e))
                    print(f"{a.platform} {screen} {mode}: {e}")
    finally:
        at.end()
    return missing


def side_by_side(shots, title, font):
    """[shots]: per platform its name and its picture, or why there is none"""
    from PIL import Image, ImageDraw
    cut = []
    for name, shot in shots:
        if not isinstance(shot, str):
            shot = shot.crop((0, int(shot.height * (1 - SHOWN)), shot.width, shot.height))
            shot = shot.resize((WIDTH, round(shot.height * WIDTH / shot.width)))
        cut.append((name, shot))
    height = max([s.height for _, s in cut if not isinstance(s, str)], default=WIDTH)
    sheet = Image.new("RGB", (GAP + (WIDTH + GAP) * len(cut), HEAD + height + GAP), "#808080")
    draw = ImageDraw.Draw(sheet)
    for i, (name, shot) in enumerate(cut):
        x = GAP + (WIDTH + GAP) * i
        draw.text((x, 12), f"{name}  {title}", "white", font)
        if isinstance(shot, str):
            lines = [shot[n:n + 18] for n in range(0, len(shot), 18)]
            draw.multiline_text((x, HEAD + 24), "\n".join(lines), "white", font)
        else:
            # the bottoms level: the keyboards' heights are then seen at once
            sheet.paste(shot, (x, HEAD + height - shot.height))
    return sheet


def found(platform, screen, mode):
    from PIL import Image
    if os.path.exists(path(platform, screen, mode)):
        with Image.open(path(platform, screen, mode)) as im:
            return im.convert("RGB")
    if os.path.exists(path(platform, screen, mode, "txt")):
        with open(path(platform, screen, mode, "txt"), encoding="utf-8") as f:
            return f"没截到：{f.read()}"
    return "还没截"


def sheets():
    from PIL import ImageFont
    os.makedirs(OUT, exist_ok=True)
    font = ImageFont.truetype("/System/Library/Fonts/STHeiti Medium.ttc", 26)
    for screen, (title, *_) in SCREENS.items():
        for mode, said in MODES.items():
            shots = [(name, found(p, screen, mode)) for p, name in PLATFORMS.items()]
            out = os.path.join(OUT, f"{screen}-{mode}.png")
            side_by_side(shots, f"{title} {said}", font).save(out)
            missing = "、".join(n for n, s in shots if isinstance(s, str))
            print(out, f"缺 {missing}" if missing else "")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    t = sub.add_parser("take")
    t.add_argument("platform", choices=PLATFORMS)
    t.add_argument("--port", default="5560")
    t.add_argument("--sim", default="youmo-ios-test")
    t.add_argument("--pack", default=uat.harmony_pack() or "")
    t.add_argument("--hdc", default="127.0.0.1:5555")
    t.add_argument("--mode", choices=MODES, default="light")
    t.add_argument("--screens", default=",".join(SCREENS), help="these alone, the others' pictures kept")
    sub.add_parser("sheet")
    a = p.parse_args()
    if a.cmd == "take":
        # a screen not taken is in the pictures as such, and here
        sys.exit(1 if take(a) else 0)
    sheets()


if __name__ == "__main__":
    main()

"""HarmonyOS's own ScreenReader on the emulator, for a case: switched on in 设置 and confirmed, off again however the case
ends. An injected tap explores as a finger's does, and a key is done by two quick ones. 设置 in English or Chinese."""
import json
import re
import time

from uat import Blocked

SETTINGS = "com.huawei.hmos.settings"
SWITCH = "Setting.AccessibilityScreenReaderSettings.screenreader_switch_group.screenreader_switch.result"
STEPS = (("Accessibility", "辅助功能"), ("ScreenReader", "屏幕朗读"))
CANCEL = ("", "Cancel", "取消")


class Reader:
    def __init__(self, d):
        self.hdc = d.hdc
        # confirmed in 设置 and not yet seen up
        self.asked = False

    def nodes(self):
        layout = self.hdc.layout()
        out, todo = [], [json.loads(layout) if isinstance(layout, str) else layout]
        while todo:
            n = todo.pop()
            out.append(n.get("attributes", {}))
            todo += reversed(n.get("children", []))
        return out

    def node(self, id):
        return next((a for a in self.nodes() if a.get("id") == id), None)

    def at(self, a):
        left, top, right, bottom = map(int, re.findall(r"-?\d+", a["bounds"]))
        return (left + right) // 2, (top + bottom) // 2

    def touch(self, a):
        self.hdc.sh("uitest uiInput click %d %d" % self.at(a))
        time.sleep(1.2)

    def twice(self, a, hold_ms=40):
        """the two taps that do what is under the reader's focus, the second held"""
        self.touch(a)
        p = "%d %d" % self.at(a)
        self.hdc.sh(f"uinput -T -d {p} -i 40 -u {p} -i 100 -d {p} -i {hold_ms} -u {p}")
        time.sleep(2)

    def slide(self, a, dx, dy, seconds):
        """two taps, the second held and moved, so slowly that the hold is over before it counts as a move"""
        self.touch(a)
        (x, y), n = self.at(a), len(self.heard())
        self.hdc.sh(f"uinput -T -d {x} {y} -i 40 -u {x} {y} -i 100 -m {x} {y} {x + dx} {y + dy} {seconds * 1000}")
        time.sleep(2)
        return self.heard()[n:]

    def heard(self):
        """what the keyboard had the reader say, by its uat build's log"""
        log = self.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: announced'")
        return [line.split("announced: ", 1)[1].strip() for line in log.splitlines() if "announced: " in line]

    def comes(self, true, seconds=10):
        end = time.time() + seconds
        while not (got := true()) and time.time() < end:
            time.sleep(0.5)
        return got

    def keys(self):
        """the drawn keys' nodes by id"""
        return {a["id"][4:]: a for a in self.nodes() if a.get("id", "").startswith("say-")}

    def toggle(self, on):
        """by the system's shortcut, whatever is on the screen"""
        self.hdc.sh("uinput -K -d 16 -d 17 -i 4000 -u 16 -u 17")
        return self._comes(on)

    def runs(self):
        return "hmos.screenreader" in self.hdc.sh("ps -ef | grep 'hmos.[s]creenreader'")

    def _page(self):
        self.hdc.sh(f"aa force-stop {SETTINGS}; aa start -b {SETTINGS} -a {SETTINGS}.MainAbility")
        time.sleep(4)
        for names in STEPS:
            for _ in range(9):
                if row := next((a for a in self.nodes() if a.get("text") in names), None):
                    break
                self.hdc.sh("uitest uiInput swipe 660 2100 660 1000 3000")
                time.sleep(1)
            else:
                raise Blocked(f"设置里找不到「{names[1]}」")
            self.touch(row)
            time.sleep(1)

    def _comes(self, on, seconds=20):
        """whether the reader is on (off) within the seconds, at two looks running: one restarting is neither"""
        end, seen = time.time() + seconds, 0
        while True:
            seen = seen + 1 if self.runs() == on else 0
            if seen == 2:
                return True
            if not seen and time.time() > end:
                return False
            time.sleep(2)

    def off(self):
        """by the system's shortcut, as 设置 cannot be scrolled by one finger while it explores. The shortcut is a
        toggle: pressed again only where the reader stayed on, and first once one just confirmed had time to come up"""
        if self.asked:
            self._comes(True)
            self.asked = False
        if self._comes(False, 4):
            return
        for _ in range(3):
            if self.toggle(False):
                return
        raise RuntimeError("屏幕朗读没关掉：在模拟器上同时按住两个音量键 3 秒")

    def __enter__(self):
        try:
            self.off()
            try:
                self._page()
            except Blocked:
                # a tap on a row still moving opens nothing
                self._page()
            self.touch(self.node(SWITCH))
            # its button counts down before it can be pressed
            time.sleep(12)
            yes = [a for a in self.nodes() if a.get("type") == "Button" and a.get("text", "") not in CANCEL]
            if not yes:
                raise Blocked("屏幕朗读的确认页没出来")
            self.asked = True
            self.touch(yes[-1])
            if not self._comes(True):
                raise Blocked("屏幕朗读没开起来")
            self.asked = False
        except BaseException:
            self.off()
            raise
        return self

    def __exit__(self, *_):
        self.off()

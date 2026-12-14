#!/usr/bin/env python3
"""What IME Kit tells the keyboard around each of its calls, on an emulator with a debug UAT HAP (UAT=1 build-hap.sh,
installed): the debug build's `ime-event` (ImeEvents) and `field-call` (RealField) lines after each step, which the
harness's ClientCases.ets is written from. measure-field.py [<hdc serial>]; the text pack as for uat.py
(HARMONY_TEXT_PACK)."""
import os
import re
import sys
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../uat/tools"))
import uat  # noqa: E402

serial = sys.argv[1] if len(sys.argv) > 1 else "127.0.0.1:5555"
d = uat.HarmonyDriver(serial, None, uat.HdcShell(serial))
d.reach("B0", None)
time.sleep(2)


def step(label, act, wait=1.5):
    d.hdc.sh("hilog -r")
    act()
    time.sleep(wait)
    print(f"## {label}")
    for line in d.hdc.sh("hilog -x -D 0x5970 | grep -E 'ime-event|field-call'").splitlines():
        m = re.search(r"youmo: (.*)$", line)
        if m:
            print("  " + m.group(1))


def field_left(name):
    b = d._node(name)["bounds"]
    return int(re.findall(r"-?\d+", b)[0]) + 20, uat._middle(b)[1]


step("type n", lambda: d.type("n"))
step("type ihao", lambda: d.type("ihao"))
step("space (commits 你好)", lambda: d.press("space"))
step("backspace", lambda: d.press("backspace"))
step("type women, space", lambda: (d.type("women"), d.press("space")), 2.5)
step("the user taps the field's start", lambda: d.hdc.sh("uitest uiInput click %d %d" % field_left("try-lines")))
step("another field (url)", lambda: d.open_field("url"), 2.5)
step("the text field again", lambda: d.open_field("text"), 2.5)
step("hidden by Back", lambda: d.hdc.sh("uitest uiInput keyEvent Back"), 2.5)
step("shown again (the field tapped)", lambda: d.open_field("text"), 2.5)
step("the system's input method", lambda: d.hdc.sh("ime -s com.huawei.hmos.inputmethod"), 2.5)
step("ours again", lambda: d.hdc.sh(f"ime -s {uat.HARMONY_BUNDLE}"), 3)
step("away and back at once", lambda: d.hdc.sh(f"ime -s com.huawei.hmos.inputmethod; ime -s {uat.HARMONY_BUNDLE}"), 3)

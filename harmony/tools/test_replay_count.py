#!/usr/bin/env python3
"""How many cases each platform's replay test expects, against youmo-replay's own table: the Kotlin and HarmonyOS numbers
are theirs to write, and HarmonyOS's test runs on a device alone. python3 harmony/tools/test_replay_count.py."""
import pathlib
import re
import unittest

REPO = pathlib.Path(__file__).resolve().parents[2]


def number(path, pattern):
    return int(re.search(pattern, (REPO / path).read_text(encoding="utf-8"))[1])


class ReplayCount(unittest.TestCase):
    def test_every_platform_expects_the_cases_there_are(self):
        table = re.search(r"const CASES[^=]*=\s*&\[(.*?)\];", (REPO / "lib/engine-rs/replay/src/lib.rs").read_text(encoding="utf-8"), re.S)[1]
        cases = sum(int(n) for n in re.findall(r'\("\w+", (\d+)\)', table))
        doors = number("lib/engine-rs/ffi-ohos/src/replay_doors.rs", r"replay (\d+) cases")
        kotlin = "lib/engine-binding/src/test/kotlin/org/fcitx/fcitx5/android/engine/rs/RustReplayTest.kt"
        self.assertEqual(cases, number("lib/engine-rs/replay/tests/replay.rs", r"replay (\d+) cases"))
        self.assertEqual(cases, number(kotlin, r"replay (\d+) cases"))
        self.assertEqual(cases + doors, number("harmony/entry/src/ohosTest/ets/test/Replay.test.ets", r"replay (\d+) cases"))


if __name__ == "__main__":
    unittest.main()

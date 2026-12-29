#!/usr/bin/env python3
"""sim-test.sh with Xcode's tools as stubs: python3 ios/tools/test_sim_test.py. No Xcode, no simulator."""
import os
import pathlib
import subprocess
import tempfile
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent
STUBS = {
    "xcrun": """#!/bin/sh
case "$*" in
  *get_app_container*data) echo "$STUB/appdata" ;;
  *get_app_container*) echo "$STUB/group" ;;
  *xcresulttool*) echo '{"totalTestCount": 1}' ;;
esac
""",
    # what the tests did, by the case: a crash report left, or the script itself killed
    "xcodebuild": """#!/bin/sh
echo "$@" >> "$STUB/tests"
echo "Test Case '-[YoumoUITests.TypingUITests testMenu]' passed (3.0 seconds)."
[ -z "$CRASH" ] || echo SIM-1 > "$HOME/Library/Logs/DiagnosticReports/YoumoKeyboard-1.ips"
[ -z "$KILL" ] || kill -9 "$PPID"
exit 0
""",
    "plutil": "#!/bin/sh\necho group.com.apple.FileProvider.LocalStorage\n",
    "hdiutil": "#!/bin/sh\nexit 1\n",
    "sqlite3": "#!/bin/sh\n",
    "sleep": "#!/bin/sh\n",
    "zip": "#!/bin/sh\n",
}


class SimTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()
        ios = self.dir / "repo/ios"
        self.write("repo/ios/tools/sim-test.sh", (TOOLS / "sim-test.sh").read_text())
        for name, text in STUBS.items():
            self.write(f"bin/{name}", text)
        for name in ["repo/ios/tools/fx-theme.py", "repo/ios/tools/heavy-theme.py", "pack", "repo/web/theme-maker/examples/picture/theme.xml",
                     "repo/web/theme-maker/examples/layouts/a.layout", "appdata/a", "group/a", "home/Library/Logs/DiagnosticReports/a",
                     "home/Library/Developer/CoreSimulator/Devices/SIM-1/data/Containers/Shared/AppGroup/F/"
                     ".com.apple.mobile_container_manager.metadata.plist"]:
            self.write(name, "")
        (ios / "build/dd/Build/Products/Debug-iphonesimulator/Youmo.app/PlugIns/YoumoKeyboard.appex/engine").mkdir(parents=True)
        self.write("repo/ios/UITests/TypingUITests.swift", "final class TypingUITests: XCTestCase {\n    func testMenu() {}\n}\n")
        self.write("repo/ios/UITests/MoreUITests.swift", "extension TypingUITests {\n    @MainActor func testMore() throws {}\n}\n")
        self.write("repo/ios/HarnessTests/KeysTests.swift", "final class KeysTests: HarnessCase {\n    func testNihao() {}\n}\n")
        self.finished = ios / "build/finished"

    def write(self, name, text):
        path = self.dir / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)

    def run_tests(self, tests, **env):
        env = {"PATH": f"{self.dir}/bin:{os.environ['PATH']}", "HOME": str(self.dir / "home"), "STUB": str(self.dir), "SIM_UDID": "SIM-1",
               "SERIAL": "1", "CRASH": "", "KILL": ""} | env
        return subprocess.run(["bash", str(self.dir / "repo/ios/tools/sim-test.sh"), str(self.dir / "pack"), tests],
                              env=env, capture_output=True, text=True)

    def test_a_name_that_is_no_test_is_named_and_nothing_runs(self):
        for tests, wrong in [("testMenu,testMneu", "testMneu"), ("KeysTests/testNihoa,testMenu", "KeysTests/testNihoa"),
                             ("KeyTests,harness", "KeyTests"), ("testMenu,testNihao", "testNihao")]:
            with self.subTest(tests=tests):
                result = self.run_tests(tests)
                self.assertEqual(1, result.returncode)
                self.assertEqual(f"no such test: {wrong}\n", result.stderr)
                self.assertFalse((self.dir / "tests").exists())

    def test_the_tests_there_are_run_and_the_run_is_marked_finished(self):
        result = self.run_tests("testMenu,testMore,KeysTests,KeysTests/testNihao,unit")
        self.assertEqual(0, result.returncode, result.stdout + result.stderr)
        ran = (self.dir / "tests").read_text()
        for name in ["YoumoUITests/TypingUITests/testMore", "YoumoHarnessTests/KeysTests/testNihao"]:
            self.assertIn(f"-only-testing:{name}", ran)
        self.assertTrue(self.finished.exists())

    def test_a_crash_report_is_looked_for_before_the_mark(self):
        result = self.run_tests("testMenu", CRASH="1")
        self.assertEqual(1, result.returncode)
        self.assertIn("the keyboard crashed:", result.stdout)
        self.assertTrue(self.finished.exists())

    def test_a_run_killed_leaves_no_mark_not_the_last_runs_either(self):
        self.finished.touch()
        self.assertNotEqual(0, self.run_tests("testMenu", KILL="1").returncode)
        self.assertFalse(self.finished.exists())


if __name__ == "__main__":
    unittest.main()

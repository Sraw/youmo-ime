#!/usr/bin/env python3
"""replay.sh and harness.sh stop when a HAP does not go on the device, whose last tests would run then: python3
harmony/tools/test_install.py. The builds and hdc are stubs: no DevEco Studio, no device."""
import os
import pathlib
import subprocess
import tempfile
import unittest

TOOLS = pathlib.Path(__file__).resolve().parent
OUTPUTS = "build/default/outputs"
# hdc's own words; its status is 0 either way
DONE = "[Info]App install path:a.hap msg:install bundle successfully."
FAILED = "[Info]App install path:a.hap msg:error: failed to install bundle. code:9568289 error: "
# each call to its log; an install answers with the file `says`, or once with `first` if that is there
HDC = """#!/bin/sh
echo "$*" >> "$STUB/calls"
[ "$1" = install ] || exit 0
if [ -f "$STUB/first" ]; then cat "$STUB/first"; else cat "$STUB/says"; fi
case "$*" in *.hsp) rm -f "$STUB/first" ;; esac
"""


class InstallTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()
        tools = self.dir / "repo/harmony/tools"
        for name in ["replay.sh", "harness.sh", "install-tests.sh"]:
            self.write(tools / name, (TOOLS / name).read_text())
        for name in ["build-ink.sh", "build-hap.sh", "build-so.sh"]:
            self.write(tools / name, "#!/bin/sh\n")
        self.write(self.dir / "deveco/tools/hvigor/bin/hvigorw", "#!/bin/sh\n")
        self.write(self.dir / "deveco/sdk/default/openharmony/toolchains/hdc", HDC)
        self.write(self.dir / "repo/app/packs.properties", "text.version=4\n")
        self.write(self.dir / "repo/harmony/textpack" / OUTPUTS / "default/textpack-default-signed.hsp", "")
        self.write(self.dir / "repo/harmony/entry/src/ohosTest/ets/harness/A.test.ets", "harnessCase('A/a', () => {})\n")

    def write(self, path, text):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(0o755)
        return path

    def calls(self, script, says, first=None):
        """what [script] asked of hdc, an install answered with [says] (the first round with [first]); and its result"""
        (self.dir / "calls").write_text("")
        (self.dir / "says").write_text(says + "\n")
        if first:
            (self.dir / "first").write_text(first + "\n")
        env = {k: v for k, v in os.environ.items() if not k.startswith(("YOUMO_", "HARMONY_", "HDC_", "HARNESS_", "TEXT_PACK"))}
        env |= {"DEVECO": str(self.dir / "deveco"), "STUB": str(self.dir), "HARMONY_TEXT_PACK": str(self.dir / "says")}
        result = subprocess.run(["sh", str(self.dir / "repo/harmony/tools" / script)], env=env, capture_output=True, text=True)
        return [c.split()[0] for c in (self.dir / "calls").read_text().splitlines()], result

    def test_a_failed_install_ends_the_run_and_says_why(self):
        for script in ["replay.sh", "harness.sh"]:
            for says in [FAILED + "install no space", "[Fail]Not match target founded, check connect-key please"]:
                with self.subTest(script=script, says=says):
                    calls, result = self.calls(script, says)
                    self.assertEqual(["install", "install"], calls)
                    self.assertNotEqual(0, result.returncode)
                    self.assertIn(says, result.stderr)

    def test_a_hap_signed_otherwise_is_taken_off_and_the_run_goes_on(self):
        for script in ["replay.sh", "harness.sh"]:
            with self.subTest(script=script):
                calls, _ = self.calls(script, DONE, first=FAILED + "install sign info inconsistent")
                self.assertEqual(["install", "install", "uninstall", "install", "install", "shell"], calls[:6])


if __name__ == "__main__":
    unittest.main()

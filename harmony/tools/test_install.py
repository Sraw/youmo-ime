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
DONE = "[Info]App install path:a.hap msg:install bundle successfully. "
FAILED = "[Info]App install path:a.hap msg:error: failed to install bundle. code:9568289 error: "
OTHERWISE = FAILED + "install sign info inconsistent"
EMULATOR, PHONE = "127.0.0.1:5555", "2LQ0223A17004417"
# each call to its log; the first installs answer with the lines of `says`, the later ones with its last: a line for each
# file, or what is between its |
HDC = """#!/bin/sh
echo "$*" >> "$STUB/calls"
[ "$1 $2" != "list targets" ] || exec cat "$STUB/targets"
case "$*" in *" install "*) ;; *) exit 0 ;; esac
line="$(head -1 "$STUB/says")"
case "$line" in
  *"|"*) echo "$line" | tr "|" "\n" ;;
  *) for f in "$@"; do case "$f" in *.hap|*.hsp) echo "$line" ;; esac; done ;;
esac
echo "AppMod finish"
[ "$(wc -l < "$STUB/says")" -eq 1 ] || { sed 1d "$STUB/says" > "$STUB/rest"; mv "$STUB/rest" "$STUB/says"; }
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

    def calls(self, script, *says, targets=(EMULATOR,), **env):
        """what [script] asked of hdc, its installs answered with [says] in turn, [targets] plugged in; and its result"""
        (self.dir / "calls").write_text("")
        (self.dir / "says").write_text("".join(f"{line}\n" for line in says))
        (self.dir / "targets").write_text("".join(f"{line}\r\n" for line in targets))
        kept = {k: v for k, v in os.environ.items() if not k.startswith(("YOUMO_", "HARMONY_", "HDC_", "HARNESS_", "TEXT_PACK"))}
        env = kept | {"DEVECO": str(self.dir / "deveco"), "STUB": str(self.dir), "HARMONY_TEXT_PACK": str(self.dir / "says")} | env
        result = subprocess.run(["sh", str(self.dir / "repo/harmony/tools" / script)], env=env, capture_output=True, text=True)
        return (self.dir / "calls").read_text().splitlines(), result

    def stopped(self, asked, *says, **more):
        """each script ended after hdc was [asked] these, no more; what it said"""
        for script in ["replay.sh", "harness.sh"]:
            with self.subTest(script=script, says=says):
                calls, result = self.calls(script, *says, **more)
                self.assertEqual(asked, [verb(c) for c in calls])
                self.assertNotEqual(0, result.returncode)
                yield result.stderr

    def test_an_install_without_hdcs_words_of_success_ends_the_run_and_says_why(self):
        for says in [FAILED + "install no space", "[Fail]Not match target founded, check connect-key please", "msg:error: x"]:
            for said in self.stopped(["list", "uninstall", "install"], says):
                self.assertIn(says, said)
            for said in self.stopped(["list", "uninstall", "install", "install"], DONE, says):
                self.assertIn(says, said)
        for said in self.stopped(["list", "uninstall", "install"], ""):
            self.assertIn("not installed", said)
        # one of the two went on, or one alone is told of
        for says in [f"{FAILED}|{DONE}", f"{DONE}|"]:
            for said in self.stopped(["list", "uninstall", "install"], says):
                self.assertIn("not installed", said)

    def test_an_emulators_app_is_taken_off_first_and_our_keyboard_chosen(self):
        for script in ["replay.sh", "harness.sh"]:
            with self.subTest(script=script):
                calls, result = self.calls(script, DONE)
                self.assertEqual(["list", "uninstall", "install", "install", "shell", "shell", "shell"], [verb(c) for c in calls])
                # none asked of whichever device is there
                self.assertEqual([], [c for c in calls[1:] if not c.startswith(f"-t {EMULATOR} ")])
                # the stub names no keyboard in use: no test ran
                self.assertNotEqual(0, result.returncode)
                self.assertIn("our keyboard is not the one in use", result.stderr)

    def test_a_phones_app_is_not_taken_off_before_a_good_install(self):
        for script in ["replay.sh", "harness.sh"]:
            with self.subTest(script=script):
                calls, _ = self.calls(script, DONE, targets=[PHONE])
                self.assertEqual(["list", "install", "install"], [verb(c) for c in calls][:3])
                self.assertNotIn("uninstall", [verb(c) for c in calls])

    def test_a_phone_keeps_its_app_and_what_it_learned(self):
        for said in self.stopped(["list", "install"], OTHERWISE, DONE, targets=[PHONE]):
            self.assertIn(f"{PHONE} is not an emulator", said)
        for said in self.stopped(["install"], OTHERWISE, DONE, HDC_SERIAL=PHONE):
            self.assertIn(f"{PHONE} is not an emulator", said)

    def test_no_device_or_several_is_no_run(self):
        for targets, want in [(["[Empty]"], "no HarmonyOS device"), ([EMULATOR, PHONE], f"by HDC_SERIAL: {EMULATOR} {PHONE}")]:
            for said in self.stopped(["list"], DONE, targets=targets):
                self.assertIn(want, said)


def verb(call):
    words = call.split()
    return words[2] if words[0] == "-t" else words[0]


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Each check of check-package.py fails on a bad sample, and package.sh signs with what it was given and names nobody:
python3 mac/tools/test_package.py, on a Mac. Nothing is built or installed; no certificate and no account, whose programs
are stubs here."""
import contextlib
import importlib.util
import io
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

TOOLS = pathlib.Path(__file__).resolve().parent
REPO = TOOLS.parents[1]
spec = importlib.util.spec_from_file_location("check_package", TOOLS / "check-package.py")
cp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cp)

APPS = ["./幽默输入法.app", "./幽默输入法设置.app"]
BOM = [".\t40755\t0\t0"] + [f"{a}{f}" for a in APPS for f in ("\t40755\t0\t0", "/Contents/MacOS/x\t100755\t0\t0", "/Contents/Info.plist\t100644\t0\t0")]
INFO = """<pkg-info version="1.2" install-location="/Library/Application Support/Youmo/new" auth="root">
<bundle id="a"/><bundle-version/><relocate/><scripts><preinstall/><postinstall/></scripts></pkg-info>"""
DIST = (TOOLS.parent / "Installer/distribution.xml").read_text().replace("@LEAST@", "14.0").replace("@NUMBERS@", "1.2")


class Checks(unittest.TestCase):
    def misses(self, check, *args):
        cp.misses.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            check(*args)
        return "\n".join(cp.misses)

    def test_the_files(self):
        self.assertEqual(self.misses(cp.check_bom, BOM), "")
        for was, now, said in [("\t0\t0", "\t501\t0", "not root's"), ("40755", "40775", "775"), ("100755", "104755", "4755"),
                               ("100644", "100755", "not 644"), ("100644", "120644", "neither"), ("Info.plist", "._Info.plist", "leavings"),
                               ("设置.app", ".app2", "it lays")]:
            self.assertIn(said, self.misses(cp.check_bom, [line.replace(was, now) for line in BOM]), now)

    def test_what_the_package_says_of_itself(self):
        said = lambda text: self.misses(cp.check_info, ET.fromstring(text), "1.2")
        self.assertEqual(said(INFO), "")
        for was, now, miss in [("/new", "", "goes to"), ('auth="root"', "", "password"), ('version="1.2"', 'version="1"', "version"),
                               ("<relocate/>", '<relocate><bundle id="a"/></relocate>', "elsewhere"),
                               ("<bundle-version/>", '<bundle-version><bundle id="a"/></bundle-version>', "older"), ("<preinstall/>", "", "scripts")]:
            self.assertIn(miss, said(INFO.replace(was, now)), now)

    def test_where_it_can_go(self):
        said = lambda text: self.misses(cp.check_distribution, ET.fromstring(text.encode()), "1.2", "14.0")
        self.assertEqual(said(DIST), "")
        for was, now, miss in [('currentUserHome="false"', 'currentUserHome="true"', "elsewhere"), ('min="14.0"', 'min="13.0"', "14.0"),
                               ('"arm64"', '"arm64,x86_64"', "arm64"), ('version="1.2"', 'version="1.1"', "1.2")]:
            self.assertIn(miss, said(DIST.replace(was, now)), now)

    def test_nobody_is_named(self):
        said = lambda data: self.misses(cp.check_private, "f", data, {"某 人".encode()})
        self.assertEqual(said("/youmo/lib 幽默 Sraw".encode()), "")
        for data in [b"x/Users/a/b", b"/private/tmp/x", b"-----BEGIN PRIVATE KEY-----", b"BEGIN RSA PRIVATE KEY", "a某 人b".encode()]:
            self.assertNotEqual(said(data), "", data)
        self.assertNotIn("某", said("某 人".encode()), "the name itself is not printed")

    def program(self, to, target="arm64-apple-macos14.0", text="", options=("--options", "runtime")):
        subprocess.run(["xcrun", "--sdk", "macosx", "clang", "-target", target, "-x", "c", "-", "-o", to], check=True, capture_output=True,
                       input=b"const char *text = \"%s\"; int main(void) { return !text; }" % "".join(f"\\x{b:02x}" for b in text).encode())
        subprocess.run(["codesign", "--force", "--sign", "-", *options, to], check=True, capture_output=True)
        return to

    def test_the_programs(self):
        with tempfile.TemporaryDirectory() as d:
            exe = pathlib.Path(d) / "x"
            said = lambda signed=False, **how: self.misses(cp.check_program, "x", self.program(exe, **how), "14.0", signed)
            self.assertEqual(said(), "")
            self.assertIn("arm64 alone", said(target="x86_64-apple-macos14.0"))
            self.assertIn("not 14.0", said(target="arm64-apple-macos13.0"))
            self.assertIn("hardened", said(options=()))
            self.assertIn("test key", said(text=sorted(cp.test_keys())[0]))
            self.assertRegex(said(signed=True), "(?s)Developer ID.*timestamp")

    def test_an_app(self):
        with tempfile.TemporaryDirectory() as d:
            name = cp.SETTINGS
            app, (ident, program) = pathlib.Path(d) / name, cp.APPS[name]
            (app / "Contents/MacOS").mkdir(parents=True)
            info = {"CFBundleIdentifier": ident, "CFBundleExecutable": program, "YoumoVersion": "1-test.2", "LSMinimumSystemVersion": "14.0",
                    "CFBundleShortVersionString": "1", "CFBundleVersion": "7.2", "CFBundleLocalizations": ["zh-Hans", "en"]}
            (app / "Contents/Info.plist").write_bytes(cp.plistlib.dumps(info))
            self.program(app / "Contents/MacOS" / program)
            (app / "Contents/Resources").mkdir()
            notices = app / "Contents/Resources/licenses.txt"
            notices.write_text("uniffi")
            sign = lambda: subprocess.run(["codesign", "--force", "--sign", "-", app], check=True, capture_output=True)
            sign()
            said = lambda shown="1-test.2", numbers="1.2": self.misses(cp.check_app, app, shown, numbers, "14.0")
            self.assertEqual(said(), "")
            self.assertIn("1-test.3", said(shown="1-test.3"))
            self.assertIn("not version 1.3", said(numbers="1.3"))
            (app / "Contents/Info.plist").write_bytes(cp.plistlib.dumps({**info, "CFBundleLocalizations": ["en"]}))
            notices.write_text("")
            sign()
            self.assertIn("languages ['en']", said())
            self.assertIn("no licences", said())
            (app / "Contents/MacOS" / program).write_bytes(b"1")
            self.assertIn("does not verify", said())

    def test_who_may_install(self):
        script = ET.fromstring(DIST.encode()).find("script").text
        for arm, fits in [("1", "true"), ("undefined", "false")]:
            run = f"var my={{result:{{}}}},system={{sysctl:()=>{arm},localizedString:(s)=>s}};{script};String(fits())+my.result.type"
            said = subprocess.run(["osascript", "-l", "JavaScript", "-e", run], capture_output=True, text=True, check=True).stdout.strip()
            self.assertEqual(said, fits + ("undefined" if fits == "true" else "Fatal"))


HASHES = {"Apple Development": "A" * 40, "Developer ID Application": "B" * 40, "Developer ID Installer": "C" * 40}
WHO = "Somebody Real (TEAM123456)"
STUB = """#!/bin/bash
echo "$(basename "$0") $*" >> "$SAID"
case "$(basename "$0") $1" in
  "security find-identity") cat "$KEYCHAIN" ;;
  "xcrun --sdk") while [ "$1" != -o ]; do shift; done; echo 1 > "$2" ;;
  "python3 "*try-package.py) [ -z "$UNFIT" ] || exit 1 ;;
  "python3 "*) [ -z "$BAD" ] || exit 1 ;;
  "xcrun notarytool") echo "  status: ${APPLE:-Accepted} for %s" ;;
  "productsign --timestamp") echo "signing with identity \\"Developer ID Installer: %s\\""; [ -z "$FAILS" ] || exit 1; cp "${@:4:1}" "${@:5:1}" ;;
esac
""" % (WHO, WHO)


class Script(unittest.TestCase):
    """package.sh in a tree of its own, with two apps of nothing."""

    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()
        self.tree = self.dir / "tree"
        plugins = "build-logic/convention/src/main/kotlin/"
        for name in ["mac/tools", "mac/Installer", "mac/App/Info.plist", "ios/tools/version.sh", plugins + "Versions.kt", plugins + "EngineDataPlugin.kt"]:
            to = self.tree / name
            to.parent.mkdir(parents=True, exist_ok=True)
            (shutil.copytree if (REPO / name).is_dir() else shutil.copy)(REPO / name, to)
        self.version = subprocess.run(["bash", "-c", "TEST=3; . mac/tools/version.sh; echo $YOUMO_SHOWN"], cwd=self.tree,
                                      check=True, capture_output=True, text=True).stdout.strip()
        for name in cp.APPS:
            contents = self.tree / "mac/build" / name / "Contents"
            (contents / "MacOS").mkdir(parents=True)
            (contents / "MacOS/x").write_text("1")
            (contents / "Info.plist").write_text('<plist version="1.0"><dict><key>YoumoVersion</key><string>%s</string><key>CFBundleIdentifier'
                                                 '</key><string>%s</string></dict></plist>' % (self.version, cp.APPS[name][0]))
        (self.dir / "bin").mkdir()
        for name in ["security", "codesign", "productsign", "xcrun", "python3"]:
            at = self.dir / "bin" / name
            at.write_text(STUB)
            at.chmod(0o755)

    def package(self, *args, has=HASHES, fails="", tried="--untried", **env):
        lines = [f'  {i}) {h} "{kind}: {WHO}"' for i, (kind, h) in enumerate(has.items(), 1)]
        (self.dir / "keychain").write_text("\n".join(lines) + "\n")
        (self.dir / "said").write_text("")
        env = {"PATH": f"{self.dir}/bin:{os.environ['PATH']}", "HOME": os.environ["HOME"], "KEYCHAIN": str(self.dir / "keychain"),
               "SAID": str(self.dir / "said"), "FAILS": fails, **env}
        done = subprocess.run(["mac/tools/package.sh", "--built", "--test", "3", *tried.split(), *args], cwd=self.tree, env=env, capture_output=True, text=True)
        self.assertNotIn("Somebody", done.stdout + done.stderr)
        self.assertNotIn("TEAM123456", done.stdout + done.stderr)
        return done.returncode, done.stdout + done.stderr, (self.dir / "said").read_text()

    def test_ad_hoc_without_a_word_of_certificates(self):
        code, out, said = self.package()
        self.assertEqual(code, 0, out)
        self.assertIn(f"youmo-mac-{self.version}-arm64-untried.pkg", out)
        self.assertNotRegex(said, "productsign|notarytool|find-identity")

    def test_one_is_tried_before_it_is_left_or_said_to_be_for_nobody(self):
        code, out, said = self.package(tried="")
        self.assertNotEqual(code, 0)
        self.assertIn("--try", out)
        (self.dir / "pack").write_text("1")
        code, out, said = self.package(tried=f"--try {self.dir}/pack")
        self.assertNotEqual(code, 0)
        self.assertIn("YOUMO_VM", out)
        (self.dir / "guest.pw").write_text("1")
        code, out, said = self.package(tried=f"--try {self.dir}/pack", YOUMO_VM=str(self.dir))
        self.assertEqual(code, 0, out)
        self.assertRegex(said, rf"(?s)check-package.py .*try-package.py \S*/youmo-mac-{re.escape(self.version)}-arm64-untried.pkg {self.dir}/pack")
        self.assertNotIn("not tried", out)
        packages = lambda: sorted(p.name for p in (self.tree / "mac/build").rglob("*.pkg"))
        tried, untried = f"youmo-mac-{self.version}-arm64.pkg", f"youmo-mac-{self.version}-arm64-untried.pkg"
        self.assertEqual(packages(), [tried])
        code, out, said = self.package(tried=f"--try {self.dir}/pack", YOUMO_VM=str(self.dir), UNFIT="1")
        self.assertNotEqual(code, 0)
        self.assertEqual(packages(), [tried], "the one tried before, and nothing of this one")
        code, out, said = self.package()
        self.assertEqual(packages(), [untried, tried])
        self.assertIn("not tried", out)
        self.assertNotIn("try-package", said)

    def test_made_up_words_are_for_nobody_else(self):
        (self.tree / "mac/build/幽默输入法.app/Contents/MacOS/youmo-voice").write_text("1")
        (self.dir / "pack").write_text("1")
        (self.dir / "guest.pw").write_text("1")
        code, out, said = self.package(tried=f"--try {self.dir}/pack", YOUMO_VM=str(self.dir))
        self.assertNotEqual(code, 0)
        self.assertIn("built with VOICE=fake", out)
        code, out, said = self.package()
        self.assertEqual(code, 0, out)
        resources = self.tree / "mac/build/幽默输入法.app/Contents/Resources"
        resources.mkdir(exist_ok=True)
        (resources / "silero_vad.ort").write_text("1")
        code, out, said = self.package(tried=f"--try {self.dir}/pack", YOUMO_VM=str(self.dir))
        self.assertEqual(code, 0, out)
        self.assertIn("try-package.py", said)

    def test_signed_with_the_two_given_and_sent_to_apple_where_asked(self):
        given = ["--sign", "--app-identity", f"Developer ID Application: {WHO}", "--installer-identity", "C" * 40]
        code, out, said = self.package(*given)
        self.assertEqual(code, 0, out)
        self.assertEqual(len(re.findall("codesign .*--options runtime --timestamp --sign B{40}", said)), 3, said)
        self.assertRegex(said, "productsign --timestamp --sign C{40}")
        self.assertNotIn("notarytool", said)
        code, out, said = self.package(*given, "--notarise", YOUMO_NOTARY_PROFILE="p")
        self.assertEqual(code, 0, out)
        self.assertRegex(said, "(?s)python3 .*check-package.py .*notarytool submit .*--keychain-profile p --wait.*stapler staple.*python3 .*--notarised")

    def test_one_that_fails_the_check_goes_nowhere(self):
        ids = {"YOUMO_APP_IDENTITY": "B" * 40, "YOUMO_INSTALLER_IDENTITY": "C" * 40, "YOUMO_NOTARY_PROFILE": "p"}
        for args, env, sent in [((), {"BAD": "1"}, False), (("--sign", "--notarise"), {**ids, "BAD": "1"}, False),
                                (("--sign", "--notarise"), {**ids, "APPLE": "Invalid"}, True)]:
            code, out, said = self.package(*args, **env)
            self.assertNotEqual(code, 0)
            self.assertEqual("notarytool" in said, sent)
            self.assertNotIn("stapler", said)
            self.assertEqual("status: Invalid" in out, sent, out)
            self.assertEqual(list((self.tree / "mac/build").rglob("*.pkg")), [])

    def test_what_is_missing_is_said_and_nothing_made(self):
        both = {"YOUMO_APP_IDENTITY": "B" * 40, "YOUMO_INSTALLER_IDENTITY": "C" * 40}
        without = lambda kind: {k: v for k, v in HASHES.items() if k != kind}
        for args, has, env, part in [
                (["--sign"], HASHES, {}, "--app-identity or YOUMO_APP_IDENTITY"),
                (["--sign"], HASHES, {"YOUMO_APP_IDENTITY": "B" * 40}, "--installer-identity or YOUMO_INSTALLER_IDENTITY"),
                (["--sign"], without("Developer ID Application"), both, "no valid Developer ID Application"),
                (["--sign"], without("Developer ID Installer"), both, "no valid Developer ID Installer"),
                (["--sign"], HASHES, {**both, "YOUMO_APP_IDENTITY": "A" * 40}, "no valid Developer ID Application"),
                (["--sign", "--notarise"], HASHES, both, "YOUMO_NOTARY_PROFILE"),
                (["--notarise"], HASHES, both, "needs --sign"), (["--test", "1000"], HASHES, {}, "1 to 999")]:
            code, out, said = self.package(*args, has=has, **env)
            self.assertNotEqual(code, 0)
            self.assertIn(part, out)
            self.assertFalse((self.tree / "mac/build/package").exists())

    def test_a_program_that_names_the_certificate_as_it_fails(self):
        code, out, _ = self.package("--sign", fails="1", YOUMO_APP_IDENTITY="B" * 40, YOUMO_INSTALLER_IDENTITY="C" * 40)
        self.assertNotEqual(code, 0)
        self.assertIn('Installer: <certificate>"', out)


if __name__ == "__main__":
    unittest.main(argv=[sys.argv[0], *sys.argv[1:]])

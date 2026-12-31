#!/usr/bin/env python3
"""Each check of check-package.py fails on a bad sample, and package.sh signs with what it was given and names nobody:
python3 mac/tools/test_package.py, on a Mac. Nothing is built or installed; no certificate and no account, whose programs
are stubs here."""
import contextlib
import hashlib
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
            may = pathlib.Path(d) / "may.plist"
            may.write_bytes(cp.plistlib.dumps(cp.MICROPHONE))
            self.assertIn("which nothing needs", said(options=("--options", "runtime", "--entitlements", may)))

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
            self.rights(app, info, sign, said)
            self.assertIn("not version 1.3", said(numbers="1.3"))
            (app / "Contents/Info.plist").write_bytes(cp.plistlib.dumps({**info, "CFBundleLocalizations": ["en"]}))
            notices.write_text("")
            sign()
            self.assertIn("languages ['en']", said())
            self.assertIn("no licences", said())
            (app / "Contents/MacOS" / program).write_bytes(b"1")
            self.assertIn("does not verify", said())

    def rights(self, app, info, sign, said):
        may, voice = app.parent / "may.plist", app / "Contents/MacOS" / cp.VOICE
        may.write_bytes(cp.plistlib.dumps(cp.MICROPHONE))
        listens = ("--options", "runtime", "--entitlements", may)
        resign = lambda *how: subprocess.run(["codesign", "--force", "--sign", "-", *how, app], check=True, capture_output=True)
        resign(*listens)
        self.assertIn("may ['com.apple.security.device.audio-input'], not []", said())
        (app / "Contents/Info.plist").write_bytes(cp.plistlib.dumps({**info, "NSMicrophoneUsageDescription": "x"}))
        resign(*listens)
        self.assertIn("has no youmo-voice", said())
        self.program(voice, options=listens)
        resign(*listens)
        self.assertEqual(said(), "")
        self.program(voice)
        resign(*listens)
        self.assertRegex(said(), r"youmo-voice: may \[\], not \['com")
        self.program(voice, options=listens)
        sign()
        self.assertRegex(said(), r"youmo-settings: may \[\], not \['com")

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
  "xcrun notarytool")
    [ "$2" != submit ] || [ -z "$CUT" ] || { echo "  id: 0123abcd-0123-0123-0123-0123456789ab"; exit 1; }
    [ "$2" != submit ] || printf '  id: 0123abcd-0123-0123-0123-0123456789ab\n  status: %%s for %s\n' "${APPLE:-Accepted}"
    [ "$2" != log ] || echo '"message": "The signature of %s is not valid"' ;;
  "xcrun stapler") [ "$2" != staple ] || echo ticket >> "$3" ;;
  "spctl "*) echo "source=${SEEN:-Notarized Developer ID}"; echo "origin=Developer ID Installer: %s" ;;
  "pkgutil "*) grep -q unsigned "$2" || echo "    1. Developer ID Installer: %s" ;;
  "productsign --timestamp") echo "signing with identity \\"Developer ID Installer: %s\\""; [ -z "$FAILS" ] || exit 1; cp "${@:4:1}" "${@:5:1}" ;;
esac
""" % (WHO, WHO, WHO, WHO, WHO)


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
        for name in ["security", "codesign", "productsign", "xcrun", "python3", "spctl", "pkgutil"]:
            at = self.dir / "bin" / name
            at.write_text(STUB)
            at.chmod(0o755)

    def package(self, *args, has=HASHES, fails="", tried="--untried", **env):
        lines = [f'  {i}) {h} "{kind}: {WHO}"' for i, (kind, h) in enumerate(has.items(), 1)]
        (self.dir / "keychain").write_text("\n".join(lines) + "\n")
        (self.dir / "said").write_text("")
        env = {"PATH": f"{self.dir}/bin:{os.environ['PATH']}", "HOME": os.environ["HOME"], "KEYCHAIN": str(self.dir / "keychain"),
               "SAID": str(self.dir / "said"), "FAILS": fails, **env}
        how = [] if "--notarise" in args or tried is None else ["--built", "--test", "3", *tried.split()]
        done = subprocess.run(["mac/tools/package.sh", *how, *args], cwd=self.tree, env=env, capture_output=True, text=True)
        self.assertNotIn("Somebody", done.stdout + done.stderr)
        self.assertNotIn("TEAM123456", done.stdout + done.stderr)
        self.assertNotIn(WHO.split()[1], done.stdout + done.stderr)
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

    def numbers(self, **env):
        done = subprocess.run(["bash", "-c", ". mac/tools/version.sh; echo $YOUMO_SHOWN $YOUMO_NUMBERS ${YOUMO_BUILD#*.}"], cwd=self.tree,
                              env={"PATH": os.environ["PATH"], **env}, capture_output=True, text=True)
        return done.stdout.split() or done.stderr

    def test_a_beta_comes_after_the_tests_and_before_the_release(self):
        release, whole, last = self.numbers()
        self.assertEqual((whole, last), (release + ".1000", "1000"))
        for kind, n, end in [("test", "499", "499"), ("beta", "1", "501"), ("beta", "499", "999")]:
            self.assertEqual(self.numbers(**{kind.upper(): n}), [f"{release}-{kind}.{n}", f"{release}.{end}", end])
        for wrong in [{"TEST": "500"}, {"BETA": "500"}, {"BETA": "01"}, {"BETA": "x"}]:
            self.assertIn("1 to 499", self.numbers(**wrong))
        self.assertIn("not both", self.numbers(TEST="1", BETA="1"))

    def test_a_beta_is_made_as_a_release_is(self):
        shown = self.numbers(BETA="1")[0]
        for name in cp.APPS:
            info = self.tree / "mac/build" / name / "Contents/Info.plist"
            info.write_text(info.read_text().replace(self.version, shown))
        (self.dir / "pack").write_text("1")
        (self.dir / "guest.pw").write_text("1")
        for version in [["--beta", "1"], []]:
            for how, part in [(["--untried"], "VOICE=real"), (["--built", "--untried"], "VOICE=real"),
                              (["--built", "--try", f"{self.dir}/pack"], "signed: --sign")]:
                code, out, said = self.package(*how, *version, tried=None, YOUMO_VM=str(self.dir))
                self.assertNotEqual(code, 0)
                self.assertIn(part, out)
        resources = self.tree / "mac/build/幽默输入法.app/Contents/Resources"
        resources.mkdir()
        (resources / "silero_vad.ort").write_text("1")
        code, out, said = self.package("--built", "--untried", "--beta", "1", tried=None)
        self.assertEqual(code, 0, out)
        self.assertIn(f"youmo-mac-{shown}-arm64-untried.pkg", out)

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

    def test_signed_with_the_two_given_from_the_inside_out(self):
        given = ["--sign", "--app-identity", f"Developer ID Application: {WHO}", "--installer-identity", "C" * 40]
        code, out, said = self.package(*given)
        self.assertEqual(code, 0, out)
        signed = re.findall(r"codesign .*--options runtime --preserve-metadata=entitlements --timestamp --sign B{40} .*/(?:new|scripts)/(.*)", said)
        inside = lambda name: (signed.index(f"{name}/Contents/MacOS/x"), signed.index(name))
        self.assertEqual(len(signed), 5, said)
        self.assertTrue(all(program < app for program, app in map(inside, cp.APPS)), signed)
        self.assertRegex(said, "productsign --timestamp --sign C{40}")
        self.assertNotIn("notarytool", said)

    def test_the_one_tried_goes_to_apple_and_gets_its_ticket(self):
        pkg = self.dir / "one.pkg"
        login = {"YOUMO_NOTARY_PROFILE": "p", "YOUMO_NOTARY_KEYCHAIN": "/k c"}
        pkg.write_text("tried\n")
        code, out, said = self.package("--notarise", str(pkg), **login)
        self.assertEqual(code, 0, out)
        self.assertRegex(said, "(?s)notarytool submit .*/one.pkg --keychain-profile p --keychain /k c --wait\n.*stapler staple.*stapler validate.*spctl .*--type install")
        self.assertNotIn("codesign", said)
        self.assertEqual(pkg.read_text(), "tried\nticket\n")
        self.assertIn(hashlib.sha256(pkg.read_bytes()).hexdigest(), out)
        pkg.write_text("tried\n")
        for env, part in [({"APPLE": "Invalid"}, "The signature of <certificate> is not valid"), ({"SEEN": "Developer ID"}, "source=Developer ID")]:
            code, out, said = self.package("--notarise", str(pkg), **login, **env)
            self.assertNotEqual(code, 0)
            self.assertIn(part, out)
            self.assertEqual((pkg.read_text(), sorted(p.name for p in self.dir.glob("notarise.*"))), ("tried\n", []))
        self.assertNotIn("notarytool log", said)
        code, out, said = self.package("--notarise", str(pkg), **login, CUT="1")
        self.assertNotEqual(code, 0)
        self.assertRegex(out, "no answer of Apple's to 0123abcd")
        self.assertNotIn("did not take it", out)
        code, out, said = self.package("--notarise", str(pkg), "--sign", **login)
        self.assertNotEqual(code, 0)
        self.assertIn("no --sign with it", out)
        untried = self.dir / "one-untried.pkg"
        untried.write_text("x")
        code, out, said = self.package("--notarise", str(untried), **login)
        self.assertNotEqual(code, 0)
        self.assertIn("for nobody else", out)
        for text, env, part in [("tried", {}, "YOUMO_NOTARY_PROFILE"), ("unsigned", login, "Developer ID"), (None, login, "no package")]:
            pkg.write_text(text) if text else pkg.unlink()
            code, out, said = self.package("--notarise", str(pkg), **env)
            self.assertNotEqual(code, 0)
            self.assertIn(part, out)
            self.assertNotIn("notarytool submit", said)

    def test_one_that_fails_the_check_goes_nowhere(self):
        ids = {"YOUMO_APP_IDENTITY": "B" * 40, "YOUMO_INSTALLER_IDENTITY": "C" * 40}
        for args, env in [((), {}), (("--sign",), ids)]:
            code, out, said = self.package(*args, BAD="1", **env)
            self.assertNotEqual(code, 0)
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
                (["--test", "500"], HASHES, {}, "1 to 499"),
                (["--beta", "0"], HASHES, {}, "1 to 499"),
                (["--beta", "1"], HASHES, {}, "not both")]:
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

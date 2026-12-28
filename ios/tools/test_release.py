#!/usr/bin/env python3
"""Each check of release-check.py, version.sh and release.sh fails on a bad sample: python3 ios/tools/test_release.py. No
Xcode build and no account; the samples of a binary are compiled on a Mac alone."""
import contextlib
import datetime
import hashlib
import importlib.util
import io
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zipfile

TOOLS = pathlib.Path(__file__).resolve().parent
REPO = TOOLS.parents[1]
KEYS = "lib/engine-rs/scene/src/skin/files.rs"
spec = importlib.util.spec_from_file_location("release_check", TOOLS / "release-check.py")
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)


def encoded(p):
    return (p[1] | (p[0] & 1) << 255).to_bytes(32, "little")


def sign(seed, message):
    h = hashlib.sha512(seed).digest()
    a = int.from_bytes(h[:32], "little") & (2**254 - 8) | 2**254
    key = encoded(rc.times(a, rc.BASE))
    r = int.from_bytes(hashlib.sha512(h[32:] + message).digest(), "little") % rc.L
    start = encoded(rc.times(r, rc.BASE))
    k = int.from_bytes(hashlib.sha512(start + key + message).digest(), "little") % rc.L
    return start + ((r + k * a) % rc.L).to_bytes(32, "little")


def test_seed():
    import base64
    pem = (REPO / "app/pack-keys/test-ed25519.pem").read_text()
    return base64.b64decode("".join(l for l in pem.splitlines() if not l.startswith("-----")))[-32:]


class Case(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()

    def misses(self, check, *args):
        rc.misses.clear()
        with contextlib.redirect_stdout(io.StringIO()):
            check(*args)
        return list(rc.misses)

    def assertMiss(self, part, check, *args):
        found = self.misses(check, *args)
        self.assertTrue(any(part in m for m in found), f"{part!r} not in {found}")


class PackTest(Case):
    wanted = int(next(l for l in (REPO / "app/packs.properties").read_text().splitlines() if l.startswith("text.version=")).split("=")[1])

    def pack(self, version=None, seed=None, signed=True, files=None, damage=False, method=zipfile.ZIP_STORED):
        files = files or {"engine/pinyin.data": b"words"}
        manifest = json.dumps({"pack": "text", "version": version or self.wanted, "format": 1, "files": [
            {"path": n, "size": len(b), "sha256": hashlib.sha256(b).hexdigest()} for n, b in files.items()]}).encode()
        path = self.dir / "text.youmopack"
        with zipfile.ZipFile(path, "w", method) as z:
            z.writestr("manifest.json", manifest)
            if signed:
                z.writestr("manifest.sig", sign(seed or test_seed(), manifest))
            for n, b in files.items():
                z.writestr(n, b[:-1] + b"?" if damage else b)
        return path

    def test_the_signature(self):
        # RFC 8032, 7.1, test 2
        seed = bytes.fromhex("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb")
        key = bytes.fromhex("3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c")
        signature = bytes.fromhex("92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da"
                                  "085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00")
        self.assertEqual(sign(seed, b"\x72"), signature)
        self.assertTrue(rc.verifies(key, b"\x72", signature))
        self.assertFalse(rc.verifies(key, b"\x73", signature))
        self.assertFalse(rc.verifies(key, b"\x72", signature[:-1] + b"\x01"))

    def test_a_pack_signed_with_the_test_key(self):
        self.assertMiss("not signed with the release key", rc.check_pack, self.pack(), False)
        self.assertEqual(self.misses(rc.check_pack, self.pack(), True), [])
        self.assertMiss("not signed with the release key", rc.check_pack, self.pack(seed=b"x" * 32), True)

    def test_an_unsigned_pack(self):
        self.assertMiss("no manifest and signature first", rc.check_pack, self.pack(signed=False), True)

    def test_a_pack_of_another_version_damaged_or_androids(self):
        self.assertMiss(f"not packs.properties' v{self.wanted}", rc.check_pack, self.pack(version=self.wanted + 1), True)
        self.assertMiss("is damaged", rc.check_pack, self.pack(damage=True), True)
        self.assertMiss("compressed download", rc.check_pack, self.pack(method=zipfile.ZIP_DEFLATED), True)
        more = {"engine/pinyin.data": b"words", "handwriting/chars.txt": b"x"}
        self.assertMiss("not iOS's", rc.check_pack, self.pack(files=more), True)


class AppTest(Case):
    def manifest(self, **reasons):
        return {"NSPrivacyTracking": False, "NSPrivacyAccessedAPITypes": [
            {"NSPrivacyAccessedAPIType": "NSPrivacyAccessedAPICategory" + c, "NSPrivacyAccessedAPITypeReasons": r}
            for c, r in reasons.items()]}

    def test_privacy_manifests(self):
        check = lambda manifest, symbols=(), data=b"": ("K", manifest, symbols, data)
        good = self.manifest(FileTimestamp=["C617.1"], SystemBootTime=["35F9.1"])
        self.assertEqual(self.misses(rc.check_privacy, *check(good, ["_stat"], b"\0systemUptime\0")), [])
        self.assertMiss("FileTimestamp's reasons", rc.check_privacy, *check(self.manifest(FileTimestamp=[]), ["_stat"]))
        self.assertMiss("UserDefaults's reasons", rc.check_privacy, *check(self.manifest(UserDefaults=["C617.1"])))
        for symbol in ["_stat", "_NSURLContentModificationDateKey", "_NSFileSystemFreeSize", "_mach_absolute_time"]:
            self.assertMiss(f"['{symbol}'] without", rc.check_privacy, *check(self.manifest(), [symbol]))
        for method in [b"systemUptime", b"activeInputModes"]:
            self.assertMiss(f"['{method.decode()}'] without", rc.check_privacy, *check(self.manifest(), [], b"\0" + method + b"\0"))
        self.assertMiss("NSPrivacyTracking", rc.check_privacy, *check({}))

    def test_entitlements(self):
        groups = "com.apple.security.application-groups"
        self.assertEqual(self.misses(rc.check_entitlements, "K", {groups: ["g"]}, "g"), [])
        self.assertMiss("App Group", rc.check_entitlements, "K", {}, "g")
        self.assertMiss("get-task-allow", rc.check_entitlements, "K", {groups: ["g"], "get-task-allow": True}, "g")

    def test_the_certificate_and_its_team(self):
        said = "Authority=Apple Distribution: X (T1)\nAuthority=Apple Root CA\nTeamIdentifier=T1\n"
        for team in ["T1", None, ""]:
            self.assertEqual(self.misses(rc.check_signature, "K", said, team), [])
        self.assertMiss("another than the config's", rc.check_signature, "K", said, "T2")
        self.assertMiss("not signed with an Apple Distribution", rc.check_signature, "K", said.replace("Distribution", "Development"), "T1")
        self.assertMiss("for no team", rc.check_signature, "K", "Signature=adhoc\nTeamIdentifier=not set\n", None)
        self.assertNotIn("T1", "".join(self.misses(rc.check_signature, "K", said, "T2")), "the log names no team")

    def test_the_profile(self):
        now = datetime.datetime(2026, 12, 22)
        good = {"ExpirationDate": now + datetime.timedelta(days=1), "TeamIdentifier": ["T1"]}
        self.assertEqual(self.misses(rc.check_profile, "K", good, "T1", now), [])
        for bad, said in [({"ExpirationDate": now}, "has expired"), ({"ProvisionedDevices": ["d"]}, "not the App Store's"),
                          ({"ProvisionsAllDevices": True}, "not the App Store's"), ({"TeamIdentifier": ["T2"]}, "another than the config's"),
                          ({"TeamIdentifier": []}, "of no team")]:
            self.assertMiss(said, rc.check_profile, "K", {**good, **bad}, "T1", now)
        self.assertMiss("has expired", rc.check_profile, "K", {"TeamIdentifier": ["T1"]}, "T1", now)

    @unittest.skipUnless(sys.platform == "darwin", "codesign")
    def test_an_app_signed_for_no_one(self):
        import plistlib
        app = self.dir / "Youmo.app"
        app.mkdir()
        (app / "Info.plist").write_bytes(plistlib.dumps({"CFBundleExecutable": "a", "CFBundleIdentifier": "x.y"}))
        shutil.copy("/usr/bin/true", app / "a")
        subprocess.run(["codesign", "--force", "--sign", "-", app], check=True, capture_output=True)
        found = self.misses(rc.check_signed, app, "T1")
        self.assertFalse(any("does not verify" in m for m in found), found)
        for said in ["Apple Distribution", "for no team", "no provisioning profile"]:
            self.assertTrue(any(said in m for m in found), found)
        (app / "Info.plist").write_bytes(plistlib.dumps({"CFBundleExecutable": "a"}))
        self.assertMiss("does not verify", rc.check_signed, app, "T1")

    def test_no_app_is_a_miss(self):
        self.assertMiss("no app at", rc.check_app, self.dir / "Youmo.app", "1.0.0", "1.0")
        (self.dir / "Youmo.app").mkdir()
        self.assertMiss("no Info.plist in Youmo.app", rc.check_app, self.dir / "Youmo.app", "1.0.0", "1.0")

    def test_the_link_rules_are_a_miss(self):
        keyboard = self.dir / "Youmo.app/PlugIns/YoumoKeyboard.appex"
        keyboard.mkdir(parents=True)
        (keyboard / "clearurls_rules.json").write_text("{}")
        self.assertMiss("ClearURLs' rules", rc.check_app, self.dir / "Youmo.app", "1.0.0", "1.0")

    def test_the_iphone_alone(self):
        import plistlib
        app = self.dir / "Youmo.app"
        app.mkdir()
        for family, missed in (([1, 2], True), (None, True), ([1], False)):
            info = {"ITSAppUsesNonExemptEncryption": False, **({"UIDeviceFamily": family} if family else {})}
            (app / "Info.plist").write_bytes(plistlib.dumps(info))
            found = any("not the iPhone alone" in m for m in self.misses(rc.bundle, app, "1.0.0", "1.0", False))
            self.assertEqual(found, missed, family)

    def test_a_signed_app_names_its_source(self):
        import plistlib
        app = self.dir / "Youmo.app"
        app.mkdir()
        for tag, missed in ((None, True), ("", True), ("ios-v1.0.0-1.1", True), ("ios-v1.0.0-1.0", False)):
            (app / "Info.plist").write_bytes(plistlib.dumps({} if tag is None else {"YoumoSourceTag": tag}))
            found = any("the source it names" in m for m in self.misses(rc.check_app, app, "1.0.0", "1.0", False, True))
            self.assertEqual(found, missed, tag)

    def test_the_hooks_are_types_of_the_app(self):
        source = "".join(p.read_text() for d in ["App", "Keyboard"] for p in (TOOLS.parent / d).glob("*.swift"))
        for name in [h.decode() for names in rc.HOOKS.values() for h in names]:
            self.assertRegex(source, rf"\n(final class|struct) {name}\b")

    @unittest.skipUnless(sys.platform == "darwin", "compiles for iOS")
    def test_binaries(self):
        (self.dir / "a.swift").write_text("""import Foundation
            #if DEBUG
            final class DebugProxy { var n = 0; func more() { n += CommandLine.arguments.count; print(n) } }
            #endif
            @main struct Main { static func main() {
                #if DEBUG
                DebugProxy().more()
                #endif
                print("typed")
            } }""")

        def built(sdk, target, *more):
            out = self.dir / f"{sdk}{len(more)}"
            subprocess.run(["xcrun", "--sdk", sdk, "swiftc", "-O", "-wmo", "-parse-as-library", "-target", target, *more,
                            str(self.dir / "a.swift"), "-o", str(out)], check=True)
            return out
        good = built("iphoneos", "arm64-apple-ios15.0")
        self.assertEqual(self.misses(rc.check_binary, "K", good), [])
        self.assertEqual(self.misses(rc.check_hooks, "YoumoKeyboard", good.read_bytes()), [])
        debug = built("iphoneos", "arm64-apple-ios15.0", "-D", "DEBUG")
        self.assertMiss("test code (DebugProxy)", rc.check_hooks, "YoumoKeyboard", debug.read_bytes())
        simulator = built("iphonesimulator", "arm64-apple-ios15.0-simulator")
        self.assertMiss("built for ['IOSSIMULATOR']", rc.check_binary, "K", simulator)
        self.assertMiss("not arm64 alone", rc.check_binary, "K", built("iphonesimulator", "x86_64-apple-ios15.0-simulator"))


class ScriptCase(Case):
    """release.sh and version.sh in a repository of their own, xcrun a stub that writes down what it is asked."""

    def setUp(self):
        super().setUp()
        self.repo = self.dir / "repo"
        versions = "build-logic/convention/src/main/kotlin/Versions.kt"
        pins = "build-logic/convention/src/main/kotlin/EngineDataPlugin.kt"
        for name in ["ios/tools/release.sh", "ios/tools/version.sh", versions, pins]:
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / name, self.repo / name)
        (self.repo / versions).write_text('const val baseVersionName = "1.2.3"\n')
        (self.repo / ".gitignore").write_text("ios/build/\n")
        self.git("init", "-q")
        self.commit()
        stub = self.dir / "bin/xcrun"
        stub.parent.mkdir()
        stub.write_text(f'#!/bin/bash\necho "$@" >> "{self.dir}/asked"\n')
        stub.chmod(0o755)
        self.key = self.file("key.p8", "a key")
        self.config = self.file("config", f"TEAM_ID=T\nAPI_KEY_ID=K\nAPI_ISSUER_ID=I\nAPI_KEY_PATH={self.key}\n")
        self.ipa = self.repo / "ios/build/release/Youmo.ipa"
        self.ipa.parent.mkdir(parents=True)

    def file(self, name, text):
        (self.dir / name).write_text(text)
        (self.dir / name).chmod(0o600)
        return self.dir / name

    def git(self, *args):
        return subprocess.run(["git", "-C", str(self.repo), "-c", "user.name=t", "-c", "user.email=t@t", *args], check=True,
                              capture_output=True, text=True).stdout.strip()

    def commit(self):
        self.git("add", "-A")
        self.git("commit", "-q", "--allow-empty", "-m", "x")

    def sh(self, script, **env):
        env = {**os.environ, "PATH": f"{self.dir}/bin:{os.environ['PATH']}", "BUILD": "", "VERSION": "", "TEST_PACK": "", **env}
        r = subprocess.run(["bash", "-c", script], cwd=self.repo, env=env, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr

    def assertStops(self, part, script, **env):
        code, said = self.sh(script, **env)
        self.assertNotEqual(code, 0)
        self.assertIn(part, said)
        self.assertFalse((self.dir / "asked").exists(), "nothing asked of Apple")


class ScriptTest(ScriptCase):
    def test_version(self):
        version = '. ios/tools/version.sh; echo "$YOUMO_VERSION $YOUMO_BUILD"'
        self.assertEqual(self.sh(version), (0, "1.2.3 10115.0\n"))
        self.assertEqual(self.sh(version, BUILD="4"), (0, "1.2.3 10115.4\n"))
        self.assertStops("BUILD is a number", version, BUILD="x")
        self.git("tag", "v1.2.3")
        self.assertEqual(self.sh(version)[0], 0)
        self.commit()
        self.git("tag", "v1.2.4")
        self.assertStops("built at v1.2.4 with 1.2.3", version)

    def test_the_pinned_rust_alone(self):
        for name in ["tools/rust.sh", "lib/engine-rs/rust-toolchain.toml"]:
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(REPO / "tools/rust.sh", self.repo / "tools/rust.sh")
        (self.repo / "lib/engine-rs/rust-toolchain.toml").write_text('[toolchain]\nchannel = "1.50.2"\n')

        def toolchain(folder, version):
            for name in ["rustc", "cargo"]:
                tool = self.dir / "rustup/toolchains" / folder / "bin" / name
                tool.parent.mkdir(parents=True, exist_ok=True)
                tool.write_text(f"#!/bin/sh\necho {name} {version}\n")
                tool.chmod(0o755)
        env = {"PATH": "/usr/bin:/bin", "HOME": str(self.dir), "RUSTUP_HOME": str(self.dir / "rustup"), "CARGO": "", "RUSTC": ""}
        script = 'repo=$PWD; . tools/rust.sh; "$CARGO" --version'
        toolchain("stable-mac", "1.49.0")
        self.assertStops("rustup toolchain install 1.50.2", script, **env)
        other = self.dir / "rustup/toolchains/stable-mac/bin/cargo"
        self.assertStops("found: rustc 1.49.0", script, **{**env, "CARGO": str(other)})
        toolchain("1.50.2-mac", "1.50.2")
        code, said = self.sh(script, **env)
        self.assertEqual((code, said.splitlines()[0]), (0, "cargo 1.50.2"))
        self.assertIn("Rust 1.50.2: ", said)

    def test_a_kept_release_stays_until_a_whole_one_takes_its_place(self):
        for name in ["tools/keep-release.sh", "lib/engine-rs/rust-toolchain.toml"]:
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / name, self.repo / name)
        kept = self.dir / "the releases"
        package, library = self.dir / "a.apk", self.dir / "the libs/libyoumo_engine_ffi.so"
        library.parent.mkdir()

        def keep(text, lines, build="7"):
            package.write_text(text)
            library.write_text(lines)
            return self.sh(f'tools/keep-release.sh android 1.2.3 {build} "{package}" "{library.parent}"', YOUMO_RELEASES=str(kept))

        def there():
            return {p.name: (p / "a.apk").read_text() for p in kept.iterdir()}
        whole = "debug_line /youmo/lib/engine-rs/core"
        self.assertEqual(keep("one", whole)[0], 0)
        code, said = keep("two", "stripped")
        self.assertNotEqual(code, 0)
        self.assertIn("SYMBOLS MISSING", said)
        self.assertEqual(there(), {"android-1.2.3-7": "one"})
        self.assertEqual(keep("one", whole)[0], 0)
        self.assertEqual(there(), {"android-1.2.3-7": "one"})
        self.assertIn("ANOTHER PACKAGE", keep("two", whole)[1])
        for text in ["three", "four"]:
            self.assertEqual(keep(text, whole, "7-unsigned")[0], 0)
        self.assertEqual(there(), {"android-1.2.3-7": "two", "android-1.2.3-7.1": "one", "android-1.2.3-7-unsigned": "four"})

    def test_app_refuses_an_engine_of_other_sources(self):
        script = (REPO / "ios/tools/build.sh").read_text()
        functions = script[script.index("engine_sources() {"):script.index("\nrust() {")]
        source = self.repo / "lib/engine-rs/core/src/lib.rs"
        source.parent.mkdir(parents=True)
        source.write_text("one")
        fresh = f"repo=$PWD OUT=$PWD/ios/build\n{functions}\nfresh_engine && echo taken"
        self.assertStops("no engine library", fresh)
        (self.repo / "ios/build/YoumoEngine.xcframework").mkdir()
        self.assertStops("of other sources", fresh)
        self.assertEqual(self.sh(f"repo=$PWD\n{functions}\nengine_sources > ios/build/engine-sources")[0], 0)
        self.assertEqual(self.sh(fresh), (0, "taken\n"))
        self.commit()
        self.assertEqual(self.sh(fresh), (0, "taken\n"), "committed as it was")
        source.write_text("two")
        self.assertStops("of other sources", fresh)
        self.assertIn("OLD_ENGINE: ", self.sh(fresh, OLD_ENGINE="1")[1])
        source.write_text("one")
        (source.parent / "new.rs").write_text("")
        self.assertStops("of other sources", fresh)

    def test_sign_wants_the_sources_tag(self):
        tag = '. ios/tools/version.sh; echo "[$YOUMO_SOURCE_TAG]"'
        sign = f"ios/tools/release.sh sign {self.config}"
        self.git("tag", "v1.2.3")
        self.assertEqual(self.sh(tag), (0, "[]\n"))
        self.assertStops("HEAD is not tagged ios-v1.2.3-10115.0: this would be 1.2.3 (10115.0)", sign)
        self.git("tag", "ios-v1.2.3-10115.0")
        self.assertEqual(self.sh(tag), (0, "[ios-v1.2.3-10115.0]\n"))
        self.assertStops("HEAD is not tagged ios-v1.2.3-10115.1", sign, BUILD="1")
        self.commit()
        self.assertStops("HEAD is not tagged ios-v1.2.3-10115.0", sign)

    def test_key_files_open_to_others(self):
        upload = f"ios/tools/release.sh upload {self.config}"
        for file, said in [(self.config, "the config is open to others"), (self.key, "the key API_KEY_PATH names is open to others")]:
            for mode in [0o644, 0o640, 0o620]:
                file.chmod(mode)
                self.assertStops(said, upload)
            file.chmod(0o600)
        inside = self.repo / "ios/build/config"
        shutil.copy(self.config, inside)
        self.assertStops("the config is in the repo", f"ios/tools/release.sh upload {inside}")

    def test_upload_takes_the_ipa_signed_here_alone(self):
        upload = f"ios/tools/release.sh upload {self.config}"
        self.assertStops("no .ipa that passed", upload)
        self.ipa.write_text("signed")
        # sign failed at Apple's validation: no note
        self.assertStops("no .ipa that passed", upload)
        note = self.ipa.with_suffix(".ipa.signed")
        note.write_text(f"{self.git('rev-parse', 'HEAD')} {hashlib.sha256(b'signed').hexdigest()} ios-v1.2.3-10115.0\n")
        self.ipa.write_text("another")
        self.assertStops("not the .ipa signed at this commit", upload)
        self.ipa.write_text("signed")
        self.assertStops("not the .ipa signed at this commit as ios-v1.2.3-10115.1", upload, BUILD="1")
        self.commit()
        self.assertStops("not the .ipa signed at this commit", upload)
        self.git("reset", "-q", "--soft", "HEAD~1")
        self.assertStops("a test pack is never shipped", upload, TEST_PACK="1")
        origin, tag = self.dir / "origin.git", "ios-v1.2.3-10115.0"
        subprocess.run(["git", "init", "-q", "--bare", str(origin)], check=True)
        self.git("remote", "add", "origin", str(origin))
        self.git("tag", "-a", tag, "-m", "x")
        self.assertStops(f"{tag} is not on origin", upload)
        self.git("push", "-q", "origin", tag)
        self.assertEqual(self.sh(upload)[0], 0)
        self.assertIn("altool --upload-package", (self.dir / "asked").read_text())


class SignTest(ScriptCase):
    """sign with everything it calls a stub: Gradle, Xcode, codesign, the checks, and a `security` whose search list and
    keychains are files of the test's. FAIL names the subcommand that fails."""

    def setUp(self):
        super().setUp()
        self.file("distribution.cer", "c")
        self.file("distribution.key", "k")
        self.tag = "ios-v1.2.3-10115.0"
        for name, text in [("ios/tools/build.sh", "mkdir -p ios/build/engine; touch ios/build/engine/charlevels.data ios/build/engine/opencc-s2tw.data"),
                           ("tools/rust.sh", "CARGO=cargo"), ("tools/keep-release.sh", f'echo "$@" >> "{self.dir}/kept"'),
                           ("ios/tools/release-check.py", None), ("app/packs.properties", "text.version=1"),
                           ("ios/App/Youmo.entitlements", "$(YOUMO_APP_GROUP)"),
                           ("ios/Keyboard/YoumoKeyboard.entitlements", "$(YOUMO_APP_GROUP)")]:
            path = self.repo / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("print('checked')\n" if text is None else f"#!/bin/bash\n{text}\n" if name.endswith(".sh") else text + "\n")
            path.chmod(0o755)
        for name in ["tools/check-sealed.sh", KEYS]:
            (self.repo / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(REPO / name, self.repo / name)
        (self.repo / ".gitignore").write_text("build/\n")
        self.commit()
        self.git("tag", self.tag)
        packs = self.repo / "app/build/packs"
        packs.mkdir(parents=True)
        (packs / "youmo-text-ios-v1.youmopack").write_text("p")
        (packs / "youmo-text-ios-v1.json").write_text('{"releaseKey": true}')
        self.list = self.file("list", "")
        self.login = f"{self.dir}/log in.keychain-db"
        self.lists(self.login)
        with zipfile.ZipFile(self.dir / "made.ipa", "w") as z:
            z.writestr("Payload/Youmo.app/Youmo", "code")
        for name, script in {
            "codesign": "true", "gradle": '[ -z "${DURING:-}" ] || eval "$DURING"', "xcrun": f'echo "$@" >> "{self.dir}/asked"',
            "xcodebuild": """if [ "$1" = -version ]; then echo Xcode; elif [ "$1" = archive ]; then
                app=ios/build/release/Youmo.xcarchive/Products/Applications/Youmo.app
                mkdir -p $app/PlugIns/YoumoKeyboard.appex
                printf "code ${KEY:-}" > $app/PlugIns/YoumoKeyboard.appex/YoumoKeyboard
                for d in $app $app/PlugIns/YoumoKeyboard.appex; do plutil -create xml1 $d/Info.plist; plutil -insert YoumoAppGroup -string g $d/Info.plist; done
              else cp "$T/made.ipa" ios/build/release/Youmo.ipa; echo "$@" > "$T/export"; fi""",
            # what release.sh and the stub above ask of it, for a Linux without one
            "plutil": """exec python3 - "$@" <<'PY'
import plistlib, sys
verb, a = sys.argv[1], sys.argv[2:]
if verb == "-create":
    kept = {}
elif verb == "-insert":
    kept = plistlib.load(open(a[3], "rb"))
    kept[a[0]] = {"-string": str, "-bool": lambda v: v == "YES"}[a[1]](a[2])
elif verb == "-extract" and a[1] == "raw":
    print(plistlib.load(open(a[2], "rb"))[a[0]])
    sys.exit()
else:
    sys.exit(f"plutil {verb}: not in the stub")
plistlib.dump(kept, open(a[-1], "wb"))
PY""",
            "security": """cmd=$1; what=$cmd
              if [ $cmd = list-keychains ] && [ "${4:-}" = -s ]; then what=restore; [ -z "$(ls "$T"/keys 2>/dev/null)" ] || what=add; fi
              echo "$what" >> "$T/calls"
              if [ "${FAIL:-}" = "$what" ]; then exit 1; fi
              case $what in
                list-keychains) [ -n "${EMPTY:-}" ] || sed 's/.*/    "&"/' "$T/list" ;;
                restore|add) shift 4; : > "$T/list"; for k in "$@"; do echo "$k" >> "$T/list"; done ;;
                create-keychain) echo key > "$4"; mkdir -p "$T/keys"; echo "$4" > "$T/keys/made" ;;
                delete-keychain) rm -f "$2" "$T/keys/made" ;;
                find-identity) echo "1) Apple Distribution" ;;
              esac"""}.items():
            path = self.dir / "bin" / name
            path.write_text(f'#!/bin/bash\nT="{self.dir}"\n{script}\n')
            path.chmod(0o755)
        (self.dir / "tmp").mkdir()

    def lists(self, *names):
        self.list.write_text("".join(n + "\n" for n in names))

    def sign(self, **env):
        return self.sh(f"ios/tools/release.sh sign {self.config}", GRADLE="gradle", TMPDIR=f"{self.dir}/tmp", **env)

    def assertCleared(self):
        self.assertEqual(self.list.read_text(), self.login + "\n")
        self.assertEqual([str(p) for p in (self.dir / "tmp").rglob("*.keychain-db")], [], "the key left on disk")

    def note(self):
        return self.ipa.with_suffix(".ipa.signed")

    def test_signed_and_put_back(self):
        code, said = self.sign()
        self.assertEqual(code, 0, said)
        self.assertCleared()
        self.assertEqual(self.note().read_text(), f"{self.git('rev-parse', 'HEAD')} {hashlib.sha256((self.dir / 'made.ipa').read_bytes()).hexdigest()} {self.tag}\n")
        self.assertEqual((self.dir / "kept").read_text(), f"ios 1.2.3 10115.0 {self.ipa} {self.ipa.parent}/Youmo.xcarchive/dSYMs\n")
        self.assertNotIn("authentication", (self.dir / "export").read_text(), "nothing asked of Apple")
        self.assertIn("add", (self.dir / "calls").read_text().split())

    def test_the_key_of_sogous_skins_is_not_signed(self):
        key = re.search(r'SOGOU_KEY: &str = "(\w+)"', (REPO / KEYS).read_text())[1]
        code, said = self.sign(KEY=key)
        self.assertEqual(code, 1, said)
        self.assertIn("Sogou's SOGOU_KEY is in", said)
        self.assertFalse(self.note().exists())
        self.assertCleared()

    # M1: a list that cannot be read was put back empty, the login keychain gone from it
    def test_a_search_list_that_cannot_be_read(self):
        for env in [{"FAIL": "list-keychains"}, {"EMPTY": "1"}]:
            (self.dir / "calls").unlink(missing_ok=True)
            code, said = self.sign(**env)
            self.assertNotEqual(code, 0)
            self.assertIn("the keychain search list cannot be read", said)
            self.assertCleared()
            self.assertEqual((self.dir / "calls").read_text().split(), ["list-keychains"])
            self.assertFalse(self.note().exists())

    # M2: the trap ended at the list that could not be put back, before the keychain with the key was deleted
    def test_a_search_list_that_cannot_be_put_back(self):
        code, said = self.sign(FAIL="restore")
        self.assertEqual([str(p) for p in (self.dir / "tmp").rglob("*.keychain-db")], [], "the key left on disk")
        self.assertIn(f"was not put back; it was: {self.login}", said)

    def test_each_step_that_fails(self):
        for step in ["create-keychain", "unlock-keychain", "import", "set-key-partition-list", "add", "find-identity", "delete-keychain"]:
            with self.subTest(step):
                (self.dir / "calls").unlink(missing_ok=True)
                code, said = self.sign(FAIL=step)
                self.assertIn(step, (self.dir / "calls").read_text().split(), said)
                self.assertEqual(code == 0, step == "delete-keychain", said)
                self.assertCleared()
                shutil.rmtree(self.dir / "keys", ignore_errors=True)

    def test_a_keychain_a_killed_run_left(self):
        left = self.dir / "tmp/tmp.x/youmo-ios.keychain-db"
        left.parent.mkdir()
        left.write_text("key")
        self.lists(str(left), self.login)
        code, said = self.sign()
        self.assertEqual(code, 0, said)
        self.assertCleared()
        self.assertFalse(left.parent.exists())

    def test_the_source_changed_during_the_build(self):
        for during in ["echo x > new", "echo x >> app/packs.properties", "git -c user.name=t -c user.email=t@t commit -q --allow-empty -m x"]:
            code, said = self.sign(DURING=during)
            self.assertNotEqual(code, 0, during)
            self.assertIn("the source changed during the build", said)
            self.assertFalse(self.note().exists())
            self.git("reset", "-q", "--hard", self.tag)
            self.git("clean", "-qf")


if __name__ == "__main__":
    unittest.main()

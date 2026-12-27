#!/usr/bin/env python3
"""Each check of release-check.sh and each refusal of release.sh before it builds, on a bad sample: python3
harmony/tools/test_release.py. The HAPs are made here and llvm-readelf is a stub: no DevEco Studio, signing or network."""
import hashlib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import tempfile
import unittest
import zipfile

HARMONY = pathlib.Path(__file__).resolve().parents[1]
REPO = HARMONY.parent
VERSIONS = "build-logic/convention/src/main/kotlin/Versions.kt"
LIBRARIES = [f"libs/arm64-v8a/libyoumo_{n}.so" for n in ["ohos", "voice", "ink"]]
PAGES = "resources/base/profile/main_pages.json"
KEYS = "lib/engine-rs/scene/src/skin/files.rs"
PACK = "resources/rawfile/text.youmopack"
# the iPhone's, for its Ed25519 signer
spec = importlib.util.spec_from_file_location("ios_test_release", REPO / "ios/tools/test_release.py")
ios = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ios)
# llvm-readelf -SW of a library that is the text given: a table, unless it is none
READELF = """#!/bin/sh
grep -q '^no elf' "$2" && { echo "not an object file" >&2; exit 1; }
grep -q '^empty' "$2" && exit 0
echo "  [ 1] .text PROGBITS"
sed 's/^\\(\\..*\\)/  [ 2] \\1 PROGBITS/' "$2"
"""


class Case(unittest.TestCase):
    """A repository of the scripts alone at 1.2.3, upload 4."""

    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.dir = pathlib.Path(d.name).resolve()
        self.repo, self.home = self.dir / "repo", self.dir / "home"
        self.home.mkdir()
        for name in ["release-check.sh", "release.sh", "version.sh", "pack-check.py", "build-hap.sh"]:
            self.write(self.repo / "harmony/tools" / name, (HARMONY / "tools" / name).read_text(), 0o755)
        for name in ["tools/check-sealed.sh", KEYS]:
            self.write(self.repo / name, (REPO / name).read_text(), 0o755)
        self.write(self.repo / VERSIONS, 'const val baseVersionName = "1.2.3"\n')
        self.write(self.repo / "harmony/AppScope/app.json5",
                   '{"app": {"bundleName": "a.b",\n "versionCode": 101154,\n "versionName": "1.2.3"}}\n')
        # its release key is the committed test key
        self.write(self.repo / "ios/tools/release-check.py", (REPO / "ios/tools/release-check.py").read_text())
        self.write(self.repo / "app/pack-keys/release.pub", (REPO / "app/pack-keys/test.pub").read_text())
        self.write(self.repo / "app/packs.properties", "text.version=4\n")
        self.write(self.dir / "deveco/sdk/default/openharmony/native/llvm/bin/llvm-readelf", READELF, 0o755)

    def write(self, path, text, mode=0o644):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        path.chmod(mode)
        return path

    def run_tool(self, name, *args):
        env = {**os.environ, "HOME": str(self.home), "DEVECO": str(self.dir / "deveco"), "GIT_CONFIG_NOSYSTEM": "1"}
        r = subprocess.run(["sh", str(self.repo / "harmony/tools" / name), *map(str, args)], env=env, capture_output=True, text=True)
        return r.returncode, r.stdout + r.stderr


class CheckTest(Case):
    def hap(self, name="entry.hap", without=(), app=None, **files):
        module = {"app": {"versionName": "1.2.3", "versionCode": 101154, "buildMode": "release", "debug": False, **(app or {})}}
        whole = {"module.json": json.dumps(module), PAGES: '{"src": ["pages/Index"]}', **{n: ".dynsym" for n in LIBRARIES},
                 **files.get("files", {})}
        path = self.dir / name
        with zipfile.ZipFile(path, "w") as z:
            for n, text in whole.items():
                if n not in without:
                    z.writestr(n, "\x7fELF\n" + text if n.endswith(".so") else text)
        return path

    def pack(self, version=4, seed=None, handwriting=True, damage=False):
        files = {"engine/pinyin.data": b"words", **({"handwriting/m.ort": b"ink"} if handwriting else {})}
        manifest = json.dumps({"pack": "text", "version": version, "format": 1, "files": [
            {"path": n, "size": len(b), "sha256": hashlib.sha256(b).hexdigest()} for n, b in files.items()]}).encode()
        path = self.dir / "text.youmopack"
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("manifest.json", manifest)
            z.writestr("manifest.sig", ios.sign(seed or ios.test_seed(), manifest))
            for n, b in files.items():
                z.writestr(n, b[:-1] + b"?" if damage else b)
        return path

    def hsp(self, name="textpack.hsp", pack=None, without=(), app=None, module=None, compressed=zipfile.ZIP_STORED):
        about = {"app": {"versionName": "1.2.3", "versionCode": 101154, "buildMode": "release", "debug": False, **(app or {})},
                 "module": {"name": "textpack", "type": "shared", "deliveryWithInstall": True, **(module or {})}}
        path = self.dir / name
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("module.json", json.dumps(about))
            if PACK not in without:
                z.write(pack or self.pack(), PACK, compressed)
        return path

    def app(self, *haps, **files):
        path = self.dir / "youmo.app"
        with zipfile.ZipFile(path, "w") as z:
            for h in haps:
                z.write(h, h.name)
            for n, text in files.items():
                z.writestr(n, text)
        return path

    def assertPasses(self, file):
        code, said = self.run_tool("release-check.sh", file)
        self.assertEqual(code, 0, said)

    def assertMiss(self, part, file, misses=1):
        code, said = self.run_tool("release-check.sh", file)
        self.assertEqual(code, 1, said)
        self.assertIn(part, said)
        self.assertIn(f"{misses} not as a release has it", said)

    def test_a_release_passes(self):
        self.assertPasses(self.hap())
        self.assertPasses(self.hsp())
        self.assertPasses(self.app(self.hap(), self.hsp()))

    def test_the_version_and_a_release_build(self):
        self.assertMiss("it is 1.2.2 101154 release , not 1.2.3 101154 release", self.hap(app={"versionName": "1.2.2"}))
        self.assertMiss("it is 1.2.3 101155 release , not", self.hap(app={"versionCode": 101155}))
        self.assertMiss("it is 1.2.3 101154 debug , not", self.hap(app={"buildMode": "debug"}))
        self.assertMiss("it is 1.2.3 101154 release debug, not", self.hap(app={"debug": True}))

    def test_no_tests_pages_packs_or_recording(self):
        self.assertMiss("lists uat.py's pages", self.hap(files={PAGES: '{"src": ["pages/Index", "pages/UatFields"]}'}))
        self.assertMiss("no page list in it", self.hap(without=[PAGES]))
        for f in ["text.youmopack", "voice/pack.youmopack", "voice/clip.wav"]:
            self.assertMiss(f"{f} is in it", self.hap(files={f"resources/rawfile/{f}": "x"}))
        self.write(self.repo / "harmony/entry/build/default/generated/BuildProfile.ets", "export const UAT = true;\n")
        self.assertMiss("BuildProfile.UAT is true", self.hap())

    def test_the_libraries_there_and_stripped(self):
        for f in LIBRARIES:
            name = pathlib.Path(f).name
            self.assertMiss(f"{name} is not in it", self.hap(without=[f]))
            self.assertMiss(f"{name} is not stripped", self.hap(files={f: ".symtab"}))
            self.assertMiss(f"{name} is not stripped", self.hap(files={f: ".debug_info"}))
        # one the build pulls in is held to it too
        self.assertMiss("libc++_shared.so is not stripped", self.hap(files={"libs/arm64-v8a/libc++_shared.so": ".symtab"}))

    def test_a_library_that_tells_no_sections(self):
        self.assertMiss("llvm-readelf tells no sections: not an object file", self.hap(files={LIBRARIES[0]: "no elf"}))
        self.assertMiss("llvm-readelf tells no sections", self.hap(files={LIBRARIES[0]: "empty"}))
        (self.dir / "deveco/sdk/default/openharmony/native/llvm/bin/llvm-readelf").unlink()
        self.assertMiss("llvm-readelf tells no sections", self.hap(), misses=3)

    def test_no_key_of_sogous_skins(self):
        key = re.search(r'SOGOU_KEY: &str = "(\w+)"', (REPO / KEYS).read_text())[1]
        with_key = self.hap(files={LIBRARIES[0]: f".dynsym {key}"})
        self.assertMiss("Sogou's SOGOU_KEY is in", with_key)
        self.assertMiss("Sogou's SOGOU_KEY is in", self.app(with_key, self.hsp()))

    def test_no_path_of_this_machine(self):
        self.assertMiss(f"ets/modules.abc names {self.home}/ 2 times",
                        self.hap(files={"ets/modules.abc": f"\0{self.home}/a\0{self.home}/b"}))
        self.assertMiss(f"pack.info names {self.home}/ 1 times", self.app(self.hap(), self.hsp(), **{"pack.info": f"{self.home}/a"}))

    def test_an_apps_haps_are_each_checked(self):
        self.assertMiss("no HAP in it", self.app(self.hsp()))
        self.assertMiss("youmo.app: other.hap: it is 1.2.3 101154 debug",
                        self.app(self.hap(), self.hsp(), self.hap("other.hap", app={"buildMode": "debug"})))
        self.assertMiss("does not unpack", self.write(self.dir / "bad.app", "no zip"))


    def test_the_text_pack_is_installed_with_the_app(self):
        self.assertMiss("0 HSPs in it", self.app(self.hap()))
        self.assertMiss("2 HSPs in it", self.app(self.hap(), self.hsp(), self.hsp("more.hsp")))
        self.assertMiss("no text pack in it", self.hsp(without=[PACK]))
        self.assertMiss("it is textpack shared False, not", self.hsp(module={"deliveryWithInstall": False}))
        self.assertMiss("it is 1.2.3 101153 release , not", self.hsp(app={"versionCode": 101153}))
        self.assertMiss("not signed with the release key", self.hsp(pack=self.pack(seed=b"x" * 32)))
        self.assertMiss("the pack is v3, not packs.properties' v4", self.hsp(pack=self.pack(version=3)))
        self.assertMiss("is damaged", self.hsp(pack=self.pack(damage=True)), misses=2)
        self.assertMiss("without handwriting", self.hsp(pack=self.pack(handwriting=False)))
        self.assertMiss("does not read", self.hsp(pack=self.write(self.dir / "cut", "no zip")))
        self.assertMiss("the text pack is compressed", self.hsp(compressed=zipfile.ZIP_DEFLATED))
        # killed, as for want of memory
        self.write(self.repo / "harmony/tools/pack-check.py", "#!/bin/sh\nkill -9 $$\n", 0o755)
        self.assertMiss("pack-check.py did not end", self.hsp())

    def test_a_release_is_not_built_without_its_pack(self):
        def build(**env):
            r = subprocess.run(["sh", str(self.repo / "harmony/tools/build-hap.sh")], capture_output=True, text=True,
                               env={**os.environ, "HOME": str(self.home), "BUILD_MODE": "release", "TEXT_PACK": "", **env})
            return r.returncode, r.stdout + r.stderr
        code, said = build()
        self.assertEqual(code, 1, said)
        self.assertIn("a release carries its text pack", said)
        code, said = build(TEXT_PACK=str(self.pack(seed=b"x" * 32)))
        self.assertEqual(code, 1, said)
        self.assertIn("not signed with the release key", said)
        code, said = build(TEXT_PACK=str(self.dir / "none"))
        self.assertEqual(code, 1, said)
        self.assertIn("no text pack at", said)
        # named from the caller's directory, copied from another
        for name in ["build-ink.sh", "build-voice.sh", "build-so.sh"]:
            self.write(self.repo / "harmony/tools" / name, "exit 0\n", 0o755)
        pack = self.pack()
        code, said = build(TEXT_PACK=os.path.relpath(pack))
        self.assertEqual((self.repo / "harmony/textpack/src/main" / PACK).read_bytes(), pack.read_bytes(), said)


class SignTest(Case):
    """release.sh sign up to its build, which is a stub here that says it was reached."""

    def setUp(self):
        super().setUp()
        self.write(self.repo / "tools/rust.sh", 'echo "the build begins"; exit 7\n')
        self.write(self.repo / ".gitignore", "secret/\n")
        self.git("init", "-q")
        self.git("add", "-A")
        self.git("commit", "-qm", "1.2.3")
        self.git("tag", "hm-v1.2.3-101154")
        self.files = {n: self.write(self.dir / "keys" / n, "x\n", m) for n, m in
                      [("KEYSTORE", 0o600), ("PASSWORD_FILE", 0o600), ("CERTIFICATE", 0o644), ("PROFILE", 0o644)]}
        self.config = self.dir / "keys/config"
        self.configure()

    def configure(self, **other):
        lines = {**self.files, "KEY_ALIAS": "k", **other}
        self.write(self.config, "".join(f"{n}={v}\n" for n, v in lines.items() if v), 0o600)

    def git(self, *args):
        subprocess.run(["git", "-C", str(self.repo), "-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", *args],
                       check=True, capture_output=True)

    def assertStops(self, part):
        code, said = self.run_tool("release.sh", "sign", self.config)
        self.assertEqual(code, 1, said)
        self.assertIn(part, said)
        self.assertNotIn("the build begins", said)

    def test_a_tagged_commit_is_built(self):
        code, said = self.run_tool("release.sh", "sign", self.config)
        self.assertEqual((code, said), (7, "the build begins\n"))

    def test_a_commit_and_nothing_beside_it(self):
        self.write(self.repo / "more", "x")
        self.assertStops("uncommitted changes")
        (self.repo / "more").unlink()
        for flag in ["skip-worktree", "assume-unchanged"]:
            self.git("update-index", f"--{flag}", VERSIONS)
            self.assertStops(f"git is told not to look at {VERSIONS}")
            self.git("update-index", f"--no-{flag}", VERSIONS)
        self.git("commit", "-q", "--allow-empty", "-m", "later")
        self.assertStops("HEAD is not tagged hm-v1.2.3-101154")

    def test_the_config_names_all_it_takes(self):
        for name in [*self.files, "KEY_ALIAS"]:
            self.configure(**{name: None})
            self.assertStops(f"{name} is not in the config")
        self.configure(PROFILE=self.dir / "none")
        self.assertStops("PROFILE names no file")
        self.config.unlink()
        self.assertStops("the config names no file")

    def test_the_keys_outside_the_repo(self):
        for name in self.files:
            self.configure(**{name: self.write(self.repo / "secret" / name, "x", 0o600)})
            self.assertStops(f"{name} is in the repo")
        self.configure()
        self.config = pathlib.Path(shutil.copy2(self.config, self.repo / "secret/config"))
        self.assertStops("the config is in the repo")

    def test_the_secret_ones_their_owners_alone(self):
        for name in ["KEYSTORE", "PASSWORD_FILE"]:
            for mode in [0o640, 0o604]:
                self.files[name].chmod(mode)
                self.assertStops(f"{name} is open to others")
            self.files[name].chmod(0o600)
        self.config.chmod(0o644)
        self.assertStops("the config is open to others")


if __name__ == "__main__":
    unittest.main()

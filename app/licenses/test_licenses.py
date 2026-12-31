import json
import pathlib
import re
import tempfile
import unittest

import licenses

# what each of the app's own data files is made from, as a row names it
DATA = {
    "emoji": ["emoji-test.txt 和 CLDR"],
    "chaizi": ["kfcd/chaizi"],
    "auxcode": ["amzxyz/rime_wanxiang"],
    # the text pack's (EngineDataPlugin.AUX_TABLES), in every app but 魔然's; 五笔's are from the 五笔 tables
    "auxtables": ["gaboolic/moqima-tables", "鹤形辅助码表", "虎码首末辅助码表"],
    "charinfo": ["CJKRadicals", "theajack/cnchar", "kfcd/chaizi"],
    "charlevels": ["Unihan", "BYVoid/OpenCC:"],
    "opencc": ["BYVoid/OpenCC:"],
}


class LicensesTest(unittest.TestCase):
    def rows(self, app):
        rows = [c for section in licenses.page(app) for c in section["credits"]]
        names = [c["name"] for c in rows]
        self.assertEqual(len(names), len(set(names)))
        for c in rows:
            self.assertTrue(c["licence"] and len(c["text"]) > 200, c["name"])
            self.assertTrue(c["url"].startswith("https://"), c["name"])
            self.assertNotIn("<copyright holders>", c["text"], c["name"])
        return {c["name"]: c for c in rows}

    def assertNamed(self, rows, *wanted):
        for w in wanted:
            self.assertTrue(any(w in name for name in rows), w)

    def test_harmony(self):
        rows = self.rows("ohos")
        script = licenses.read(licenses.REPO / "harmony/tools/build-hap.sh")
        # a KeyError is a data file the HAP has got since: name its sources in DATA and credit them
        for d in re.search(r"for d in ([a-z ]+); do", script)[1].split():
            self.assertNamed(rows, *DATA[d])
        self.assertNamed(rows, *DATA["auxtables"], "rimeinn/rime-moran", "microsoft/onnxruntime:", "onnxruntime third-party notices:", "google/flatbuffers:",
                         "Make Me a Hanzi", "llvm/llvm-project:", "fcitx/libime:", "napi-ohos:", "ed25519-dalek:", "Rust 标准库")
        self.assertIn("app/src/main/res/raw/clearurls_rules.json", script)
        self.assertNamed(rows, "ClearURLs/Rules:")
        self.assertIn("LongYinan", next(c["text"] for n, c in rows.items() if n.startswith("napi-sys-ohos:")))

    def test_android(self):
        rows = self.rows("android")
        self.assertNamed(rows, "uniffi:", "ed25519-dalek:", "rust-lang/rust")
        # its own list: every app's data is in it
        page = licenses.read(licenses.REPO / "app/src/main/java/org/fcitx/fcitx5/android/ui/main/LicensesFragment.kt")
        for c in json.loads(licenses.read(licenses.HERE / "credits.json")):
            if "only" not in c:
                self.assertRegex(page, f'"{re.escape(c["licence"])}[^\\n]*",\\s*"{re.escape(c["url"])}"', c["name"])

    def test_ios(self):
        rows = self.rows("ios")
        self.assertNamed(rows, *DATA["emoji"], *DATA["chaizi"], *DATA["auxcode"], *DATA["auxtables"], "fcitx/libime:", "Sraw/youmo-ime/sentence-models:", "uniffi:", "unicode-segmentation:")
        # stroke input there reads the text pack's stroke orders, cnchar's at first
        self.assertTrue([n for n in rows if "cnchar" in n])
        self.assertFalse([n for n in rows if "onnxruntime" in n])
        # its pack has no handwriting and none of 魔然's codes (AssetPacksPlugin's packTextIosPack)
        self.assertFalse([n for n in rows if "rime-moran" in n])
        self.assertFalse([n for n in rows if "手写识别模型" in n])
        self.assertNotIn("clearurls", licenses.read(licenses.REPO / "ios/project.yml"))
        self.assertNotIn("ClearURLs", "".join(rows))

    def test_windows(self):
        rows = self.rows("windows")
        self.assertNamed(rows, *(w for d in DATA for w in DATA[d]), "tauri:", "webview2-com:", "microsoft/WebView2 loader:", "NSIS:", "Rust 标准库")
        self.assertFalse([n for n in rows if "ClearURLs" in n or "手写识别模型" in n or "onnxruntime" in n])
        released = licenses.read(licenses.REPO / "win/tools/stage-release.sh")
        self.assertEqual(set(re.findall(r"-p (youmo-[a-z-]+)", released)),
                         {p for roots in licenses.APPS["windows-voice"][1].values() for p in roots})
        self.assertEqual(licenses.APPS["windows"][1]["win"], licenses.APPS["windows-voice"][1]["win"])
        # the installer has all of the folder that script fills
        self.assertRegex(released, r'licenses\.py" "windows[^\n]*" "\$dir/licenses\.txt"')
        self.assertRegex(licenses.read(licenses.REPO / "win/setup/installer/youmo.nsi"), r'File /x youmo-setup\.exe [^\n]*"\${FILES}/\*"')

    def test_windows_voice(self):
        rows = self.rows("windows-voice")
        self.assertNamed(rows, "tauri:", "microsoft/WebView2 loader:", "k2-fsa/sherpa-onnx:", "microsoft/onnxruntime:",
                         "onnxruntime third-party notices:", "ggml-org/llama.cpp:", "snakers4/silero-vad:")

    def test_macos(self):
        rows = self.rows("macos")
        self.assertNamed(rows, *(w for d in DATA for w in DATA[d]), "tauri:", "objc2-app-kit:", "uniffi:", "Rust 标准库",
                         "k2-fsa/sherpa-onnx:", "microsoft/onnxruntime:", "onnxruntime third-party notices:", "ggml-org/llama.cpp:")
        self.assertFalse([n for n in rows if "ClearURLs" in n or "手写识别模型" in n or "webview2" in n])

    def test_linux(self):
        rows = self.rows("linux")
        self.assertNamed(rows, *(w for d in DATA for w in DATA[d]), "tauri:", "gtk:", "wayland-client:", "zbus:", "fcitx/fcitx5:", "Rust 标准库")
        self.assertFalse([n for n in rows if "ClearURLs" in n or "手写识别模型" in n or "WebView2" in n])
        made = licenses.read(licenses.REPO / "linux/test/make.sh")
        # but for the one that reads a backup in the tests
        self.assertEqual(set(re.findall(r"-p (youmo-[a-z-]+)", made)) - {"youmo-backup"}, set(licenses.APPS["linux"][1]["linux"]))
        # the engine's data in the packages
        for d in re.search(r"for name in ([a-z ]+); do", licenses.read(licenses.REPO / "linux/test/compile.sh"))[1].split():
            self.assertNamed(rows, *DATA[d])

    def test_a_crate_with_no_licence_text_is_no_page(self):
        with tempfile.TemporaryDirectory() as folder:
            root = pathlib.Path(folder)
            crate = {"name": "bare", "version": "1.0.0", "license": "MIT", "repository": "https://github.com/x/bare",
                     "manifest_path": str(root / "Cargo.toml")}
            with self.assertRaisesRegex(SystemExit, "bare 1.0.0"):
                licenses.crate_text(crate)
            with self.assertRaisesRegex(SystemExit, "bare 1.0.0"):
                licenses.crate_text({**crate, "license": None, "repository": None})
            for name, text in (("LICENSE-MIT", "mit"), ("LICENSE-APACHE", "apache"), ("src/tables/LICENSE-UNICODE", "tables"),
                               ("assets/LICENSE", "a picture")):
                (root / name).parent.mkdir(parents=True, exist_ok=True)
                (root / name).write_text(text)
            self.assertEqual(licenses.crate_text({**crate, "license": "MIT OR Apache-2.0"}), "mit\n\ntables")
            self.assertEqual(licenses.crate_text({**crate, "license": "Apache-2.0 AND MIT"}), "apache\n\nmit\n\ntables")

    def test_a_file_has_each_text_once_under_all_it_is_of(self):
        a, b, c = (licenses.credit(n, "MIT", f"https://{n}", t) for n, t in (("a", "one"), ("b", "two"), ("c", "one")))
        said = licenses.plain([{"title": "Rust", "credits": [a, b, c]}])
        self.assertEqual((said.count("one"), said.count("two")), (1, 1))
        self.assertLess(said.index("https://c"), said.index("one"))
        self.assertLess(said.index("one"), said.index("https://b"))


if __name__ == "__main__":
    unittest.main()

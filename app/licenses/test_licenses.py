import json
import re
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


if __name__ == "__main__":
    unittest.main()

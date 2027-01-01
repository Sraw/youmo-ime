import hashlib, json, os, re, subprocess, sys, tempfile, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_kb as kb

TOOL = os.path.join(os.path.dirname(os.path.abspath(__file__)), "build_kb.py")


class KnowledgeBundle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.bundle, cls.errors, cls.warnings = kb.build("v0.0.0", "abc")
        cls.entities = {e["id"]: e for e in cls.bundle["entities"]}

    def test_it_builds_without_broken_links_or_references(self):
        self.assertEqual([], self.errors)

    def test_the_resident_part_stays_under_its_cap(self):
        self.assertLessEqual(self.bundle["resident_chars"], kb.MAX_RESIDENT)
        self.assertEqual(kb.SCHEMA_VERSION, self.bundle["schema"])

    def test_every_docs_section_is_in_the_index_and_carried_whole(self):
        ids = [s["id"] for s in self.bundle["sections"]]
        self.assertIn("faq.md#用起来", ids)
        self.assertIn("faq.md#用起来｜用起来｜", self.bundle["resident"])
        self.assertIn("切回系统键盘", next(s["text"] for s in self.bundle["sections"] if s["id"] == "faq.md#用起来"))

    def test_a_setting_comes_with_its_menu_path_default_and_sections(self):
        e = next(e for e in self.bundle["entities"] if e["name"] == "候选词注音")
        self.assertTrue(e["path"].startswith("设置 › 通用输入"), e)
        self.assertTrue(e["default"])
        self.assertTrue(e["docs"])

    def test_an_input_methods_own_option_and_a_learning_switch_have_their_defaults(self):
        default = lambda id: self.entities[id]["default"]
        self.assertEqual("开", default("pref:AutoSelect@engine-wubi"))
        self.assertEqual("关", default("pref:Hint@engine-cangjie"))
        self.assertEqual("字母", default("pref:KeyLabels@engine-wubi"))
        self.assertEqual("开", default("pref:KeyLabels@engine-cangjie"))
        self.assertEqual(["开", "开"], [default("pref:learning_use_habits"), default("pref:learning_auto_backup")])

    def test_the_two_finger_rows_have_the_defaults_of_the_setting_they_share(self):
        self.assertEqual(["开", "无", "打开 ⋯ 面板", "切换笔画/声调筛选", "切换笔画/声调筛选"],
                         [self.entities[f"pref:two_finger_{row}_row"]["default"] for row in ("on", "up", "down", "left", "right")])

    def test_every_option_of_an_input_method_and_every_renamed_key_is_the_schemas(self):
        schema = {s["key"]: s for s in json.load(open(kb.SCHEMA, encoding="utf-8"))["settings"]}
        self.assertEqual([], [k for k in kb.SCHEMA_KEYS.values() if k not in schema])
        own = [r[1][5:].split("@") for r in kb.tsv("settings.tsv") if r[1].startswith("pref:") and "@engine-" in r[1]]
        self.assertTrue(own)
        # 我的双拼方案 opens a list, and keeps no setting
        self.assertEqual(["shuangpin_schemes@engine-shuangpin"], [f"{key}@{im}" for key, im in own if not kb.schema_row(schema, key, im)])

    def test_defaults_are_in_the_users_words(self):
        # a raw schema value (Off, Default, pixel#light) or the test machine's reading means nothing to a user
        self.assertIsNone(re.search(r"默认 [A-Za-z]", self.bundle["resident"]))
        self.assertNotIn("本机：", self.bundle["resident"])

    def test_the_theme_maker_form_or_source_is_said_per_attribute(self):
        self.assertIn("「字和图标」页有表单", self.entities["theme:space-content"]["path"])
        self.assertIn("空格上的字", self.entities["theme:space-content"]["aliases"])
        self.assertIn("只能在制作页「源码」里写", self.entities["theme:return-icon-send"]["path"])

    def test_toolbar_buttons_and_input_methods_are_entities(self):
        self.assertEqual("撤销", self.entities["toolbar:undo"]["name"])
        self.assertEqual("输入法", self.entities["page:InputMethodConfig/engine-wubi"]["kind"])

    def test_each_platforms_version_is_carried_but_not_called_a_release(self):
        self.assertIn("android", self.bundle["platform_versions"])
        line = next(l for l in self.bundle["resident"].splitlines() if "版本号" in l)
        self.assertIn("不代表已发布", line)
        for l in self.bundle["resident"].splitlines():
            if re.search(r"iPhone \d", l):
                self.assertIn("不代表已发布", l)

    def test_each_platform_says_from_its_own_code_whether_it_has_an_input_method_or_button(self):
        table = self.bundle["resident"].split("<platforms>")[1].split("</platforms>")[0].splitlines()
        row = lambda name: next(l for l in table if l.startswith(name + "｜")).split("｜")
        self.assertEqual("输入法｜安卓｜鸿蒙｜iPhone", next(l for l in table if l.startswith("输入法｜")))
        # the bot once said iPhone had no strokes because it has no handwriting
        self.assertTrue(all(c.startswith("有") for c in row("笔画")[1:]), row("笔画"))
        self.assertEqual("没有", row("手写")[3])
        self.assertTrue(row("手写")[1].startswith("有"))
        self.assertIn("回车键直接发送（通用输入 › 所有输入法）｜有｜有｜没有", table)
        # computers have it too: counted in, they hid that the iPhone does not
        self.assertIn("句末句号（语音输入 › 写出来的字）｜有｜有｜没有", table)
        self.assertIn("安卓有；鸿蒙有；iPhone有", self.entities["page:InputMethodConfig/engine-stroke"]["summary"])
        self.assertIn("iPhone没有", self.entities["toolbar:handwriting"]["summary"])

    def test_since_is_the_first_release_whose_code_has_it(self):
        self.assertEqual("", kb.first_release([("v0.1.0", None), ("v0.2.0", False)]))
        self.assertEqual("≤0.2.0", kb.first_release([("v0.1.0", None), ("v0.2.0", True)]))
        self.assertEqual("0.3.0", kb.first_release([("v0.2.0", False), ("v0.3.0", True)]))

    def test_a_list_is_read_to_its_closing_bracket(self):
        src = 'let x = 1\nstatic let all: [(String, String)] = [\n  ("a", "笔画"), ("b", "c"),\n]\nlet y = ["手写"]'
        self.assertIn('"笔画"', kb.list_block(src, "static let all"))
        self.assertNotIn("手写", kb.list_block(src, "static let all"))
        self.assertEqual("", kb.list_block(src, "static let none"))

    def test_recent_versions_list_the_chinese_titles_only(self):
        lines = self.bundle["resident"].split("<versions>")[1].split("</versions>")[0].splitlines()[2:]
        self.assertTrue(lines)
        self.assertFalse([l for l in lines if re.search(r"；[A-Za-z][a-z]+ [a-z]", l)], lines)


class Checks(unittest.TestCase):
    def test_gone_references_are_reported(self):
        card = ("主题", "t", {"_where": "x.md:1", "问法": "q", "答": "a", "设置": "no_such_key", "主题": "no-such-attr",
                            "文档": "faq.md#没有这节"})
        ents = [{"id": "pref:a", "docs": ["faq.md#也没有"]}]
        errors = kb.check([card], ents, [{"attr": "fill"}], {"faq.md#用起来"})
        self.assertEqual(4, len(errors), errors)

    def test_broken_docs_links_are_reported(self):
        files = {"a.md": "# A\n[x](b.md#没有)\n[y](#a)\n[z](nope.md)\n[w](https://x.org/a.md)\n"}
        errors = kb.broken_links({**files, "b.md": "# B\n"}, {"a.md#a", "b.md#b"})
        self.assertEqual(2, len(errors), errors)

    def test_a_link_is_read_from_the_docs_directory(self):
        said = lambda target: bool(kb.broken_links({"faq.md": f"[x]({target})\n"}, set()))
        self.assertEqual([], [t for t in ("../PRIVACY.md", "./faq.md", "kb/README.md", "images/" + os.listdir(os.path.join(kb.DOCS, "images"))[0]) if said(t)])
        self.assertEqual([], [t for t in ("guide/faq.md", "PRIVACY.md", "../faq.md", "images/none.png") if not said(t)])

    def test_over_the_cap_fails_the_build(self):
        cap = kb.MAX_RESIDENT
        kb.MAX_RESIDENT = 10
        try:
            self.assertTrue(any("over" in e for e in kb.build("v0.0.0")[1]))
        finally:
            kb.MAX_RESIDENT = cap

    def test_anchors_are_githubs(self):
        self.assertEqual("借手机不用我的输入习惯", kb.slug("借手机：不用我的输入习惯"))
        self.assertEqual("14-键键盘", kb.slug("14 键键盘"))
        self.assertEqual("unicode-输入", kb.slug("Unicode 输入"))

    def test_a_section_summary_is_its_first_sentence_or_its_contents(self):
        self.assertEqual("先这样。", kb.summary({"text": "## T\n\n先**这样**。再那样。"}, []))
        self.assertEqual("含：a、b", kb.summary({"text": "## T\n"}, ["a", "b"]))


class Release(unittest.TestCase):
    def run_tool(self, *args):
        return subprocess.run([sys.executable, TOOL, *args], capture_output=True, text=True)

    def test_only_an_official_release_tag_at_head_makes_a_bundle(self):
        r = self.run_tool("--tag", "v0.8.0-beta1", "--out", os.devnull)
        self.assertNotEqual(0, r.returncode)
        self.assertIn("release", r.stderr)
        r = self.run_tool("--tag", "v999.0.0", "--out", os.devnull)
        self.assertNotEqual(0, r.returncode)
        self.assertIn("not at v999.0.0", r.stderr)

    def test_the_bundle_comes_with_its_sha256(self):
        with tempfile.TemporaryDirectory() as d:
            out = os.path.join(d, "kb.json")
            self.assertEqual(0, self.run_tool("--dev", "--out", out).returncode)
            data = open(out, "rb").read()
            self.assertEqual(f"{hashlib.sha256(data).hexdigest()}  kb.json\n", open(out + ".sha256").read())
            self.assertTrue(json.loads(data)["tag"].startswith("dev-"))


if __name__ == "__main__":
    unittest.main()

import os, sys, unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import build_kb as kb


class KnowledgeBundle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.bundle, cls.errors = kb.build("v0.0.0")

    def test_the_cards_still_name_settings_attributes_and_anchors_that_exist(self):
        self.assertEqual([], self.errors)

    def test_the_knowledge_stays_under_the_hard_cap(self):
        self.assertLessEqual(self.bundle["tokens"], kb.MAX_TOKENS)
        self.assertGreater(self.bundle["cards"], 100)

    def test_the_bundle_carries_the_docs_the_bot_falls_back_to(self):
        names = [f["name"] for f in self.bundle["files"]]
        self.assertIn("faq.md", names)
        self.assertIn("faq.md#用起来", self.bundle["anchors"])

    def test_a_card_setting_comes_with_its_menu_path_and_default(self):
        line = next(l for l in self.bundle["knowledge"].splitlines() if "候选词注音" in l and l.startswith("设置 ›"))
        self.assertIn("通用输入", line)
        self.assertIn("默认", line)

    def test_an_attribute_without_a_form_says_to_write_the_source(self):
        theme = {t["attr"]: t for t in kb.theme_table()}
        self.assertIsNone(theme["return-icon-send"]["maker"])
        self.assertEqual("字和图标", theme["space-content"]["maker"])


class Checks(unittest.TestCase):
    def test_gone_references_are_reported(self):
        card = ("主题", "t", {"_where": "x.md:1", "问法": "q", "答": "a", "设置": "no_such_key", "主题": "no-such-attr",
                            "文档": "faq.md#没有这节"})
        errors = kb.check([card], [{"id": "pref:a", "key": "a"}], [{"attr": "fill"}], ["faq.md#用起来"])
        self.assertEqual(3, len(errors), errors)

    def test_over_the_cap_fails_the_build(self):
        cap = kb.MAX_TOKENS
        kb.MAX_TOKENS = 10
        try:
            self.assertTrue(any("over" in e for e in kb.build("v0.0.0")[1]))
        finally:
            kb.MAX_TOKENS = cap

    def test_anchors_are_githubs(self):
        self.assertEqual("借手机不用我的输入习惯", kb.slug("借手机：不用我的输入习惯"))
        self.assertEqual("14-键键盘", kb.slug("14 键键盘"))
        self.assertEqual("unicode-输入", kb.slug("Unicode 输入"))


if __name__ == "__main__":
    unittest.main()

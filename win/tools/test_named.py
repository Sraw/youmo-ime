import unittest

import named


def program(before="", **said):
    """Only what `said` reads: a version resource's words, two bytes a letter."""
    words = ["VS_VERSION_INFO", *(word for pair in said.items() for word in pair)]
    return before.encode("utf-16-le") + "\0\0".join(words).encode("utf-16-le") + b"\0\0"


WHOLE = {"FileDescription": "幽默输入法 引擎", "ProductName": "幽默输入法", "FileVersion": "1.2.3-beta.1", "ProductVersion": "1.2.3-beta.1"}


class Named(unittest.TestCase):
    def test_a_program_of_the_product_and_version_is_taken(self):
        self.assertTrue(named.named(program(**WHOLE), "1.2.3-beta.1"))

    def test_another_product_or_version_or_none_is_refused(self):
        for key, value in [("ProductName", "幽默输入法 设置"), ("ProductVersion", "1.2.3"), ("FileVersion", "1.2.3"),
                           ("FileDescription", "youmo-engine")]:
            self.assertFalse(named.named(program(**{**WHOLE, key: value}), "1.2.3-beta.1"), key)
        self.assertFalse(named.named(b"MZ", "1.2.3-beta.1"))

    def test_the_keys_a_program_reads_others_versions_by_are_not_its_own(self):
        self.assertTrue(named.named(program("ProductVersion\0version.dll\0", **WHOLE), "1.2.3-beta.1"))


if __name__ == "__main__":
    unittest.main()

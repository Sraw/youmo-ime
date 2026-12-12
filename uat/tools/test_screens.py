"""screens.py without a device: python3 -m unittest test_screens"""
import os
import tempfile
import unittest
from types import SimpleNamespace
from unittest import mock

try:
    from PIL import Image, ImageFont
except ImportError:
    Image = None

import screens


@unittest.skipUnless(Image, "Pillow is not installed")
class SheetTest(unittest.TestCase):
    def setUp(self):
        self.font = ImageFont.load_default()

    def test_the_keyboards_stand_side_by_side_their_bottoms_level(self):
        tall, short = Image.new("RGB", (1080, 2400), "red"), Image.new("RGB", (1080, 1800), "blue")
        sheet = screens.side_by_side([("a", tall), ("b", short)], "x", self.font)
        bottom = sheet.height - screens.GAP - 2
        second = screens.GAP * 2 + screens.WIDTH + 5
        self.assertEqual((255, 0, 0), sheet.getpixel((screens.GAP + 5, bottom)))
        self.assertEqual((0, 0, 255), sheet.getpixel((second, bottom)))
        self.assertEqual((128, 128, 128), sheet.getpixel((second, screens.HEAD + 5)))

    def test_a_platform_without_a_shot_keeps_its_place(self):
        sheet = screens.side_by_side([("a", "none yet"), ("b", Image.new("RGB", (540, 1000), "blue"))], "x", self.font)
        self.assertEqual(screens.GAP + 2 * (screens.WIDTH + screens.GAP), sheet.width)


@unittest.skipUnless(Image, "Pillow is not installed")
class TakeTest(unittest.TestCase):
    def test_a_screen_not_reached_is_counted_and_its_old_shot_goes(self):
        class Dead:
            def __init__(self, a):
                self.d, self.modes, self.ended = None, ["light"], False

            def begin(self, mode, nine):
                raise screens.uat.Blocked("没有键盘")

            def end(self):
                pass

        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(screens, "OUT", tmp), \
                mock.patch.object(screens, "Harmony", Dead), mock.patch("builtins.print"):
            os.makedirs(os.path.join(tmp, "harmony"))
            Image.new("RGB", (5, 5)).save(screens.path("harmony", "letters", "light"))
            self.assertEqual(len(screens.SCREENS), screens.take(SimpleNamespace(platform="harmony", screens=",".join(screens.SCREENS))))
            self.assertEqual("没截到：没有键盘", screens.found("harmony", "letters", "light"))


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""The heaviest theme the app takes, for the memory gate (sim-test.sh): its key images, one of them of the keys held
down, and a dark set of as many in their place, its stickers and tinted raster icons at the app's limit, four large fonts of this Mac's, all drawn. Usage: heavy-theme.py <a built-in .theme> <out .theme>"""
import re
import struct
import sys
import zipfile
import zlib

FONTS = ["/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
         "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc", "/System/Library/Fonts/ヒラギノ丸ゴ ProN W4.ttc"]
# 12 MB, which ThemePrep makes its 4 of: each by its name, px
IMAGES = [(f"i{i}", 360) for i in range(20)] + [("held", 360)]
# each version is held to the limit alone: the keyboard switched over holds the old layers' and the new
DARK = [(f"d{i}", 360) for i in range(20)] + [("dheld", 360)]
STICKERS = [(f"s{i}", 192) for i in range(6)]
ICONS = [(f"n{i}", 128) for i in range(3)]


def png(n, SIDE):
    rows = b"".join(b"\0" + bytes(v for x in range(SIDE) for v in (200 + n, y // 8 + 100, x // 8 + 100, 255)) for y in range(SIDE))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", SIDE, SIDE, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 6)) + chunk(b"IEND", b""))


base = zipfile.ZipFile(sys.argv[1]).read("theme.xml").decode()
xml = re.sub(r' name="[^"]*" variants', ' name="heavy" variants', base, count=1)
xml = re.sub(r"  <sounds>.*</sounds>\n", "", xml, flags=re.S)
fonts = "".join(f'  <font name="f{i}" src="f{i}.ttf"/>\n' for i in range(4))
xml = xml.replace("  <style", fonts + "  <style", 1)
styles = ['<style select="key" font-latin="f0" font-han="f1"/>', '<style select="key.function" font="f2"/>',
          '<style select="key mark, key shortcut" font="f3"/>']
letters = "qwertyuiopasdfghjklzxcvbnm"
styles += [f'<style select="qwerty/{c}" fill="image(i{i}.png, 30 30 30 30)"/>' for i, c in enumerate(letters[:20])]
styles += [f'<style select="qwerty/{c}" sticker="s{i}.png"/>' for i, c in enumerate(letters[20:])]
styles += ['<style select="key:pressed" fill="image(held.png, 30 30 30 30)"/>']
styles += [f'<style select="@dark qwerty/{c}" fill="image(d{i}.png, 30 30 30 30)"/>' for i, c in enumerate(letters[:20])]
styles += ['<style select="@dark key:pressed" fill="image(dheld.png, 30 30 30 30)"/>']
styles = "".join(f"  {s}\n" for s in styles)
xml = re.sub(r"  <icon [^>]*/>\n", "", xml)
xml = xml.replace("</theme>", styles + "".join(f'  <icon name="{n}" src="n{i}.png" tint="true"/>\n'
                                             for i, n in enumerate(["backspace", "shift", "enter"])) + "</theme>")
with zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED, compresslevel=1) as z:
    z.writestr("theme.xml", xml)
    for i, (name, side) in enumerate(IMAGES + DARK + STICKERS + ICONS):
        z.writestr(f"{name}.png", png(i, side))
    for i, f in enumerate(FONTS):
        z.write(f, f"f{i}.ttf")

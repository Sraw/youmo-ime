#!/usr/bin/env python3
"""The tests' themes with key sounds, key effects and a pet (uat MN-62–MN-66): uat/fixtures/theme-sounds-icons with a
magenta ripple on Space and particles on the function keys, W pressed magenta, smaller and sunk, long enough for a screenshot to catch (600 ms, the most a theme gives), and a pet of one
colour a state, in its corner (`fx-corner`), standing above (`fx-above`) or at the bar's end (`fx-bar`); each a directory and a .theme.

    fx-theme.py <fixture dir> <out dir>
"""
import os
import shutil
import struct
import sys
import zipfile
import zlib

STATES = {  # frames, fps, colour
    "idle": (4, 4, (150, 0, 150)), "typing": (2, 2, (230, 0, 0)), "delete": (2, 2, (0, 0, 230)),
    "enter": (2, 2, (0, 190, 0)), "space": (2, 2, (230, 200, 0)), "tap": (2, 2, (0, 200, 200)), "drag": (1, 1, (40, 40, 40)),
}
FRAME = 32
EFFECTS = ('  <style select="key.space:pressed" effect="ripple-image(fx.png, 200%, 600ms)"/>\n'
           '  <style select="key.function:pressed" effect="particles(fx.png, 8, 40dp, 600ms)"/>\n'
           # W pressed: magenta, smaller and sunk, fading out over 600 ms when let go
           '  <style select="qwerty/w" transition="600ms linear"/>\n'
           '  <style select="qwerty/w:pressed" fill="#FF00FF" press-scale="85%" press-sink="4dp"/>\n')


def png(w, h, pixel):
    """RGBA, [pixel](x, y) -> (r, g, b, a)"""
    rows = b"".join(b"\0" + b"".join(bytes(pixel(x, y)) for x in range(w)) for y in range(h))
    chunk = lambda kind, data: struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))


def circle(r, g, b, side):
    c = (side - 1) / 2
    return png(side, side, lambda x, y: (r, g, b, 255) if (x - c) ** 2 + (y - c) ** 2 <= c * c else (0, 0, 0, 0))


def sheet(frames, colour):
    # a square inset by 4 px, so its cells are not the whole box; frame i a stripe i px from the top
    def pixel(x, y):
        fx = x % FRAME
        if 4 <= fx < FRAME - 4 and 4 <= y < FRAME - 4:
            return (255, 255, 255, 255) if y == 6 + x // FRAME else (*colour, 255)
        return (0, 0, 0, 0)
    return png(FRAME * frames, FRAME, pixel)


def main(fixture, out):
    with open(os.path.join(fixture, "theme.xml"), encoding="utf-8") as f:
        base = f.read()
    for name, place in (("fx-corner", "keyboard"), ("fx-above", "above"), ("fx-bar", "bar-end")):
        d = os.path.join(out, name)
        shutil.rmtree(d, ignore_errors=True)
        shutil.copytree(fixture, d, ignore=shutil.ignore_patterns("bad", "README.md"))
        rows = "".join(f'\n    <state name="{s}" sheet="pet-{s}.png" frames="{n}" fps="{fps}"/>'
                       for s, (n, fps, _) in STATES.items())
        pet = f'  <pet place="{place}" align="top-end" size="40dp">{rows}\n  </pet>\n'
        # the styles before the icons and sounds, the pet last: the order a theme keeps
        at = base.index("  <icon ")
        xml = (base[:at] + EFFECTS + base[at:]).replace('name="uat-sounds-icons"', f'name="{name}"').replace("</theme>", pet + "</theme>")
        files = {"theme.xml": xml.encode(), "fx.png": circle(255, 0, 255, 64)}
        files.update({f"pet-{s}.png": sheet(n, c) for s, (n, _, c) in STATES.items()})
        for n, b in files.items():
            with open(os.path.join(d, n), "wb") as f:
                f.write(b)
        with zipfile.ZipFile(os.path.join(out, f"{name}.theme"), "w") as z:
            for n in sorted(os.listdir(d)):
                if os.path.isfile(os.path.join(d, n)):
                    z.write(os.path.join(d, n), n)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])

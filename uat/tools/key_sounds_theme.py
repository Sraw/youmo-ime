#!/usr/bin/env python3
"""The test themes with a sound for each key (uat ST-530–ST-534): uat/fixtures/theme-sounds-icons, its <sounds> replaced by
tones made here, a note a letter.

    key_sounds_theme.py <out dir>

uat-key-sounds.theme   26 letters on the 26-key board, a.wav (220 Hz) up to z.wav, a semitone each; the 18 keys and the digits
                       share them; the other letters (another board's) tap.wav; Space, Enter, Backspace of their own
uat-key-sounds-max.theme    all an import takes: 64 files, 7.7 MB decoded
uat-key-sounds-files.theme  65 files: refused
uat-key-sounds-long.theme   44 files, decoded past the limit: refused
"""
import array
import io
import math
import os
import re
import sys
import wave
import zipfile

FIXTURE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "fixtures", "theme-sounds-icons")
LETTERS = "abcdefghijklmnopqrstuvwxyz"
K18 = [f"r{r}c{c}" for r, n in ((1, 7), (2, 6), (3, 5)) for c in range(1, n + 1)]


def tone(hz, ms=350, rate=22050, volume=9000):
    n = rate * ms // 1000
    # struck, then dying away; the last 5 ms to nothing, or it clicks
    data = array.array("h", (int(volume * math.exp(-4 * t / n) * min(1, (n - t) / (rate * 0.005)) * math.sin(2 * math.pi * hz * t / rate))
                             for t in range(n)))
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(data.tobytes())
    return out.getvalue()


def note(i):
    return 220 * 2 ** (i / 12)


def write(out, name, sounds, files):
    with open(os.path.join(FIXTURE, "theme.xml"), encoding="utf-8") as f:
        # the element, not the comment that names it
        xml = re.sub(r"(?m)^  <sounds>.*?</sounds>", lambda _: "  " + sounds, f.read(), flags=re.S)
    xml = xml.replace("uat-sounds-icons", name)
    files = dict(files, **{f: open(os.path.join(FIXTURE, f), "rb").read() for f in set(re.findall(r'src="([^"]+\.svg)"', xml))})
    path = os.path.join(out, name + ".theme")
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("theme.xml", xml)
        for f in sorted(files):
            z.writestr(f, files[f])
    return path


def keys(pairs):
    lines = "".join(f'      <key select="{select}" src="{src}"/>\n' for select, src in pairs)
    return f'    <sound key="keys" src="{pairs[0][1]}">\n{lines}    </sound>\n'


def main(out):
    os.makedirs(out, exist_ok=True)
    files = {f"{c}.wav": tone(note(i)) for i, c in enumerate(LETTERS)}
    files.update({"tap.wav": tone(1800, 30), "space.wav": tone(110), "enter.wav": tone(note(28)), "backspace.wav": tone(150, 120)})
    pairs = [(f"qwerty/{c}", f"{c}.wav") for c in LETTERS] + [(f"k18/{k}", f"{LETTERS[i]}.wav") for i, k in enumerate(K18)]
    pairs += [(f"number/{i}", f"{LETTERS[i]}.wav") for i in range(10)]
    kinds = "".join(f'    <sound key="{k}" src="{f}.wav"/>\n' for k, f in
                    (("letter", "tap"), ("space", "space"), ("enter", "enter"), ("backspace", "backspace")))
    write(out, "uat-key-sounds", f"<sounds>\n{kinds}{keys(pairs)}  </sounds>", files)
    # the longest a file may be: 1 s of 48 kHz in two channels, 192000 bytes decoded; 42 of them are under the 8 MB
    for name, n, long in (("max", 64, 42), ("files", 65, 0), ("long", 44, 44)):
        many = {f"k{i}.wav": stereo(tone(note(i), 1000, 48000)) if i < long else tone(note(i % 40), 50, 8000) for i in range(n)}
        named = [(f"qwerty/{LETTERS[i]}" if i < 26 else f"number/k{i}", f"k{i}.wav") for i in range(n)]
        write(out, f"uat-key-sounds-{name}", f"<sounds>\n{keys(named)}  </sounds>", many)


def stereo(mono):
    """8-bit, or two channels of it would be past a file's 100 KB"""
    with wave.open(io.BytesIO(mono)) as r:
        rate, data = r.getframerate(), array.array("h", r.readframes(r.getnframes()))
    out = io.BytesIO()
    with wave.open(out, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(1)
        w.setframerate(rate)
        w.writeframes(bytes(b for x in data for b in ((x >> 8) + 128,) * 2))
    return out.getvalue()


if __name__ == "__main__":
    main(sys.argv[1])

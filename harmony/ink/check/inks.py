#!/usr/bin/env python3
"""The 480 characters the handwriting models are compared on, one a line: the character, a tab, its strokes as
`x,y,x,y…;…` (specs/rust-engine.md's `~ink`). hw_strokes.py's shapes, each 40 times with more and more jitter."""
import random
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "uat/scripts"))
from hw_strokes import STROKES  # noqa: E402

r = random.Random(3)
for name, strokes in STROKES.items():
    for k in range(40):
        jitter = k * 0.0012
        ink = []
        for s in strokes:
            q = [(x * 900 + r.gauss(0, jitter) * 900, y * 500 + r.gauss(0, jitter) * 500) for x, y in s]
            p = [q[0]]
            for a, b in zip(q, q[1:]):
                p += [(a[0] + (b[0] - a[0]) * i / 8, a[1] + (b[1] - a[1]) * i / 8) for i in range(1, 9)]
            ink.append(",".join(f"{x:.2f},{y:.2f}" for x, y in p))
        print(name[0] + "\t" + ";".join(ink))

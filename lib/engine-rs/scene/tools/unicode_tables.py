#!/usr/bin/env python3
"""Rewrites the scene crate's two Unicode tables from Python's unicodedata, in place: clusters.rs's MARKS (the basic
plane's Mn, Mc, Me) and categories.rs's CATS (the categories LayoutCheck asks). Run with the Python whose
unicodedata.unidata_version the files' headers name (17.0.0 now), then cargo fmt and cargo test:

    python3 lib/engine-rs/scene/tools/unicode_tables.py

A newer Unicode is a change of the engine's answers: update the version in both headers and say so in the commit.
"""
import re
import sys
import unicodedata
from pathlib import Path

SRC = Path(__file__).resolve().parent.parent / "src"

CATS = {
    "Cc": "Control", "Zl": "Control", "Zp": "Control",
    "Cf": "Format",
    "Mn": "Mark", "Me": "Mark",
    "Lu": "Letter", "Ll": "Letter", "Lt": "Letter", "Lm": "Letter", "Lo": "Letter",
    "Nd": "Number", "Nl": "Number", "No": "Number",
}


def ranges(of):
    """Runs of the basic plane's code points with the same non-None value: (first, last, value)."""
    out = []
    for cp in range(0x10000):
        v = of(chr(cp))
        if v is not None and out and out[-1][1] == cp - 1 and out[-1][2] == v:
            out[-1][1] = cp
        elif v is not None:
            out.append([cp, cp, v])
    return out


def replace(file, name, kind, rows):
    path = SRC / file
    text = path.read_text()
    pattern = re.compile(r"const %s: \[%s; \d+\] = \[\n.*?\n\];" % (name, re.escape(kind)), re.S)
    table = "const %s: [%s; %d] = [\n%s\n];" % (name, kind, len(rows), "\n".join(rows))
    new, n = pattern.subn(lambda _: table, text)
    if n != 1:
        sys.exit(f"{file}: no {name} table")
    path.write_text(new)


def main():
    version = unicodedata.unidata_version
    for file in ("clusters.rs", "categories.rs"):
        if f"Unicode {version}" not in (SRC / file).read_text():
            sys.exit(f"{file} names another Unicode than this Python's {version}: update its header first")
    marks = ranges(lambda c: True if unicodedata.category(c) in ("Mn", "Mc", "Me") else None)
    replace("clusters.rs", "MARKS", "(u16, u16)", ["    (0x%04X, 0x%04X)," % (a, b) for a, b, _ in marks])
    cats = ranges(lambda c: CATS.get(unicodedata.category(c)))
    replace("categories.rs", "CATS", "(u16, u16, Cat)", ["    (0x%04X, 0x%04X, Cat::%s)," % (a, b, v) for a, b, v in cats])
    print(f"Unicode {version}: {len(marks)} mark ranges, {len(cats)} category ranges")


if __name__ == "__main__":
    main()

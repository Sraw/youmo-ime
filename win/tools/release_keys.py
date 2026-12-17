#!/usr/bin/env python3
"""Refuses a Windows build that would take a pack signed with the repository's test key, whose private half is public.

release_keys.py <exe or dll>...   exits 1 where one has the test key in it, or the first has no release key: then keys are
not found this way, and it says nothing of the test key either.
"""
import base64
import sys
from pathlib import Path

KEYS = Path(__file__).resolve().parents[2] / "app/pack-keys"


def keys(path: Path) -> list[bytes]:
    lines = (line.split("#")[0].strip() for line in path.read_text(encoding="utf-8").splitlines())
    return [base64.b64decode(line, validate=True) for line in lines if line]


def wrong(files: list[Path]) -> list[str]:
    test, release = keys(KEYS / "test.pub"), keys(KEYS / "release.pub")
    if not test or not release:
        return ["no keys to look for"]
    out = []
    for i, file in enumerate(files):
        there = file.read_bytes()
        if any(k in there for k in test):
            out.append(f"{file.name} takes packs signed with the test key")
        if i == 0 and not any(k in there for k in release):
            out.append(f"{file.name} has no release key")
    return out


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    said = wrong([Path(a) for a in sys.argv[1:]])
    if said:
        sys.exit("\n".join(said))

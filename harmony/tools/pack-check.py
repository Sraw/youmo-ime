#!/usr/bin/env python3
"""The text pack a HarmonyOS release carries, held to what the iPhone's is (ios/tools/release-check.py): whole, signed with the
release key and of app/packs.properties' version: pack-check.py <text.youmopack>. Every miss is said, then exit 1."""
import importlib.util
import pathlib
import sys

REPO = pathlib.Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("release_check", REPO / "ios/tools/release-check.py")
check = importlib.util.module_from_spec(spec)
spec.loader.exec_module(check)

if __name__ == "__main__":
    try:
        check.check_pack(pathlib.Path(sys.argv[1]), False, handwriting=True)
    except (OSError, ValueError, KeyError, check.zipfile.BadZipFile) as e:
        check.need(False, f"the pack does not read: {e}")
    for m in check.misses:
        print(m, file=sys.stderr)
    sys.exit(1 if check.misses else 0)

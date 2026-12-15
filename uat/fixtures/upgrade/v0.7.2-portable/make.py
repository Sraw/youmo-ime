#!/usr/bin/env python3
"""Writes ios-wubi.youmobackup: a backup as iOS and HarmonyOS 0.7.2 wrote it, whose settings have
Wubi/AutoSelect=false and no Wubi/TopOnNext (that key came in 0.7.3). Neither 0.7.2 can be had to make
one (iOS never shipped it, HarmonyOS's is only on AGC), so the entries are written here as their
`youmo-backup` crate does; `youmo-backup dump` reads it back with every check.

  python3 uat/fixtures/upgrade/v0.7.2-portable/make.py
"""
import hashlib
import json
import os
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.join(HERE, "ios-wubi.youmobackup")

entries = [
    ("settings", "settings.json", {"v": 1, "values": {"Wubi/AutoSelect": False}}),
    ("input-methods", "input-methods.json",
     {"v": 1, "enabled": ["pinyin", "en", "engine-wubi"], "offered": ["pinyin", "en", "engine-wubi"]}),
]


def digest(path, data):
    # the crate's per-item digest: sha256 over "path\tlength\tsha256\n"
    line = f"{path}\t{len(data)}\t{hashlib.sha256(data).hexdigest()}\n"
    return hashlib.sha256(line.encode()).hexdigest()


files = [(kind, path, json.dumps(body, ensure_ascii=False, separators=(",", ":")).encode()) for kind, path, body in entries]
manifest = {
    "app": {"build": 1, "platform": "ios", "version": "0.7.2"},
    "created": 7,
    "format": 1,
    "items": [{"digest": digest(path, data), "kind": kind, "path": path, "v": 1} for kind, path, data in files],
    "owns": [],
}
with zipfile.ZipFile(OUT, "w", zipfile.ZIP_STORED) as z:
    for name, data in [("youmo-backup.json", json.dumps(manifest, separators=(",", ":")).encode())] + [(p, d) for _, p, d in files]:
        info = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
        info.create_system = 0
        z.writestr(info, data)
print(OUT)

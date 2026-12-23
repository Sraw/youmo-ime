"""What the sessions with a compositor share: programs started, pictures and logs kept in /out, the outcome of each look."""
import os
import subprocess
import time

import field as f

OUT = os.environ.get("OUT", "/out")
ACTIVE = "[Behavior]\nActiveByDefault=True\n"
os.makedirs(OUT, exist_ok=True)


def start(command, env=None, name=None):
    name = name or os.path.basename(command[0])
    return subprocess.Popen(command, env={**os.environ, **(env or {})}, stdout=open(f"{OUT}/{name}.out", "w"),
                            stderr=open(f"{OUT}/{name}.err", "w"))


def run(*command, env=None, seconds=20):
    return subprocess.run(command, env={**os.environ, **(env or {})}, capture_output=True, text=True,
                          timeout=seconds).stdout.strip()


def said(name):
    path = f"{OUT}/{name}.out"
    return open(path, errors="replace").read().strip() if os.path.exists(path) else ""


def look(what, *seen):
    print(f"{what}:", *seen, flush=True)


def fields(fcitx):
    """fcitx5's own account of its fields: frontend, capabilities, program."""
    return [line.strip() for line in fcitx.control("DebugInfo")[0].splitlines() if "IC [" in line]


def told(fcitx):
    return [c for c in fcitx.calls() if c.startswith(("focus", "reset"))]


def settle(seconds=1.0):
    f.pump(seconds)
    time.sleep(0)

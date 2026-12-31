"""What the sessions with a compositor share: programs started, pictures and logs kept in /out, the outcome of each look."""
import os
import subprocess
import tempfile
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


# what was not as it should be; each script ends by it
wrong = []


def look(what, *seen):
    if "WRONG" in seen:
        wrong.append(what)
    print(f"{what}:", *seen, flush=True)


def holds(what, got, wanted):
    look(what, "ok" if wanted in got else "WRONG", repr(got[:120]))


def fields(fcitx):
    """fcitx5's own account of its fields: frontend, capabilities, program."""
    return [line.strip() for line in fcitx.control("DebugInfo")[0].splitlines() if "IC [" in line]


def told(fcitx):
    return [c for c in fcitx.calls() if c.startswith(("focus", "reset"))]


def settle(seconds=1.0):
    f.pump(seconds)
    time.sleep(0)


def copied():
    """A candidate's report put on this compositor's clipboard, by an engine of its own on a bus of its own; what it said."""
    home = tempfile.mkdtemp(prefix="copies-")
    os.makedirs(f"{home}/youmo/packs")
    for name in os.listdir(f.packs()):
        os.link(f"{f.packs()}/{name}", f"{home}/youmo/packs/{name}")
    env = {"XDG_DATA_HOME": home, "XDG_STATE_HOME": home, "XDG_RUNTIME_DIR": f"{home}/run",
           "WAYLAND_DISPLAY": f"{os.environ['XDG_RUNTIME_DIR']}/{os.environ['WAYLAND_DISPLAY']}"}
    os.makedirs(f"{home}/run", 0o700)
    start(["dbus-run-session", "--", f.ENGINE], env, "copies")
    f.wait(lambda: os.path.exists(f"{home}/run/youmo/typing.sock"), 60)
    keys = "".join(f"{ord(c)} 0 {f._CODES[ord(c)]} {up} 0 {i * 2 + up}\n" for i, c in enumerate("nihao") for up in (0, 1))
    done = subprocess.run(["/tests/direct", f"{home}/run/youmo", f"{home}/youmo"], input=keys + "copy\n", capture_output=True,
                          text=True, timeout=60)
    look("copied", done.stdout.splitlines()[-1:], done.stderr)
    return done.stdout


def pasted(paste):
    """What a program gets of it, `paste` pressing its keys there."""
    zenity = start(["zenity", "--entry", "--text=pasted"], name="pasted")
    settle(4)
    paste()
    f.wait(lambda: zenity.poll() is not None, 5)
    got = said("pasted")
    look("pasted", "ok" if "nihao" in got and "你好" in got else "WRONG", repr(got[:120]))

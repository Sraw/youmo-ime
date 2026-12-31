#!/usr/bin/env python3
"""The packages as a user has them: put in where fcitx5 is, the text pack taken in by their window, typed with, changed
for later ones with fcitx5 running, taken out and put in again. In a container of each system, by
../packaging/packages.sh check; ../extra/packages has first, again (the same programs, a later version) and next (an
engine and an addon that speak anew). By told.sh they are in already."""
import configparser
import glob
import os
import pathlib
import re
import shutil
import subprocess
import sys

import field as f
import headless as h
from headless import NO_SHIFT, SHOWS, case, holds, same, type_on
from screen import OUT, run, settle, start
from settings import Program, told

h.CASES.clear()
HERE = "../extra/packages"
# IBus's where that is
OURS = ("youmo-ime", "youmo-ime-fcitx5") + (("youmo-ime-ibus",) if shutil.which("ibus-daemon") else ())
WEBKIT, GTK = r"webkit2gtk-?4\.1", r"gtk-?3"
# as many Tabs as there are pages at the left, and one
TO_THE_PACK = 11


def said(*command):
    done = subprocess.run(command, capture_output=True, text=True)
    if done.returncode:
        raise RuntimeError(f"{' '.join(command)}: {(done.stdout + done.stderr)[-600:]}")
    return done.stdout


class Debian:
    ends, names = ".deb", OURS

    def install(self, files):
        # refuses what is not all there; an earlier version over a later one is none of its business
        said("dpkg", "-i", *files)

    def remove(self, names):
        said("dpkg", "--purge", *names)

    def files(self, name):
        return said("dpkg", "-L", name).split("\n")

    def needs(self, file):
        return said("dpkg-deb", "-f", file, "Depends", "Recommends", "Pre-Depends")


class Fedora:
    ends, names = ".rpm", OURS

    def install(self, files):
        said("rpm", "-U", "--oldpackage", "--replacepkgs", *files)

    def remove(self, names):
        said("rpm", "-e", *names)

    def files(self, name):
        return said("rpm", "-ql", name).split("\n")

    def needs(self, file):
        return said("rpm", "-qp", "--requires", "--recommends", file)


class Arch:
    ends, names = ".pkg.tar.zst", tuple(f"{name}-bin" for name in OURS)

    def install(self, files):
        said("pacman", "-U", "--noconfirm", *files)

    def remove(self, names):
        said("pacman", "-R", "--noconfirm", *names)

    def files(self, name):
        return ["/" + path for path in said("pacman", "-Qlq", name).replace("\n/", "\n").strip("/").split("\n")]

    def needs(self, file):
        return "\n".join(line for line in said("pacman", "-Qip", file).split("\n") if line.startswith(("Depends", "Optional")))


TOLD = shutil.which("youmo-settings")
# openSUSE too
system = Fedora() if shutil.which("rpm") and not shutil.which("dpkg") else Arch() if shutil.which("pacman") else Debian()


def files(of):
    """Youmo's own, then fcitx5's part and IBus's."""
    all_ = sorted(glob.glob(f"{HERE}/{of}/*{system.ends}"), key=lambda at: ("-fcitx5" in at) + 2 * ("-ibus" in at))
    same(len(all_), 3, of)
    return all_


def put(of):
    system.install(files(of)[:len(OURS)])


def ours():
    """Every file of those that are in."""
    return [at for name in system.names for at in system.files(name) if os.path.isfile(at)]


def first(fc, keys="shishi"):
    """The word that comes first."""
    t = fc.field(SHOWS)
    t.type(keys)
    at = [c[1].split()[0] for c in t.candidates][0]
    t.tap(f.ESCAPE)
    return at


def teach(fc):
    """The third made the first; which it is."""
    before = first(fc)
    t = fc.field(SHOWS)
    for _ in range(3):
        t.type("shishi3")
    after = first(fc)
    holds(after != before, f"{before} still first")
    return after


def types(fc):
    t = fc.field(SHOWS)
    t.type("nihao ")
    return t.text == "你好"


@case()
def nothing_is_missing_and_everything_is_in_its_place(_fc):
    all_ = ours()
    for at in all_:
        kept = os.stat(at)
        holds(at.startswith("/usr/") and (kept.st_uid, kept.st_gid) == (0, 0) and not kept.st_mode & 0o022, (at, kept))
    programs = [at for at in all_ if os.path.basename(at) in ("youmo-engine", "youmo-settings", "youmo.so", "ibus-engine-youmo")]
    same(len(programs), len(OURS) + 1, programs)
    for at in programs:
        holds("not found" not in said("ldd", at), said("ldd", at))
    holds(not [at for at in all_ if "voice" in at], "this version does not listen")
    entry = configparser.ConfigParser(interpolation=None)
    entry.optionxform = str
    entry.read(next(at for at in all_ if at.endswith(".desktop")), "utf-8")
    entry = entry["Desktop Entry"]
    holds(shutil.which(entry["Exec"]), entry["Exec"])
    # the name of its window on Wayland is the program's
    holds(f"/usr/share/applications/{entry['Exec']}.desktop" in all_, all_)
    holds(any(at.endswith(f"/apps/{entry['Icon']}.png") for at in all_), entry["Icon"])
    # its folder is the package's name, which Arch's has more of
    notices = open(next(at for at in all_ if re.search(r"/youmo-ime(-bin)?/copyright$", at)), encoding="utf-8").read()
    holds(all(name in notices for name in ("GNU LESSER GENERAL PUBLIC LICENSE", "tauri:", "zbus:", "Permission is hereby granted")), "the licences")


def screen():
    os.environ.update(DISPLAY=":7", NO_AT_BRIDGE="1")
    if not os.path.exists("/tmp/.X11-unix/X7"):
        # its picture stays in /out
        start(["Xvfb", ":7", "-screen", "0", "1040x760x24", "-fbdir", OUT])
        holds(f.wait(lambda: os.path.exists("/tmp/.X11-unix/X7")), "no screen")


def windows():
    return set(run("xdotool", "search", "--onlyvisible", "--name", ".").split())


def keys(window, *what):
    # no window manager gives it the focus
    run("xdotool", "windowfocus", window)
    settle(0.3)
    run("xdotool", *what)
    settle(0.5)


@case(pack=False)
def the_settings_window_takes_the_text_pack_in_and_nihao_types(fc):
    screen()
    before = windows()
    # the path is not to be typed in Chinese
    program = start(["/usr/bin/youmo-settings"], {**fc.where, "GTK_IM_MODULE": "gtk-im-context-simple"}, "settings")
    try:
        holds(f.wait(lambda: windows() - before, 40), ("no window", program.poll()))
        window = (windows() - before).pop()
        settle(4)
        keys(window, "key", "--delay", "80", *["Tab"] * TO_THE_PACK)
        keys(window, "key", "space")
        holds(f.wait(lambda: windows() - before - {window}, 10), "no dialog")
        dialog = (windows() - before - {window}).pop()
        settle(1)
        # from the first / on it has a place for a path
        keys(dialog, "key", "slash")
        keys(dialog, "key", "ctrl+a")
        keys(dialog, "type", "--delay", "30", f.PACK)
        keys(dialog, "key", "Return")
        holds(f.wait(lambda: os.path.exists(f"{fc.data}/packs/current"), 240), "the pack is not taken in")
        holds(f.wait(lambda: types(fc), 30), "no Chinese")
        same(program.poll(), None, "the window")
    finally:
        program.terminate()
        program.wait(10)
        # an fcitx5 with a screen draws the candidates itself, and tells no field of them
        del os.environ["DISPLAY"]


@case()
def programs_lack_no_module_of_fcitx5s_where_it_is_installed_as_told(fc):
    if not TOLD:
        raise h.NotHere("fcitx5 is the image's")
    now = told({**fc.where, "DISPLAY": ":7", "XDG_SESSION_TYPE": "x11"})
    same([t["args"] for t in now["troubles"] if t["is"] == "modules"], [])


@case()
def nihao_typed_gives_chinese(fc):
    t = fc.field(SHOWS)
    t.type("nihao ")
    same(t.text, "你好")


@case()
def each_framework_is_needed_by_its_own_package_alone(_fc):
    mine, fcitx5s, ibuss = (system.needs(file) for file in files("first"))
    holds("fcitx" not in mine and "ibus" not in mine, mine)
    holds("fcitx5" in fcitx5s and "youmo" in fcitx5s and "ibus" not in fcitx5s, fcitx5s)
    holds("ibus" in ibuss and "youmo" in ibuss and "fcitx" not in ibuss, ibuss)


@case()
def the_docs_commands_name_the_packages_meant_and_no_other(_fc):
    page = open("../extra/packages/linux.md", encoding="utf-8").read()
    own, by_fcitx5, by_ibus = (os.path.basename(at) for at in files("first"))
    rows = {"Debian": ["Debian"], "Fedora": ["Fedora", "openSUSE"], "Arch": ["Arch"]}[type(system).__name__]

    def named(chapter, row):
        line = re.search(rf"^\| {row}.*$", page[page.index(chapter):], re.M)[0]
        return re.findall(r"`sudo ([^`]+)`", line)[-1].split()

    for row in rows:
        for chapter, part in ("### 用 IBus", by_ibus), ("### 用 fcitx5", by_fcitx5):
            globs = " ".join(word for word in named(chapter, row) if "*" in word)
            there = said("bash", "-c", f"cd {HERE}/first && ls -d {globs}").split()
            same(sorted(map(os.path.basename, there)), sorted([own, part]), f"{chapter} {row}")
        same(named("## 卸载", row)[-2:], [system.names[1], system.names[0]], row)


@case()
def the_settings_say_they_need_webkitgtk_and_gtk(_fc):
    mine, fcitx5s, _ = (system.needs(file) for file in files("first"))
    holds(re.search(WEBKIT, mine) and re.search(GTK, mine), mine)
    # rpm finds these by itself, in programs alone
    holds(not isinstance(system, Fedora) or "libstdc++" in fcitx5s, fcitx5s)


@case(config=NO_SHIFT)
def taken_out_nothing_is_left_but_the_users_words_which_are_there_again(fc):
    word = teach(fc)
    all_, kept = ours(), set(fc.learned())
    folders = {str(p) for at in all_ for p in pathlib.Path(at).parents if "youmo" in p.name}
    try:
        system.remove(system.names)
        same([at for at in all_ if os.path.exists(at)], [])
        same([at for at in folders if os.path.exists(at)], [], "a folder is left")
        holds(f.wait(lambda: not f.pids(), 15), "the engine stays")
        same(fc.process.poll(), None, "fcitx5")
        holds(kept <= set(fc.learned()), (kept, fc.learned().keys()))
    finally:
        put("first")
    fc.stop()
    fc.start()
    same(first(fc), word)


@case(config=NO_SHIFT)
def a_later_version_is_put_in_while_fcitx5_runs_and_typing_goes_on(fc):
    word = teach(fc)
    before = f.pids()
    try:
        put("again")
        # the engine looks for its file every few seconds, and rests first
        def another():
            # there before the word is typed: one that is only opening knows none. Typing is what starts it
            now = f.pids()
            return types(fc) and now and now != before
        holds(f.wait(another, 30), (before, f.pids()))
        same(first(fc), word)
    finally:
        put("first")


@case(config=NO_SHIFT)
def a_version_that_speaks_anew_says_so_and_types_once_fcitx5_alone_is_started_again(fc):
    word = teach(fc)
    try:
        put("next")
        t = fc.field(SHOWS)
        # the engine of before leaves first, which takes seconds
        told = type_on(fc, t, 25)
        holds(any("更新过" in s for s in told), told)
        fc.stop()
        fc.start()
        holds(f.wait(lambda: types(fc), 10), "no Chinese")
        same(first(fc), word)
    finally:
        put("first")


@case()
def the_settings_of_a_later_version_are_answered_by_no_earlier_engine(fc):
    holds(types(fc), "你好")
    one = Program(fc.where, f"{HERE}/next/ask")
    # nothing was put in, so that the engine does not leave by itself: the greeting alone tells
    holds("error" in one.ask(do="state"), "an earlier one answered")
    one.close()
    holds(f.wait(lambda: types(fc), 20), "no Chinese after")
    before = f.pids()
    try:
        put("next")
        one = Program(fc.where, f"{HERE}/next/ask")
        one.ok(do="state")
        holds(not set(before) & set(f.pids()), "the earlier one answered")
        one.close()
    finally:
        put("first")


def refused_without_what_it_needs():
    if "libwebkit2gtk-4.1.so" in said("ldconfig", "-p"):
        print("not tried: put in without WebKitGTK, which this image has", flush=True)
        return
    if isinstance(system, Arch):
        # it would go to fetch what it knows of
        for at in glob.glob("/var/lib/pacman/sync/*"):
            os.remove(at)
    try:
        system.install(files("first")[:1])
    except RuntimeError as e:
        holds(re.search(WEBKIT, str(e)), e)
    else:
        raise AssertionError("put in without WebKitGTK")
    if isinstance(system, Debian):
        # there, but not set up
        said("dpkg", "--purge", "--force-all", "youmo-ime")


def main(names):
    if len(OURS) < 3:
        print("not tried: youmo-ime-ibus put in, as this system has no IBus", flush=True)
    if not TOLD:
        refused_without_what_it_needs()
        subprocess.run(["./webkit.sh", "run"], check=True)
        put("first")
    return h.main(names)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

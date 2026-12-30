#!/usr/bin/env python3
"""The packages as a user has them: put in where fcitx5 is, typed with, changed for later ones with fcitx5 running, taken
out and put in again. In a container of each system, by ../packaging/packages.sh check; ../extra/packages has first,
again (the same programs, a later version) and next (an engine and an addon that speak anew)."""
import configparser
import glob
import os
import shutil
import subprocess
import sys

import field as f
import headless as h
from headless import NO_SHIFT, SHOWS, case, holds, same, type_on
from settings import Program

h.CASES.clear()
HERE = "../extra/packages"
OURS = ("youmo", "fcitx5-youmo")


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


system = Fedora() if shutil.which("rpm") and not shutil.which("dpkg") else Arch() if shutil.which("pacman") else Debian()


def files(of):
    """Youmo's own, then fcitx5's part."""
    all_ = sorted(glob.glob(f"{HERE}/{of}/*{system.ends}"), key=lambda at: os.path.basename(at).startswith("fcitx5"))
    same(len(all_), 2, of)
    return all_


def put(of):
    system.install(files(of))


def ours():
    """Every file of the two that are in."""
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
    programs = [at for at in all_ if os.path.basename(at) in ("youmo-engine", "youmo-settings", "youmo.so")]
    same(len(programs), 3, programs)
    for at in programs:
        holds("not found" not in said("ldd", at), said("ldd", at))
    entry = configparser.ConfigParser(interpolation=None)
    entry.optionxform = str
    entry.read(next(at for at in all_ if at.endswith(".desktop")), "utf-8")
    entry = entry["Desktop Entry"]
    holds(shutil.which(entry["Exec"]), entry["Exec"])
    # the name of its window on Wayland is the program's
    holds(f"/usr/share/applications/{entry['Exec']}.desktop" in all_, all_)
    holds(any(at.endswith(f"/apps/{entry['Icon']}.png") for at in all_), entry["Icon"])
    notices = open(next(at for at in all_ if at.endswith("/third-party.txt")), encoding="utf-8").read()
    holds(all(name in notices for name in ("tauri:", "zbus:", "Permission is hereby granted")), "the licences")


@case()
def nihao_typed_gives_chinese(fc):
    t = fc.field(SHOWS)
    t.type("nihao ")
    same(t.text, "你好")


@case()
def the_engine_and_the_settings_bring_no_fcitx5_with_them(_fc):
    mine, fcitx5s = (system.needs(file) for file in files("first"))
    holds("fcitx" not in mine, mine)
    holds("fcitx5" in fcitx5s and "youmo" in fcitx5s, fcitx5s)


@case(config=NO_SHIFT)
def taken_out_nothing_is_left_but_the_users_words_which_are_there_again(fc):
    word = teach(fc)
    all_, kept = ours(), set(fc.learned())
    try:
        system.remove(system.names)
        same([at for at in all_ if os.path.exists(at)], [])
        holds(not os.path.exists("/usr/share/youmo") and not os.path.exists("/usr/libexec/youmo"), "a folder is left")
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
        holds(f.wait(lambda: types(fc) and f.pids() and f.pids() != before, 30), (before, f.pids()))
        same(first(fc), word)
    finally:
        put("first")


@case(config=NO_SHIFT)
def a_version_that_speaks_anew_says_so_and_types_once_fcitx5_alone_is_started_again(fc):
    word = teach(fc)
    try:
        put("next")
        t = fc.field(SHOWS)
        told = type_on(fc, t, 15)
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
    before = f.pids()
    try:
        put("next")
        one = Program(fc.where, f"{HERE}/next/ask")
        one.ok(do="state")
        holds(not set(before) & set(f.pids()), "the earlier one answered")
        one.close()
    finally:
        put("first")


def main(names):
    subprocess.run(["./webkit.sh", "run"], check=True)
    put("first")
    return h.main(names)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

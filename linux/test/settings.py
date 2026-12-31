#!/usr/bin/env python3
"""What the settings program does, without its window: the engine asked, the user's files, and what it says of fcitx5.
In a container: see README.md."""
import json
import os
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

import field as f
import headless as h
from headless import case, holds, same

h.CASES.clear()
TOOLS = "/tests"
SAMPLE = "backup-0.8.0.zip"
BACKUP = f"{TOOLS}/youmo-backup"
# what each system's restore leaves out or a computer has of its own: neither is a loss
OWN = ("setting\tdesk_", "file\tclipboard/favorites.json\t")


class Program:
    """The settings program's own way to the engine and to fcitx5, a line a request."""

    def __init__(self, env, program=f"{TOOLS}/ask"):
        self.process = subprocess.Popen([program], env={**os.environ, **env}, stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, text=True)

    def ask(self, **what):
        self.process.stdin.write(json.dumps(what) + "\n")
        self.process.stdin.flush()
        if not select.select([self.process.stdout], [], [], 180)[0]:
            self.process.kill()
            raise AssertionError(f"{what}: no answer")
        return json.loads(self.process.stdout.readline())

    def ok(self, **what):
        said = self.ask(**what)
        holds("error" not in said, f"{what}: {said}")
        return said

    def still(self):
        """Until the dictionaries are compiled, over which nothing goes in or out."""
        holds(f.wait(lambda: not self.ok(do="bases").get("working"), 60), "never done")

    def restore(self, backup):
        preview = self.ok(do="backup.file", file=backup)
        self.ok(do="backup.restore", token=preview["token"])
        self.still()

    def wrong(self):
        return [t["is"] for t in self.ok(do="system")["troubles"]]

    def close(self):
        self.process.stdin.close()
        self.process.wait(10)


def told(env):
    """What it says is wrong as the system is now."""
    one = Program(env)
    try:
        return one.ok(do="system")
    finally:
        one.close()


def names(said):
    return [t["is"] for t in said["troubles"]]


def programs(folder, **says):
    """A folder of programs that say these versions; for PATH."""
    os.makedirs(folder, exist_ok=True)
    for name, version in says.items():
        with open(f"{folder}/{name}", "w") as out:
            out.write(f"#!/bin/sh\necho '{version}'\n")
        os.chmod(f"{folder}/{name}", 0o755)
    return folder


# ---- the first page


@case()
def nothing_is_said_where_all_is_well(fc):
    said = told(fc.where)
    same((said["enabled"], names(said)), (True, []))


@case()
def each_thing_that_is_wrong_is_said_by_itself(fc):
    empty = programs(f"{fc.home}/none")
    # another bus: nothing of this one's fcitx5 is there
    def alone(**env):
        answer = subprocess.run(["dbus-run-session", "--", f"{TOOLS}/ask"], input='{"do": "system"}\n', text=True,
                                env={**os.environ, **fc.where, **env}, capture_output=True).stdout
        said = json.loads(answer)
        return names(said), said["enabled"], said["troubles"][0]["command"] or ""

    path = os.environ["PATH"]
    # dbus-run-session is found by it too
    os.symlink(shutil.which("dbus-run-session"), f"{empty}/dbus-run-session")
    os.symlink(shutil.which("dbus-daemon"), f"{empty}/dbus-daemon")
    is_so, on, command = alone(PATH=empty)
    same((is_so, on), (["none"], False))
    holds("install fcitx5" in command or "-S fcitx5" in command, command)
    os.makedirs(f"{fc.home}/.local/share/flatpak/app/org.fcitx.Fcitx5")
    is_so, on, command = alone(PATH=empty, HOME=fc.home)
    same((is_so, on), (["flatpak"], False), "only Flatpak's is installed")
    holds("flatpak uninstall" in command, command)
    is_so, on, _ = alone(PATH=path)
    same((is_so[0] in ("stopped", "stopped_bare"), len(is_so), on), (True, 1, False), is_so)
    # as Flatpak marks what runs in it
    open("/.flatpak-info", "w").close()
    try:
        same(names(told(fc.where)), ["flatpak"], "Flatpak's runs")
    finally:
        os.remove("/.flatpak-info")
    addon = "/usr/share/fcitx5/addon/youmo.conf"
    os.rename(addon, addon + ".away")
    try:
        same(names(told(fc.where)), ["addon"])
    finally:
        os.rename(addon + ".away", addon)
    os.kill(fc.process.pid, signal.SIGSTOP)
    try:
        same(names(told(fc.where)), ["silent"], "it runs and says nothing")
        # by the engine too
        one = Program(fc.where)
        same(one.ask(do="fcitx5.theme").get("error"), "fcitx5", "its theme")
        one.close()
    finally:
        os.kill(fc.process.pid, signal.SIGCONT)
    same(names(told(fc.where)), [], "all as it was")


@case()
def kde_that_has_not_chosen_fcitx5_is_told_of_and_nothing_once_it_has(fc):
    kde = {**fc.where, "XDG_CURRENT_DESKTOP": "KDE", "XDG_SESSION_TYPE": "wayland",
           "PATH": programs(f"{fc.home}/bin", plasmashell="plasmashell 6.6.0") + ":" + os.environ["PATH"]}
    rc = f"{fc.home}/config/kwinrc"
    same(names(told(kde)), ["keyboard"], "never chosen")
    for value, want in (("/usr/share/applications/com.github.maliit.keyboard.desktop", ["keyboard"]), ("", ["keyboard"]),
                        ("/usr/share/applications/org.fcitx.Fcitx5.desktop", []),
                        ("/usr/share/applications/fcitx5-wayland-launcher.desktop", [])):
        with open(rc, "w") as out:
            out.write(f"[Compositing]\nBackend=OpenGL\n\n[Wayland]\nInputMethod[$e]={value}\n")
        same(names(told(kde)), want, value)
    same(names(told({**kde, "XDG_SESSION_TYPE": "x11", "WAYLAND_DISPLAY": "", "HOME": "/nowhere"})), [], "of no use on X11")


@case()
def versions_that_do_not_go_together_are_told_of(fc):
    with open(f"{fc.home}/config/kwinrc", "w") as out:
        out.write("[Wayland]\nInputMethod=org.fcitx.Fcitx5.desktop\n")
    for fcitx5, plasma, want in (("5.1.7", "6.7.0", ["plasma"]), ("5.1.8", "6.7.0", []), ("5.1.7", "6.6.5", []),
                                 ("5.0.20", "6.6.5", ["old"])):
        path = programs(f"{fc.home}/bin", fcitx5=fcitx5, plasmashell=f"plasmashell {plasma}") + ":" + os.environ["PATH"]
        said = told({**fc.where, "XDG_CURRENT_DESKTOP": "KDE", "XDG_SESSION_TYPE": "wayland", "PATH": path})
        same(names(said), want, f"{fcitx5} on {plasma}")
        same(said["enabled"], True, "it types all the same")
        same([t["args"] for t in said["troubles"]], {"plasma": [[fcitx5, plasma]], "old": [[fcitx5]]}.get(*want, []) if want else [])


@case()
def the_variables_are_missed_where_neither_the_program_nor_fcitx5_has_them(fc):
    x11 = {**fc.where, "XDG_SESSION_TYPE": "x11", "WAYLAND_DISPLAY": "", "DISPLAY": ":9", "XMODIFIERS": ""}
    missed = lambda env: any(name.startswith("variables") for name in names(told(env)))
    same((missed(x11), missed({**x11, "XMODIFIERS": "@im=fcitx"})), (True, False))
    fc.stop()
    # as one started by ~/.xprofile
    fc.where = {**fc.where, "XMODIFIERS": "@im=fcitx"}
    fc.start()
    same(missed(x11), False)


@case()
def its_own_settings_are_said_not_to_be_installed_where_they_are_not(fc):
    one = Program({**fc.where, "PATH": programs(f"{fc.home}/none")})
    same(one.ask(do="languages"), False)
    one.close()
    one = Program({**fc.where, "PATH": programs(f"{fc.home}/bin", **{"fcitx5-config-qt": "none"})})
    same(one.ask(do="languages"), True)
    one.close()


@case()
def it_is_switched_on_behind_what_the_user_has(fc):
    t = fc.field(h.SHOWS)
    group = fc.control("CurrentInputMethodGroup")[0]
    # where fcitx5's own pinyin is not installed, another keyboard
    theirs = "pinyin" if any(m[0] == "pinyin" for m in fc.control("AvailableInputMethods")[0]) else "keyboard-de"

    def there():
        return [name for name, _ in fc.control("InputMethodGroupInfo", f.GLib.Variant("(s)", (group,)))[1]]

    fc.control("SetInputMethodGroupInfo", f.GLib.Variant("(ssa(ss))", (group, "us", [("keyboard-us", ""), (theirs, "")])))
    before = there()
    same(before, ["keyboard-us", theirs])
    one = Program(fc.where)
    same(one.wrong(), ["off"])
    same(one.ask(do="enable"), True)
    same((there(), one.wrong()), ([*before, "youmo"], []))
    same((one.ask(do="enable"), there()), (True, [*before, "youmo"]), "once")
    one.close()
    # as the page says: Ctrl held, and space until it is ours
    fc.control("Deactivate")
    same(t.im(), "keyboard-us")
    t.key(f.CONTROL_L)
    seen = []
    while "youmo" not in seen and len(seen) < 6:
        t.tap(ord(" "), f.CONTROL)
        seen.append(t.im())
    t.key(f.CONTROL_L, f.CONTROL, up=True)
    print("    ", *seen)
    same((seen[0], t.im()), (theirs, "youmo"), "theirs comes first")
    t.get_ready()
    t.type("nihao ")
    same(t.text, "你好")


@case(config=h.LEFT_SHIFT)
def a_shift_is_given_over_and_back(fc):
    one = Program(fc.where)
    same(one.ok(do="shift"), {"ours": False})
    t = fc.field(h.SHOWS)
    same(one.ok(do="shift", ours=True), {"ours": True})
    t.tap(f.SHIFT_L)
    same(t.im(), "youmo", "the input method stays")
    t.type("ni ")
    same(t.text, "ni ", "English by our own Shift")
    t.tap(f.SHIFT_L)
    same(one.ok(do="shift", ours=False), {"ours": False})
    t.tap(f.SHIFT_L)
    same(t.im(), "keyboard-us", "fcitx5's own again")
    one.close()


BOTH = "[Hotkey]\n[Hotkey/TriggerKeys]\n0=Shift_R\n[Hotkey/AltTriggerKeys]\n0=Shift_L\n1=Shift_R\n"


@case(config=BOTH)
def each_shift_comes_back_to_where_it_was(fc):
    def keys():
        hotkey = fc.control("GetConfig", f.GLib.Variant("(s)", ("fcitx://config/global",))).unpack()[0]["Hotkey"]
        return [[k.split("+")[-1] for _, k in sorted((hotkey.get(name) or {}).items())] for name in ("TriggerKeys", "AltTriggerKeys")]

    before = keys()
    same(before, [["Shift_R"], ["Shift_L", "Shift_R"]])
    one = Program(fc.where)
    same(one.ok(do="shift"), {"ours": False})
    same(one.ok(do="shift", ours=True), {"ours": True})
    same(keys(), [["space"], []], "one is left to turn it on with")
    one.close()
    # by another window, another day
    one = Program(fc.where)
    same(one.ok(do="shift", ours=False), {"ours": False})
    same(keys(), before, "and the one we left goes")
    one.close()


@case(config="[Hotkey]\nAltTriggerKeys=\n[Hotkey/TriggerKeys]\n0=Shift_L\n")
def a_shift_that_turns_fcitx5_on_is_not_ours(fc):
    one = Program(fc.where)
    same(one.ok(do="shift"), {"ours": False})
    one.close()


# ---- the engine


@case()
def an_engine_killed_while_the_settings_are_open_is_started_for_the_next_question(fc):
    one = Program(fc.where)
    one.ok(do="state")
    before = f.pids()
    f.kill_engine()
    one.ok(do="state")
    holds(f.pids() and f.pids() != before, (before, f.pids()))
    one.close()


@case()
def an_engine_killed_over_a_question_is_told_of_and_the_next_is_answered(fc):
    one = Program(fc.where)
    one.ok(do="state")
    # held as it reads the file, so that the question is there and the answer is not
    for pid in f.pids():
        os.kill(pid, signal.SIGSTOP)
    with open(f"{fc.home}/words.txt", "w") as out:
        out.write("ni 你 1\n")
    one.process.stdin.write(json.dumps({"do": "words.file", "file": f"{fc.home}/words.txt"}) + "\n")
    one.process.stdin.flush()
    f.pump(0.5)
    f.kill_engine()
    same(json.loads(one.process.stdout.readline()), {"error": "lost"})
    one.ok(do="state")
    one.close()


@case()
def a_settings_program_that_was_replaced_says_so_and_starts_no_engine(fc):
    # its own copy: the others run the one there
    own = f"{fc.home}/ask"
    shutil.copy(f"{TOOLS}/ask", own)
    one = Program(fc.where, own)
    one.ok(do="state")
    shutil.copy(f"{TOOLS}/ask", own + ".new")
    os.rename(own + ".new", own)
    one.ok(do="state")
    fc.stop()
    f.kill_engine()
    same(one.ask(do="state"), {"error": "replaced"})
    same(f.pids(), [])
    one.close()


@case()
def what_is_typed_in_the_settings_window_is_not_learned_whatever_the_program_is_called(fc):
    fc.field().call("FocusOut")
    t = fc.field(h.SHOWS, "gnome-shell")
    f.pump(1.5)
    one = Program(fc.where)
    before = fc.learned()
    for _ in range(2):
        one.ok(**{"do": "in_settings", "is": True})
        h.teach(t)
    f.pump(2.5)
    same(fc.learned() == before, True, "in the window")
    # a window that is gone says nothing more
    f.pump(3)
    h.teach(t)
    holds(f.wait(lambda: fc.learned() != before, 5), "another program of that name teaches")
    one.close()


@case()
def a_pipe_is_no_file(fc):
    os.mkfifo(f"{fc.home}/pipe")
    one = Program(fc.where)
    for do in "pack.file", "words.file", "quick.file", "backup.file", "theme.file":
        began = time.monotonic()
        same(one.ask(do=do, file=f"{fc.home}/pipe"), {"error": "not_a_file"}, do)
        holds(time.monotonic() - began < 2, "it waited")
    one.close()


@case(pack=False)
def a_data_folder_that_cannot_be_is_why_no_engine_starts(fc):
    f.kill_engine()
    shutil.rmtree(fc.data)
    open(fc.data, "w").close()
    one = Program(fc.where)
    said = one.ask(do="state")
    same((said["error"], said["code"]), ("not_started", "Folder"), said)
    one.close()


@case()
def an_engine_that_cannot_be_started_is_told_of_with_why(fc):
    f.kill_engine()
    one = Program(fc.where)
    shutil.move(f.ENGINE, f.ENGINE + ".away")
    try:
        said = one.ask(do="state")
        same((said["error"], said["code"], "youmo" in said["why"]), ("not_started", "unsaid", True), said)
    finally:
        shutil.move(f.ENGINE + ".away", f.ENGINE)
    holds("error" not in one.ask(do="state"), "started once it is there")
    one.close()


@case(pack=False)
def a_bad_pack_is_refused_and_a_good_one_types(fc):
    one = Program(fc.where)
    whole = open(f.PACK, "rb").read()
    changed = bytearray(whole)
    changed[len(changed) // 2] ^= 1
    before = one.ok(do="state")
    for what, content in ("changed", changed), ("cut", whole[: len(whole) // 2]), ("a photo", b"\xff\xd8\xff\xe0JFIF" * 99):
        with open(f"{fc.home}/bad.youmopack", "wb") as out:
            out.write(content)
        said = one.ask(do="pack.file", file=f"{fc.home}/bad.youmopack")
        holds("error" in said and "token" not in said, f"{what}: {said}")
        same(one.ok(do="state"), before, what)
    read = one.ok(do="pack.file", file=f.PACK)
    one.ok(do="pack.use", token=read["token"])
    one.close()
    t = fc.field(h.SHOWS)
    t.type("nihao ")
    same(t.text, "你好")


@case(pack=False)
def a_voice_pack_is_refused_and_nothing_is_said_of_a_voice(fc):
    one = Program(fc.where)
    before = one.ok(do="state")
    same((before.get("voice", False), before.get("voice_pack")), (False, None))
    # what a real one begins with, its list and our signature: more is not read of one that cannot be used
    said = one.ask(do="pack.file", file=os.path.abspath("voice-pack-head.youmopack"))
    same((said.get("error"), "token" in said, one.ok(do="state") == before), ("pack.voice", False, True))
    one.close()


# ---- backups


def lines(backup):
    """What is in it, a line each, but for what is its system's own."""
    all_ = subprocess.run([BACKUP, "dump", backup], capture_output=True, text=True, check=True).stdout.splitlines()
    return {line for line in all_ if not line.startswith(OWN)}


def again(platform, backup, out):
    """As `platform` restores it and exports its own."""
    done = subprocess.run([BACKUP, "again", platform, backup, f"{tempfile.mkdtemp()}/phone", out], capture_output=True, text=True)
    holds(done.returncode == 0, done.stderr)
    return out


# off or small on a computer until its user says so
CHOSEN = {"Prediction": True, "EnglishSuggest": True, "candidates_window_font_size": 24}
# In the sample alone: a phone's engine has the word in the learning too, which is what a restore reads; and names of no
# input method there is, behind which a computer puts its own.
SAMPLES = {"file\twords/words.en.blocked\t2e341234cde7855fd69cc7a41e9b4e52eb34f8e4249601a279a755ccda2b7804",
           'input-methods\t["en","pinyin"]', 'input-methods\t["en","pinyin","engine-pinyin","keyboard-us"]'}
# the phone's defaults of the same, which nobody chose: a computer keeps its own and gives them to no phone
DEFAULTS = {"setting\tPrediction=true", "setting\tEnglishSuggest=true", "setting\tcandidates_window_font_size=20"}


def comes_and_goes(fc, theirs, left=frozenset()):
    """Restored in an engine that had nothing, and exported again: every line there and no other, but for `left`."""
    one = Program(fc.where)
    one.still()
    one.restore(theirs)
    ours = f"{fc.home}/ours.zip"
    one.ok(do="backup.export", file=ours)
    one.close()
    want, got = lines(theirs), lines(ours)
    print("    ", len(want), "lines, lost", sorted(want - got), "more", sorted(got - want), flush=True)
    holds(len(want) > 5, want)
    same(sorted((want ^ got) - left), [])
    return ours


@case()
def a_phones_backup_comes_in_and_goes_out_line_for_line(fc):
    phone = again("android", SAMPLE, f"{fc.home}/phone.zip")
    ours = comes_and_goes(fc, phone, DEFAULTS | SAMPLES)
    back = lines(phone) ^ lines(again("android", ours, f"{fc.home}/back.zip"))
    same(sorted(back - SAMPLES), [], "back on a phone")


def another_computers(system):
    def one(fc):
        theirs = again(system, again("android", SAMPLE, f"{fc.home}/phone.zip"), f"{fc.home}/{system}.zip")
        comes_and_goes(fc, theirs, SAMPLES)

    def chosen(fc):
        made = Program(fc.where)
        made.still()
        made.restore(again("android", SAMPLE, f"{fc.home}/phone.zip"))
        made.ok(do="settings.set", values=CHOSEN)
        with open(f"{fc.home}/words.txt", "w") as out:
            out.write("!@en teh\n")
        made.ok(do="words.import", token=made.ok(do="words.file", file=f"{fc.home}/words.txt")["token"])
        made.ok(do="backup.export", file=f"/tmp/{system}-from.zip")
        made.close()
        fc.close()
        theirs = again(system, f"/tmp/{system}-from.zip", f"/tmp/{system}-chosen.zip")
        said = {f"setting\t{key}={json.dumps(value)}" for key, value in CHOSEN.items()}
        said.add("blocked\tteh\t\t1")
        got = lines(theirs)
        holds(said <= got, (said - got, [line for line in got if "teh" in line]))
        fresh = f.Fcitx()
        try:
            comes_and_goes(fresh, theirs)
        finally:
            fresh.close()
    one.__name__ = f"a_backup_of_{system}_comes_in_and_goes_out_line_for_line"
    chosen.__name__ = f"what_a_user_of_{system}_turned_on_stays_on"
    case()(one)
    case()(chosen)


for computer in "windows", "macos":
    another_computers(computer)


# ---- the words and the user's files


@case(settings={"input_methods": [h.PINYIN, h.ENGLISH]})
def dictionaries_phrases_and_quick_input_come_from_files(fc):
    one = Program(fc.where)
    t = fc.field(h.SHOWS)

    def of(name, text):
        with open(f"{fc.home}/{name}", "w") as out:
            out.write(text)
        return f"{fc.home}/{name}"

    def typed(keys):
        t.type(keys)
        first = [c[1].split()[0] for c in t.candidates]
        t.tap(f.ESCAPE)
        f.pump()
        return first

    holds("氪喵糖铺" not in typed("kemiaotangpu"), "there already")
    one.ok(do="bases.file", file=of("mine.txt", "氪喵糖铺 ke miao tang pu 1\n"))
    read = {}
    holds(f.wait(lambda: read.update(one.ok(do="bases.read")) or "token" in read, 60), read)
    one.ok(do="bases.import", token=read["token"])
    one.still()
    same(typed("kemiaotangpu")[0], "氪喵糖铺")

    one.ok(do="phrases.import", token=one.ok(do="phrases.file", file=of("phrases.txt", "dyz,1=长安街一号\n"))["token"])
    same(typed("dyz")[0], "长安街一号")
    one.ok(do="phrases.export", file=f"{fc.home}/out.txt")
    holds("长安街一号" in open(f"{fc.home}/out.txt").read(), "exported")
    one.ok(do="quick.import", token=one.ok(do="quick.file", file=of("QuickPhrase.mb", "dh 12345\n"))["token"])
    one.ok(do="quick.export", file=f"{fc.home}/out.mb")
    same(open(f"{fc.home}/out.mb").read().splitlines()[-1], "dh 12345")
    one.close()


if __name__ == "__main__":
    sys.exit(h.main(sys.argv[1:]))

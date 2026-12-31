#!/usr/bin/env python3
"""UAT runner for the Android emulator: groups of cases per baseline, machine checks, contact sheets, any number of devices.

  uat.py up | down [--port P]      an emulator (emulator-P, default the second: 5556) of the AVD youmo
                                   from its snapshot "clean", read-only: every up a clean device
  uat.py emu-up | emu-down         the same on 5554 (the first)
  uat.py up --count N|auto          N emulators (auto: as many as memory allows) on free even ports
  uat.py run [--areas 14,06] [--ids ST-01,PY-02] [--devices 5554,5556|auto] [--no-voice | --voice-fun]
                                   auto: start as many as memory allows, split the run, bring them down;
                                   the resource packs (app/build/packs: ./gradlew :app:packs) imported
                                   first, the voice pack too unless --no-voice; --voice-fun: the enhanced one
                                   instead, its cases run (needs=voicefun:), the basic pack's elsewhere
  uat.py release [--devices 5554,5556|auto] [--areas …] [--ids …]
                                   a release's whole device run: every case on the release APK but those needs=debug,
                                   then these on the debug APK, in one record; both APKs and the text pack looked for first
  uat.py run --platform ios [--sim NAME] [--pack P] [--ids …] [--keep]
                                   the cases tagged for iOS on that simulator (a clone of its own; ios/tools/build.sh
                                   first), the app importing the text pack P; results in dev/uat-out/<day>-ios-<ver>/
  uat.py run --platform harmony [--hdc SERIAL] [--real-device] [--ids …]
                                   the cases tagged for HarmonyOS on that emulator (a device only with --real-device:
                                   each case clears the app's data), the app's debug HAP installed by hdc first (its
                                   keyboard logs the keys' places); results in dev/uat-out/<day>-harmony-<ver>/
  uat.py packs [--port P] [--no-voice | --voice-fun]  the packs imported into the app on emulator-P (installed);
                                   --voice-fun: the enhanced voice pack (:app:packVoiceFunPack) in the voice slot
  uat.py mark <run> <id> 通过|失败 [note]
  uat.py list [--areas …]          the registered cases, their group and kind
  uat.py counts [--gaps PLATFORM]  the cases counted (README's lines), what is the shared code's and what each platform has
                                   shown of its own part; the marks checked against the tests; --gaps: what it has not
  uat.py platforms                 the cases on Android alone that could be tagged for iOS and HarmonyOS too

Cases live in uat/scripts/<file stem>.py (one per uat/*.md); the .md stays the source of truth:
a script follows its case's 前提/操作/预期, and the caption under a screenshot is the case's 预期.
Python 3 stdlib + PIL; adb input, uiautomator, am/pm/ime/settings drive the device. Devices are rooted
emulators of AVD youmo (arm64-v8a, the release ABI; uat/tools/avd.sh makes it; UAT_AVD=youmo29 is an
Android 10 one without the test page's browser). 17 实体键盘's USB keyboard is a uinput one
(uat/tools/emu-keyboard.sh). The voice cases hear clips through the debug build's VoiceClipProvider
(`Device.say`). The resource packs are imported once per device through the debug build's
PackImportProvider; the reset between cases keeps them; a release run imports them through the file picker.
Output is kept short on purpose (counts and paths): an agent reading it re-reads its context.
"""
import argparse
import ast
import contextlib
import datetime
import fnmatch
import glob
import hashlib
import importlib.util
import inspect
import io
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import textwrap
import threading
import time
import traceback
import unicodedata
import urllib.parse
import wave
import warnings
import xml.etree.ElementTree as ET

warnings.filterwarnings("ignore", category=DeprecationWarning)

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
UAT = os.path.join(REPO, "uat")
OUT = os.path.join(REPO, "dev", "uat-out")
# UAT_BUILD=release runs the cases on the arm64 release APK
BUILD = os.environ.get("UAT_BUILD", "debug")
if BUILD not in ("debug", "release"):
    sys.exit(f"UAT_BUILD={BUILD}: debug or release")


def package_of(build):
    return "io.github.sraw.youmo" + (".debug" if build == "debug" else "")


PKG = package_of(BUILD)
# UAT_G12=1: each case starts by asking the debug build's RustEngineProbe that the engine loaded and mapped its files
G12 = os.environ.get("UAT_G12") == "1"
if G12 and BUILD != "debug":
    sys.exit("UAT_G12=1: on a debug build (its RustEngineProbe)")
RUST_URI = f"content://{PKG}.rust.engine"
# G12: what the Rust engine maps as it starts (pinyin's data, english, stroke, charinfo, both models)
RUST_OPENED = ("engine/pinyin.data", "engine/english.data", "engine/stroke.data", "engine/charinfo.data",
               "engine/sentence-model.safetensors", "engine/sentence-model-large.safetensors")
IME = f"{PKG}/org.fcitx.fcitx5.android.input.FcitxInputMethodService"
MAIN = f"{PKG}/org.fcitx.fcitx5.android.ui.main.MainActivity"
BROWSER = "org.chromium.webview_shell/.WebViewBrowserActivity"
# the testbed app (uat/TESTBED.md): every kind of field and app behaviour, Android 10 too
TESTBED = "org.fcitx.fcitx5.android.testbed"
TESTBED_READS = 10   # testbed_state's reads while a field is mid batch edit, 0.1 s apart
ABI = "arm64-v8a"
# adb 37's mDNS bridge aborts on a service name seen on this LAN: a server this tool starts has it off
os.environ.setdefault("ADB_MDNS", "0")
# emulators of one AVD, by console port; a worktree may start its own on another even port up to 5584
AVD = os.environ.get("UAT_AVD", "youmo")
SNAPSHOT = "clean"   # the AVD's state after uat/tools/avd.sh: zh-CN, three-button nav, the WebView shell
# UAT_CANVAS no longer exists: a command still setting it is told so rather than passed silently
if "UAT_CANVAS" in os.environ:
    print("UAT_CANVAS 已不用：键盘只有一种画法（060-render-p2 S8a）", file=sys.stderr)
# the default pair; --devices takes any number (or auto)
PORTS = ("5554", "5556")


def emu_port(port):
    """port as the emulator's console port, or exit: even, 5554-5584 (adb's emulator range)"""
    if not (port.isascii() and port.isdigit() and 5554 <= int(port) <= 5584 and int(port) % 2 == 0):
        sys.exit(f"device {port}: an emulator console port, even, 5554-5584")
    return str(int(port))


AVD_NAME_TIMEOUT = 20   # s: the console answers at once, booting or not


def avd_name(d):
    """the AVD emulator-<port> runs: its name, "" when no emulator answers on the port, None when adb
    hangs (an emulator there that does not answer its console)"""
    try:
        out = d.adb("emu", "avd", "name", timeout=AVD_NAME_TIMEOUT)
    except subprocess.TimeoutExpired:
        return None
    lines = out.strip().splitlines()
    return lines[0].strip() if lines else ""


def not_ours(d, name):
    what = (f"not answering (adb emu avd name hung {AVD_NAME_TIMEOUT} s)" if name is None
            else "not up" if not name else f"AVD {name}")
    sys.exit(f"{d.serial} is {what}: not this runner's ({AVD}), left as it is")


def ours(d):
    """exit unless emulator-<port> runs this AVD: another project's emulator on the port is never
    installed on, cleared or killed"""
    name = avd_name(d)
    if name != AVD:
        not_ours(d, name)


def version_key(name):
    """an SDK version dir's sort key, as numbers (36.1.0 after 9.0.0, android-36 after android-9); a
    pre-release (36.0.0-rc1: text after the first number) before its release"""
    parts = re.split(r"[.-]", name)
    nums = [i for i, x in enumerate(parts) if x.isdigit()]
    pre = bool(nums) and any(not x.isdigit() for x in parts[nums[0]:])
    return tuple(int(parts[i]) for i in nums), not pre


def http_port(port):
    """host side of `adb reverse tcp:8000` for the first device on this serial port: one per port,
    so runs and gates on different devices never share a server (5554 → 8800, 5556 → 8801). 8800-8815:
    clear of the ports forwarded to this Mac (8780 is one)"""
    return 8800 + (int(port) - 5554) // 2


# emulators a run may start: free memory less reserved slots, over EMU_BUDGET each; UAT_MAX_DEVICES caps it
GB = 1 << 30
RESERVE = 2 * GB
HEAVY_JOB = 7 * GB
EMU_BUDGET = int(float(os.environ.get("UAT_EMU_GB", "5")) * GB)
HEAVY_SLOTS = f"/private/tmp/claude-{os.getuid()}/youmo-heavy"


def device_count(free, heavy_jobs, budget=EMU_BUDGET, cap=None, ports=16):
    """emulators to start for [free] bytes available and [heavy_jobs] heavy jobs running: at least 1,
    at most [cap] and the [ports] free"""
    n = (free - RESERVE - heavy_jobs * HEAVY_JOB) // budget
    if cap is not None:
        n = min(n, cap)
    return max(1, min(int(n), ports))


def free_memory():
    """bytes the system can hand out now: vm_stat's free, inactive and speculative pages"""
    out = subprocess.run(["vm_stat"], capture_output=True, text=True).stdout
    page = int(re.search(r"page size of (\d+)", out).group(1))
    pages = {k: int(v) for k, v in re.findall(r"Pages (free|inactive|speculative):\s+(\d+)", out)}
    return sum(pages.values()) * page


def heavy_jobs():
    """heavy.sh slots held now (each a lockf lock on a slot file)"""
    import fcntl
    n = 0
    for f in (os.listdir(HEAVY_SLOTS) if os.path.isdir(HEAVY_SLOTS) else []):
        try:
            fd = os.open(os.path.join(HEAVY_SLOTS, f), os.O_RDONLY)
        except OSError:
            continue
        try:
            fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
            fcntl.flock(fd, fcntl.LOCK_UN)
        except OSError:
            n += 1
        finally:
            os.close(fd)
    return n


def free_ports(taken, n):
    """the first [n] console ports, 5554, 5556, … up to 5584, with neither port of the pair in [taken]
    (ports adb lists or something listens on: another worktree's or project's emulator is skipped)"""
    out = []
    for p in range(5554, 5586, 2):
        if p not in taken and p + 1 not in taken:
            out.append(str(p))
        if len(out) == n:
            break
    return out


def taken_ports():
    """console/adb ports in use: emulators adb lists, and anything listening on 127.0.0.1 there"""
    import socket
    taken = {int(m) for m in re.findall(r"emulator-(\d+)",
                                        subprocess.run(["adb", "devices"], capture_output=True, text=True).stdout)}
    for p in range(5554, 5586):
        s = socket.socket()
        s.settimeout(0.2)
        if s.connect_ex(("127.0.0.1", p)) == 0:
            taken.add(p - p % 2)
        s.close()
    return taken


def auto_ports(count="auto"):
    """console ports for [count] new emulators ("auto": as many as memory allows), printing the sum"""
    taken = taken_ports()
    room = len(free_ports(taken, 16))
    if count == "auto":
        cap = int(os.environ["UAT_MAX_DEVICES"]) if os.environ.get("UAT_MAX_DEVICES") else None
        free, jobs = free_memory(), heavy_jobs()
        n = device_count(free, jobs, cap=cap, ports=room)
        print(f"{n} emulators: {free / GB:.1f} GB free - {RESERVE // GB} reserve - {jobs} heavy jobs x "
              f"{HEAVY_JOB // GB} GB, / {EMU_BUDGET / GB:.1f} GB each" + (f", cap {cap}" if cap else ""))
    else:
        n = int(count)
    ports = free_ports(taken, n)
    if len(ports) < n:
        sys.exit(f"only {len(ports)} console ports free of {n}")
    return ports
CLIPS = os.path.join(OUT, "voice-clips")
# host side of `adb reverse tcp:8000`, one per first device: parallel runs serve their own fixtures
HTTP_PORT = int(os.environ.get("UAT_HTTP_PORT", "0")) or None
# the sheets' captions: a CJK font (it draws no Latin there) and a Latin one, the first present
FONT = next((f for f in ("/System/Library/Fonts/Hiragino Sans GB.ttc", "/System/Library/Fonts/STHeiti Medium.ttc",
                         "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf") if os.path.exists(f)), None)
FONT_LATIN = next((f for f in ("/System/Library/Fonts/Helvetica.ttc", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf")
                   if os.path.exists(f)), None)


# PAUSE is slept after a touch; the rest of OLD is owed by the next screen read, so touches with no read between them skip it
SLOW = os.environ.get("UAT_SLOW") == "1"
OLD = {"tap": 0.3, "taps": 0.4, "swipe": 0.4, "type": 0.5, "press": 0.5, "tap_text": 0.8, "back": 0.8}
PAUSE = OLD if SLOW else {"tap": 0.15, "taps": 0.2, "swipe": 0.2, "type": 0.25, "press": 0.25, "tap_text": 0.3, "back": 0.4}


class Fail(Exception):
    pass


class Blocked(Exception):
    pass


class Skip(Exception):
    pass


class Elsewhere(Exception):
    """the case has its own place to run (the emulator, the voice build, a release by hand, a real
    phone): listed as 在别处跑 apart from the run's counts, not as 跳过 here"""
    pass


# kinds that name where a case runs instead, in place()'s order; unmet, tally and counts_line read it
ELSEWHERE = {"jvm": "JVM", "release": "发版时", "manual": "真机或手工", "voice": "语音", "voicefun": "增强语音",
             "novoice": "没有语音包", "debug": "debug 包", "harmony": "鸿蒙",
             "ios": "iOS 的 XCUITest", "iosunit": "iOS 的 harness", "harmonyunit": "鸿蒙的 harness"}
# an ELSEWHERE kind that runs on this device after all; release,scripted only when UAT_BUILD=release
# voice,either: the enhanced pack's run (--voice-fun) runs it too
RUNS_HERE = {"harmony": lambda d, kinds: getattr(d, "platform", "android") == "harmony",
             "voice": lambda d, kinds: d.voice or ("either" in kinds and getattr(d, "voice_fun", False)),
             "voicefun": lambda d, kinds: getattr(d, "voice_fun", False),
             # a debug build's: the case imports the voice pack itself and drops it again (drop_voice)
             # voice_dirty: a voice pack left behind that drop_voice could not take away
             "novoice": lambda d, kinds: (not d.voice and not getattr(d, "voice_fun", False) and BUILD == "debug"
                                          and not getattr(d, "voice_dirty", False)),
             # Android's alone: the case on another platform has no such build
             "debug": lambda d, kinds: BUILD == "debug" or getattr(d, "platform", "android") != "android",
             "release": lambda d, kinds: "scripted" in kinds and BUILD == "release"}
# what a case in the .md with no script is registered as: tally reports each
NO_SCRIPT = "block:没有脚本"
# what a case with a **JVM** line and no script is registered as when no test carries its @Uat: tally reports each
NO_UAT_TEST = "jvm:没有 @Uat 测试"
# what tally reports a case with iosunit among its kinds as when no Swift test carries its // @Uat
NO_IOS_TEST = "iosunit:没有 @Uat 测试"
# the same for harmonyunit and the harness's .ets tests
NO_HARMONY_TEST = "harmonyunit:没有 @Uat 测试"
# a **JVM** line saying there is no JVM test: 「暂无」「没有」「无」 as a word of its own (「无障碍…」 names tests)
NO_JVM = re.compile(r"(暂无|没有|无)([（(。；;，,：:\s]|$)")


def jvm_line(line):
    """whether [line] of a uat/*.md is a **JVM** line naming JVM tests"""
    return line.startswith("- **JVM**") and not NO_JVM.match(line.split("：", 1)[-1])


# the platforms= a case may name; a case naming none runs on Android alone
PLATFORMS = {"android": "Android", "ios": "iOS", "harmony": "鸿蒙"}


def platforms_of(tag):
    """platforms= ("android,ios,harmony") as a tuple; None: Android alone"""
    names = tuple(tag.split(",")) if tag else ("android",)
    unknown = [p for p in names if p not in PLATFORMS]
    if unknown:
        raise ValueError(f"unknown platforms {unknown}, not one of {','.join(PLATFORMS)}")
    return names


# in a case's heading after its priority: its 预期 is decided whole by code all three platforms run, and tested there
SHARED_MARK = "[共用]"
HEAD_RE = re.compile(r"### (\S+) \[(P\d)\] (?:(\[共用\]) )?(.*)")

CASES = {}


class Case:
    def __init__(self, fn, id, base, page, mutates, clean, visual, needs, heavy=False, platforms=("android",), covers=()):
        self.fn, self.id, self.base, self.page, self.heavy = fn, id, base, page, heavy
        self.platforms, self.covers = platforms, covers
        self.mutates, self.clean, self.visual, self.needs = mutates, clean, visual, needs
        self.area = ""
        self.title = self.expect = ""

    def unmet(self, d):
        """(Skip or Blocked, why) when this device or build cannot run the case, else None: checked
        before the reset, so a case for the emulator or the voice build costs nothing elsewhere"""
        # first: a driver of another platform has none of the attributes the needs= below read
        if getattr(d, "platform", "android") not in self.platforms:
            return Elsewhere, f"别的平台：这条只在 {','.join(self.platforms)} 上跑（platforms=）"
        if not self.needs:
            return None
        kinds, why = self.needs.split(":", 1)
        kinds = kinds.split(",")
        if "skip" in kinds:
            return Skip, why
        if "block" in kinds:
            return Blocked, why
        for k in ELSEWHERE:
            if k not in kinds or RUNS_HERE.get(k, lambda d, kinds: False)(d, kinds):
                continue
            if k == "voice":
                why = ("正式包没有录音片段麦克风" if BUILD == "release" else
                       "这次导入的是增强语音包（--voice-fun）" if getattr(d, "voice_fun", False) else "这次没导入语音包（--no-voice）")
                return Elsewhere, f"{ELSEWHERE[k]}：{why}"
            if k == "voicefun":
                why = "正式包没有录音片段麦克风" if BUILD == "release" else "这次没导入增强语音包（uat.py run --voice-fun）"
                return Elsewhere, f"{ELSEWHERE[k]}：{why}"
            if k == "novoice":
                why = ("正式包导不进、删不掉语音包" if BUILD == "release" else
                       "前面一条留下的语音包没删掉" if getattr(d, "voice_dirty", False) else "这次导入了语音包（uat.py run --no-voice 时跑）")
                return Elsewhere, f"{ELSEWHERE[k]}：{why}"
            if k == "release":
                where = "发版时脚本跑（UAT_BUILD=release）" if "scripted" in kinds else "发版时手动"
                return Elsewhere, f"{where}：{why}"
            return Elsewhere, f"{ELSEWHERE[k]}：{why}"
        return None

    def heavy_here(self):
        """whether this run runs the case at all, before a device is picked: a heavy case that runs
        elsewhere goes with its group instead of waiting for every device to go idle"""
        where = place(self.needs)
        if where == "release":
            return "scripted" in self.needs.split(":", 1)[0].split(",") and BUILD == "release"
        return where == "device" or where == "debug" and BUILD == "debug"

    @property
    def group(self):
        return f"{self.base}·{self.page}" if self.page else self.base

    def order(self):
        # read-only first, then cases that need no learning, then ones that learn from their commits, last ones that change settings
        if not self.mutates:
            return 0
        if self.mutates == "learn":
            return 1 if self.clean else 2
        return 3


def case(id, base="B0", page=None, mutates=False, clean=False, visual=False, needs=None, heavy=False, platforms=None,
         covers=""):
    """mutates: False (no commit, nothing changed), "learn" (commits text the engine may learn
    from), True (changes settings, words, the system). clean: the case needs no learning before it.
    visual: part of the 预期 is only seen on a screenshot -> 待看图 unless a machine check failed.
    needs: "skip:<why>" / "block:<why>" when the emulator cannot run it at all; "voice:<why>" for the
    voice build only; "debug:<why>" what a release build cannot do (given by mark_debug to a case whose script
    does it; written by hand only where the script does not show it); "release:<why>" run by hand at a release ("release,scripted:<why>": scripted,
    run only when UAT_BUILD=release), "manual:<why>" on a real phone, "jvm:<tests>" asserted by JVM tests carrying its @Uat (`uat.py jvm`
    records it from those; the Class.method names, separated by 、, must each carry it too; a case with a **JVM** line and no
    script is registered so by load_scripts, its tests read off @Uat): those four are 在别处跑 where unmet, no reset. heavy: the case loads the host (a big
    lexicon compiled, an upgrade, the heap measured): run last, alone, with the other devices idle,
    so its load does not break the timing (long presses, quick taps) of a case beside it. platforms: "android,ios,harmony"
    where the case runs on those too; it may then use DRIVER_STEPS alone (platform_problems). covers: the ids of Android's cases a
    platform's own script shows there too, for the platform's part in `uat.py counts` (a script under the same id is
    Android's)."""
    platforms = platforms_of(platforms)
    if page is None:
        page = "设置" if base == "B0-设置" else "text"

    def deco(fn):
        # one id twice: the later would replace the earlier and its check would never run
        if id in CASES:
            raise ValueError(f"uat case {id} defined twice")
        CASES[id] = Case(fn, id, base, page, mutates, clean, visual, needs, heavy, platforms, tuple(covers.split()))
        return fn
    return deco


def parse_md(path):
    """{id: (title, base text, expected text, whether it has a **JVM** line)} from a uat/*.md"""
    out, cur = {}, None
    for line in open(path, encoding="utf-8"):
        m = HEAD_RE.match(line)
        if m:
            cur = m.group(1)
            if cur in out:
                raise ValueError(f"{path}: case {cur} written twice")
            out[cur] = [m.group(4).strip(), "", "", False]
        elif cur and line.startswith("- **前提**"):
            out[cur][1] = line.split("：", 1)[-1].strip()
        elif cur and line.startswith("- **预期**"):
            out[cur][2] = line.split("：", 1)[-1].strip()
        elif cur and jvm_line(line):
            out[cur][3] = True
    return out


_LOADING = threading.RLock()   # two device threads must not see a module half-executed


def script(stem):
    """another case script's module (its helpers), e.g. script("13-words"): loaded once, by
    load_scripts or here"""
    name = f"uat_{stem.replace('-', '_')}"
    with _LOADING:
        if name not in sys.modules:
            load_scripts(files=[f"{stem}.py"])
        return sys.modules[name]


def load_scripts(areas=None, files=None):
    with _LOADING:
        _load_scripts(areas, files)
        if not areas and not files:
            mark_debug(CASES.values())


def _load_scripts(areas, files):
    files = files or sorted(f for f in os.listdir(os.path.join(UAT, "scripts")) if re.match(r"\d\d-.*\.py$", f))
    for f in files:
        if areas and f[:2] not in areas:
            continue
        if f"uat_{f[:-3].replace('-', '_')}" in sys.modules:
            continue
        spec = importlib.util.spec_from_file_location(f"uat_{f[:-3].replace('-', '_')}",
                                                      os.path.join(UAT, "scripts", f))
        mod = importlib.util.module_from_spec(spec)
        sys.modules[spec.name] = mod   # a script may use another's helpers (uat_13_words …)
        before = set(CASES)

        def own():
            # the cases this file defined (not those of a script it loaded for its helpers meanwhile)
            return [cid for cid in set(CASES) - before if getattr(CASES[cid].fn, "__module__", None) == spec.name]
        try:
            spec.loader.exec_module(mod)
        except BaseException:
            sys.modules.pop(spec.name, None)   # not cached half-done: the next load retries,
            for cid in own():                  # its cases defined before it failed with it, not "defined twice"
                del CASES[cid]
            raise
        for cid in own():
            CASES[cid].area = f[:2]
        md = parse_md(os.path.join(UAT, f[:-3] + ".md"))
        for cid, (_, _, _, jvm) in md.items():
            if cid not in CASES:
                # a case with no **JVM** line and no script would not show in a run at all and look covered
                CASES[cid] = Case(lambda d: None, cid, "B0", "text", False, False, False,
                                  jvm_needs(cid) if jvm else NO_SCRIPT)
                CASES[cid].area = f[:2]
        for c in list(CASES.values()):
            if c.id in md:
                c.title, _, c.expect, _ = md[c.id]


# what a release build refuses: run-as (it is not debuggable) and the providers of app/src/debug
DEBUG_DOOR = re.compile(r"(?<![\w.-])run-as (?![\u4e00-\u9fff])|\.(uat\.idle|uat\.packs|voiceclip|rust\.engine|board(?= --method))\b")
DEBUG_URIS = {"RUST_URI": "RustEngineProbe", "PACK_URI": "PackImportProvider", "CLIP_URI": "VoiceClipProvider"}


def both_builds(fn):
    """a helper or a case that goes another way on a release build: a debug door in it makes no case a debug one"""
    fn.both_builds = True
    return fn


def _code_of(fn):
    """(the names fn's code uses, its strings but its docstring), the functions written in it too"""
    names, strings, codes = set(), set(), [(fn.__code__, fn.__doc__)]
    while codes:
        co, doc = codes.pop()
        names |= {*co.co_names, *co.co_freevars}
        for k in co.co_consts:
            if inspect.iscode(k):
                codes.append((k, k.co_consts[0] if k.co_flags & 0x4000000 and k.co_consts else None))
            else:
                strings |= {x for x in (k if isinstance(k, (tuple, frozenset)) else (k,)) if isinstance(x, str) and x != doc}
    return names, strings


def debug_door(fn, seen=None):
    """(why a release build cannot run fn, the function that goes through the door), looked for in fn and in what it
    calls: its script's helpers, this module's, a Device's steps, those of a script it asks for (script("14-settings"));
    None where it can"""
    seen = set() if seen is None else seen
    if fn in seen or getattr(fn, "both_builds", False):
        return None
    seen.add(fn)
    names, strings = _code_of(fn)
    if any(m and not m.group(1) for m in map(DEBUG_DOOR.search, strings)):
        return "正式包不能 run-as", fn.__name__
    if doors := sorted({DEBUG_URIS[n] for n in names if n in DEBUG_URIS} |
                       {m.group(1) for m in map(DEBUG_DOOR.search, strings) if m}):
        return f"正式包里没有 {'、'.join(doors)}", fn.__name__
    own = fn.__globals__
    spaces = [own, globals(), vars(Device)]
    spaces += [vars(own[n]) for n in names if inspect.ismodule(own.get(n)) and own[n].__name__.startswith("uat_")]
    spaces += [vars(script(s)) for s in strings if re.fullmatch(r"\d\d-[a-z0-9-]+", s)
               and os.path.exists(os.path.join(UAT, "scripts", f"{s}.py"))]
    for n in sorted(names):
        for space in spaces:
            if inspect.isfunction(f := space.get(n)) and (found := debug_door(f, seen)):
                return found
    return None


def mark_debug(cases):
    """needs= "debug:<why>" for each Android case with none whose script goes through a debug door (debug_door)"""
    for c in list(cases):   # a script asked for only now adds its cases
        if c.needs is None and "android" in c.platforms and (found := debug_door(c.fn)):
            c.needs = f"debug:{found[0]}" + ("" if found[1] == c.fn.__name__ else f"（{found[1]}）")


class Node:
    __slots__ = ("text", "desc", "rid", "cls", "pkg", "b", "checked", "focused", "a11y", "selected",
                 "clickable", "parent", "kids", "enabled", "scrollable", "wtype", "key", "alt", "actions", "hold", "state")

    def __init__(self, e, parent):
        # an empty field reports its hint as its text; fields.html's placeholder is zero-width spaces
        self.text = "" if e.get("hint") == "true" else (e.get("text") or "").replace("\u200b", "")
        self.desc = e.get("content-desc") or ""
        self.rid = (e.get("resource-id") or "").split("/")[-1]
        self.cls = (e.get("class") or "").split(".")[-1]
        self.pkg = e.get("package") or ""
        x0, y0, x1, y1 = map(int, re.findall(r"-?\d+", e.get("bounds") or "[0,0][0,0]"))
        self.b = (x0, y0, x1, y1)
        self.checked = e.get("checked") == "true"
        self.focused = e.get("focused") == "true"
        # the screen reader's focus: for 20-accessibility's TalkBack cases once they are scripted
        self.a11y = e.get("a11y-focused") == "true"
        self.selected = e.get("selected") == "true"
        self.clickable = e.get("clickable") == "true"
        self.enabled = e.get("enabled") == "true"
        self.scrollable = e.get("scrollable") == "true"
        # a key the canvas draws: its scene id and corner (Dumper's, from the node's extras); "" for others
        self.key = e.get("key") or ""
        self.alt = e.get("alt") or ""
        # custom accessibility actions by label (Dumper's), [] for none
        self.actions = [x for x in (e.get("actions") or "").split("|") if x]
        # TalkBack's words for a hold and the node's state (Dumper's, the state from API 30), "" for none
        self.hold = e.get("hold") or ""
        self.state = e.get("state") or ""
        self.parent, self.kids = parent, []

    @property
    def c(self):
        return ((self.b[0] + self.b[2]) // 2, (self.b[1] + self.b[3]) // 2)

    def walk(self):
        yield self
        for k in self.kids:
            yield from k.walk()

    def texts(self):
        return [n.text for n in self.walk() if n.text]

    def row(self):
        """the clickable ancestor (a preference row, a list item)"""
        n = self
        while n.parent is not None and not n.clickable:
            n = n.parent
        return n

    def __repr__(self):
        return f"<{self.cls} {self.text or self.desc or self.rid} {self.b}>"


class Screen:
    def __init__(self, xml):
        self.nodes = []
        root = ET.fromstring(xml[xml.index("<"):])

        def build(e, parent, wtype):
            for k in e:
                if k.tag == "node":
                    if k.get("visible") == "false":
                        continue
                    n = Node(k, parent)
                    n.wtype = wtype
                    self.nodes.append(n)
                    if parent:
                        parent.kids.append(n)
                    build(k, n, wtype)
                else:
                    build(k, parent, k.get("type", wtype))
        build(root, None, None)

    def ime(self):
        return [n for n in self.nodes if n.pkg == PKG and self._in_ime(n)]

    @staticmethod
    def _in_ime(n):
        if n.wtype is not None:
            # AccessibilityWindowInfo.TYPE_INPUT_METHOD: Dumper writes the number, `uiautomator dump --windows` the name
            return n.wtype in ("2", "TYPE_INPUT_METHOD")
        while n.parent is not None:
            n = n.parent
        return any(k.rid == "inputArea" for k in n.walk())

    def app(self):
        """nodes of the app window(s): not the keyboard, not the status bar"""
        return [n for n in self.nodes if n.pkg != "com.android.systemui" and not
                (n.pkg == PKG and self._in_ime(n))]

    def find(self, text=None, desc=None, rid=None, contains=None, where="app"):
        pool = self.app() if where == "app" else self.ime() if where == "ime" else self.nodes
        for n in pool:
            if text is not None and n.text != text:
                continue
            if desc is not None and n.desc != desc:
                continue
            if rid is not None and n.rid != rid:
                continue
            if contains is not None and contains not in n.text and contains not in n.desc:
                continue
            return n
        return None

    def texts(self, where="app"):
        pool = self.app() if where == "app" else self.ime() if where == "ime" else self.nodes
        return [n.text for n in pool if n.text] + [n.desc for n in pool if n.desc]


_DUMPER_LOCK = threading.Lock()


def build_dumper():
    """Dumper.java to a dex, once for all device threads (javac and d8 into one directory)"""
    dex = os.path.join(OUT, "dumper", "classes.dex")
    src = os.path.join(UAT, "tools", "Dumper.java")
    with _DUMPER_LOCK:
        if not os.path.exists(dex) or os.path.getmtime(dex) < os.path.getmtime(src):
            sdk = os.environ.get("ANDROID_HOME", os.path.expanduser("~/android_sdk"))
            jar = sorted(os.listdir(os.path.join(sdk, "platforms")))[-1]
            jar = os.path.join(sdk, "platforms", jar, "android.jar")
            d8 = os.path.join(sdk, "build-tools", sorted(os.listdir(os.path.join(sdk, "build-tools")))[-1], "d8")
            od = os.path.dirname(dex)
            os.makedirs(od, exist_ok=True)
            subprocess.run(["javac", "--release", "11", "-nowarn", "-cp", jar, "-d", od, src],
                           check=True, capture_output=True)
            subprocess.run([d8, "--min-api", "30", "--lib", jar, "--output", od,
                            os.path.join(od, "Dumper.class")], check=True, capture_output=True)
    return dex


# what a case may ask of the keyboard on any platform: a case tagged for more than Android asks nothing else
DRIVER_STEPS = ("type", "press", "space", "bksp", "enter", "cands", "pick", "preedit", "field_text", "expect_field",
                "clear", "shot", "open_field", "step")


class Driver:
    """one platform's hands on the keyboard: each of DRIVER_STEPS. Android's is Device; a platform's driver that
    cannot do a step yet blocks the case there, naming the platform"""
    platform = None
    NAME = None

    def _cannot(self, what):
        raise Blocked(f"{self.NAME} 的驱动还不会{what}")

    def type(self, keys, after=None):
        self._cannot(f"点键 {keys!r}")

    def press(self, name, n=1, after=None):
        self._cannot(f"点 {name} 键")

    def space(self):
        self.press("space")

    def bksp(self, n=1):
        self.press("bksp", n)

    def enter(self):
        self.press("enter")

    def cands(self, timeout=8, want=None):
        self._cannot("读候选栏")

    def pick(self, which, *, after=0.6):
        self._cannot(f"选候选 {which!r}")

    def preedit(self):
        self._cannot("读码行")

    def field_text(self):
        self._cannot("读输入框")

    def expect_field(self, want, timeout=3.0, msg=None):
        self._cannot("读输入框")

    def clear(self):
        self._cannot("清空输入框")

    def shot(self, region="kb", note=""):
        self._cannot("截图")

    def open_field(self, name):
        self._cannot(f"打开测试页的「{name}」框")

    def step(self, name):
        self._step = name

    # what Android's cases do with the screen, for the other platforms' drivers

    def long_pick(self, which):
        """the candidate [which] held: its menu's lines"""
        self._cannot(f"长按候选 {which!r}")

    def menu_tap(self, label):
        self._cannot(f"点菜单的「{label}」")

    def tap_key_at(self, key, fx, fy):
        """[key] tapped at (fx, fy) of its box, 0 its left or top edge and 1 its right or bottom"""
        self._cannot(f"点在 {key} 键的 ({fx}, {fy})")

    def hold_key(self, key, ms=900):
        self._cannot(f"长按 {key} 键")

    def bar_texts(self):
        """the texts on the candidate bar, whatever it shows"""
        self._cannot("读栏上的字")

    def menu_texts(self):
        """the lines of the menu open on the keyboard"""
        self._cannot("读键盘上的菜单")


class Device(Driver):
    platform, NAME = "android", "Android"

    def __init__(self, port, run=None, voice=True, voice_fun=False):
        self.port = str(port)
        # the voice pack imported, the clip microphone there (a debug build): the voice cases run here; the basic
        # pack's or, voice_fun, the enhanced one's (each pack's cases only with it)
        self.voice_fun = voice_fun and BUILD == "debug"
        self.voice = voice and not voice_fun and BUILD == "debug"
        self.serial = f"emulator-{self.port}"
        self._clips_in = set()   # the clips Device.say has written into the app's files
        self.run = run
        self.case = None
        self._webview = False   # the test page's browser found installed (open_page asks once)
        self._keys = None
        self._plugged = None   # the USB keyboard plugged in, as kb up/down left it; None: not known yet
        # unique page URLs across runs: WebView caches a URL it loaded before (heuristic freshness)
        self.reload_n = int(time.time() * 1000) * 10 + int(port) % 10
        self.page = None
        self.host = None   # the test host's extras while it is the field (open_host)
        self._step = None
        self.after_case = []
        # scrolled down since the last scroll to the top (tap_text); known to be at the top
        self._scrolled, self._at_top = False, False
        self._quiet_at = 0.0   # a read waits till then (owe)
        self.fwd = None        # the host port forwarded to Dumper while it runs (start_dumper)
        self._kb_at = None     # the keyboard's and its keys' bounds once settled (need_keyboard)
        self._tapped_on = None   # the screen's texts as tap_text tapped (goto waits for a change)

    def adb(self, *args, binary=False, check=False, timeout=60):
        r = subprocess.run(["adb", "-s", self.serial, *args], capture_output=True,
                           text=not binary, timeout=timeout)
        if check and r.returncode:
            raise Blocked(f"adb {' '.join(args)}: {(r.stderr or '')[:200]}")
        if args[0] == "push" and r.returncode == 0 and args[-1].startswith("/sdcard/Download/"):
            # push keeps the file's old time, which sorts it under all the others in the file picker
            self.sh(f"touch {shlex.quote(args[-1])}")
        return r.stdout

    def sh(self, cmd):
        return self.adb("shell", cmd)

    def dpx(self):
        """Pixels per dp, from the device's density."""
        return int(self.sh("wm density").split()[-1]) / 160

    def ime_touchable_region(self):
        """The input method window's touchable region from dumpsys input, as (left, top, right, bottom)
        rectangles: where a touch goes to the keyboard rather than the app under it"""
        for line in self.sh("dumpsys input").splitlines():
            if "InputMethod" in line and "touchableRegion=" in line and "InputMethodManager" not in line:
                part = line.split("touchableRegion=", 1)[1]
                # "[0,1370][100,1436]|[0,1436][1080,2340], ownerPid=…": rectangles as [l,t][r,b], joined by |
                return [tuple(map(int, m)) for m in re.findall(r"\[(-?\d+),(-?\d+)\]\[(-?\d+),(-?\d+)\]", part.split(" ", 1)[0])]
        return []

    def screen_h(self):
        """The screen's height in pixels in its natural (portrait) orientation, from wm size (an override wins); not the rotated height."""
        return int(self.sh("wm size").strip().splitlines()[-1].split()[-1].split("x")[1])

    def root(self, cmd):
        return self.sh(cmd)   # adbd runs as root (up)

    def kb(self, *args):
        """uat/tools/emu-keyboard.sh up|down|type …|key …|combo …: the script refuses anything but an
        emulator"""
        r = subprocess.run([os.path.join(UAT, "tools", "emu-keyboard.sh"), *args], capture_output=True,
                           text=True, env={**os.environ, "ANDROID_SERIAL": self.serial}, timeout=60)
        if r.returncode:
            raise Blocked(f"emu-keyboard.sh {' '.join(args)}: {(r.stderr or r.stdout).strip()[:200]}")
        self._keys = None
        if args[0] in ("up", "down"):
            self._plugged = args[0] == "up"
        return r.stdout

    def kb_plugged(self):
        """asked of the device once, then known from kb up/down (every field's focus asks)"""
        if self._plugged is None:
            self._plugged = "Test USB Keyboard" in self.sh("dumpsys input | grep -m1 'Test USB Keyboard'")
        return self._plugged

    def say(self, clip, wait=True, alongside=None):
        """dev/uat-out/voice-clips/<clip>.wav as what the debug build's clip microphone hears: written into
        the app's files once, then queued; the open talk (clip_mic() first) or the next reads it at the
        microphone's pace. clip: a name, or a list of names and pauses in ms ("a", 800, "b"). wait=False:
        returns at once. alongside: a device command started in the background in the same shell just
        before the queueing and waited for (begun after it, it could miss the clip's start)"""
        parts = [clip] if isinstance(clip, str) else list(clip)
        secs = 0.0
        for c in parts:
            if isinstance(c, (int, float)):
                secs += c / 1000
                continue
            f = os.path.join(CLIPS, f"{c}.wav")
            if not os.path.exists(f):
                raise Blocked(f"没有 {f}：先跑 uat/tools/voice-clips.py")
            with wave.open(f) as w:
                secs += w.getnframes() / w.getframerate()
            if c not in self._clips_in:
                with open(f, "rb") as src:
                    r = subprocess.run(["adb", "-s", self.serial, "shell", f"content write --uri {CLIP_URI}/{c}.wav"],
                                       stdin=src, capture_output=True, text=True, timeout=60)
                if r.returncode or "Exception" in r.stdout + r.stderr:
                    raise Blocked(f"片段麦克风写不进 {c}.wav（debug 包？）：{(r.stdout + r.stderr).strip()[:120]}")
                self._clips_in.add(c)
        arg = ",".join(str(int(c)) if isinstance(c, (int, float)) else f"{c}.wav" for c in parts)
        # the clips' time counted from the queueing, not the shell's return: the lift came after the clip began
        t0 = time.time()
        if alongside:
            out = self.adb("shell", f"({alongside}) & sleep 0.2; content call --uri {CLIP_URI} --method queue "
                           f"--arg '{arg}'; wait", timeout=120)
            if not re.search(r"state=(.*?)}", out):
                raise Blocked(f"片段麦克风不应答（debug 包？）：{out.strip()[:120]}")
        else:
            self.clip_call("queue", arg)
        p = ClipPlay(self, secs, t0)
        if wait:
            p.wait(secs + 30)
        return p

    def clip_call(self, method, arg=None):
        """VoiceClipProvider's method (queue, on, clear, state): its state line"""
        out = self.sh(f"content call --uri {CLIP_URI} --method {method}" + (f" --arg '{arg}'" if arg is not None else ""))
        m = re.search(r"state=(.*?)}", out)
        if not m:
            raise Blocked(f"片段麦克风不应答（debug 包？）：{out.strip()[:120]}")
        return m.group(1)

    def clip_mic(self):
        """every talk from here hears the clips Device.say queues, not the microphone (the app's
        process restarted, pm clear: off again, and the files gone)"""
        self._clips_in = set() if "on=false" in self.clip_call("state") else self._clips_in
        # cleared first: nothing an earlier case left queued is heard in this one
        self.clip_call("clear")
        self.clip_call("on")

    # the dump server (Dumper.java) keeps one UiAutomation connection open
    def start_dumper(self):
        dex = build_dumper()
        self.stop_dumper()
        self.adb("push", dex, "/data/local/tmp/uat-dumper.dex")
        pid = self.sh("CLASSPATH=/data/local/tmp/uat-dumper.dex nohup app_process / Dumper 9301 "
                      ">/data/local/tmp/uat-dumper.log 2>&1 & echo $!").strip()
        self.sh(f"echo {pid} > /data/local/tmp/uat-dumper.pid")
        self.fwd = 9300 + int(self.port) - 5555
        self.adb("forward", f"tcp:{self.fwd}", "tcp:9301")
        for _ in range(30):
            if "ready" in self.sh("cat /data/local/tmp/uat-dumper.log"):
                return True
            time.sleep(0.2)
        return False

    def stop_dumper(self):
        pid = self.sh("cat /data/local/tmp/uat-dumper.pid 2>/dev/null").strip()
        if pid.isdigit():
            self.sh(f"kill {pid}; rm -f /data/local/tmp/uat-dumper.pid")
        self.fwd = None

    def _fast_dump(self):
        import socket
        with socket.create_connection(("127.0.0.1", self.fwd), timeout=10) as so:
            buf = b""
            while True:
                x = so.recv(1 << 16)
                if not x:
                    break
                buf += x
        return buf.decode("utf-8")

    def owe(self, kind, after):
        """after a touch slept PAUSE[kind] (after is None: the default): the rest of the old pause is
        owed by the next read"""
        if after is None:
            self._quiet_at = max(self._quiet_at, time.time() + OLD[kind] - PAUSE[kind])

    def settle(self):
        """sleep what the last touches owe; every read of the screen (a dump or a screenshot) first"""
        wait = self._quiet_at - time.time()
        if wait > 0:
            time.sleep(wait)

    def screen(self):
        self.settle()
        if self.fwd:
            for _ in range(3):
                try:
                    x = self._fast_dump()
                    if "<hierarchy" in x:
                        return Screen(x)
                except OSError:
                    pass
                time.sleep(0.3)
            if self.start_dumper():
                try:
                    x = self._fast_dump()
                    if "<hierarchy" in x:
                        return Screen(x)
                except OSError:
                    pass
            self.stop_dumper()   # the slow way from here on
        # `uiautomator dump` lacks Dumper's hint/visible attributes, so checks on those are unreliable here
        for _ in range(4):
            x = self.adb("exec-out", "sh", "-c",
                         "uiautomator dump --windows /sdcard/w.xml >/dev/null && cat /sdcard/w.xml")
            if "<hierarchy" in x:
                return Screen(x)
            time.sleep(0.5)
        raise Blocked("uiautomator dump failed")

    @both_builds
    def idle(self, timeout=10):
        """wait till the debug build reports idle (UatIdleProvider: no fcitx job or background work,
        the main queue empty) twice running: a key `input` may not have arrived at the first.
        A release build is taken as idle; a debug build still busy at timeout reads anyway. A query
        with no answer (adb error, provider not yet published) is not idle: tried again"""
        if BUILD == "release":
            return
        self.settle()
        # both reads in one shell: each adb shell plus content's app_process costs about a second
        q = f"content query --uri content://{PKG}.uat.idle"
        end = time.time() + timeout
        while time.time() < end:
            if self.sh(f"{q}; sleep 0.1; {q}").count("idle=1") >= 2:
                return
            time.sleep(0.1)

    def candidates(self, s=None):
        s = s or self.screen()
        bar = s.find(rid="candidate_view", where="ime")
        if not bar:
            return []
        out = []
        for item in sorted(bar.kids, key=lambda n: n.b[0]):
            t = [n.text for n in item.walk() if n.text]
            out.append(t[0] if t else "")
        return out

    def code_row(self, s=None):
        """the composing row's text (its left part, code_row_text), None when it is not up. The id is
        looked for first: the syllable strip beside it (code_row_syllables) scrolls too"""
        s = s or self.screen()
        kb = s.find(rid="keyboard_view", where="ime")
        # a layout's horizontal scroll column sits inside the keys' view
        return s.find(rid="code_row_text", where="ime") or \
            next((n for n in s.ime() if n.cls == "HorizontalScrollView" and not (kb and n.b[1] >= kb.b[1])), None)

    def preedit(self, s=None):
        row = self.code_row(s)
        t = row.texts() if row else []
        return t[0] if t else ""

    def syllables(self, s=None):
        """the syllable strip on the composing row's right (the 14 keys), left to right: [] when hidden"""
        s = s or self.screen()
        strip = s.find(rid="code_row_syllables", where="ime")
        if not strip:
            return []
        return [n.text for n in sorted(strip.walk(), key=lambda n: n.b[0]) if n.text]

    def syllable_tap(self, text, s=None):
        """tap the syllable [text] on the strip"""
        s = s or self.screen()
        strip = s.find(rid="code_row_syllables", where="ime")
        n = next((n for n in strip.walk() if n.text == text), None) if strip else None
        if not n:
            raise Blocked(f"音节条上没有 {text}：{self.syllables(s)}")
        self.tap(n.c, 0.6)

    def field(self, s=None):
        """the focused input field (a web field or the app's own EditText), None when none"""
        s = s or self.screen()
        for n in s.app():
            if n.focused and "Edit" in n.cls and n.rid != "url_field":
                return n
        return None

    def field_text(self, s=None):
        f = self.field(s)
        return f.text if f else None

    def wait(self, pred, timeout=20, step=0.3, what="the screen"):
        end = time.time() + timeout
        s = None
        while time.time() < end:
            s = self.screen()
            r = pred(s)
            if r:
                return r
            time.sleep(step)
        raise Blocked(f"timed out waiting for {what}")

    def step(self, name):
        """name the stage a long case is in: a failure or block from here on says which step it was
        (a merged case keeps every check of the cases merged into it, so its message must say where)"""
        self._step = name

    def expect_field(self, want, timeout=3.0, msg=None):
        """the focused field's text, polled until it is want (a str, or a predicate on the text) or
        timeout: instead of a fixed sleep before reading it. Fail with msg (its literal "{got}" is
        replaced by the text there at the end), or with what was there"""
        ok = want if callable(want) else (lambda t: t == want)
        self.idle()
        end = time.time() + timeout
        while True:
            got = self.field_text()
            # no focused field is not an empty one: the focus gone or the keyboard closed fails
            if got is not None and ok(got):
                return got
            if time.time() >= end:
                if got is None:
                    raise Fail("没有获得焦点的输入框")
                # msg may name what was there as {got}: read at the failure, not before the wait
                raise Fail(msg.replace("{got}", got) if msg else
                           f"框里是「{got}」，不是「{want}」" if isinstance(want, str) else f"框里是「{got}」")
            time.sleep(0.15)

    def wait_text(self, text, timeout=15, where="app", contains=False):
        return self.wait(lambda s: s.find(contains=text, where=where) if contains
                         else s.find(text=text, where=where) or s.find(desc=text, where=where),
                         timeout, what=f"「{text}」")

    def tap(self, xy, after=None, owe="tap"):
        self.sh(f"input tap {xy[0]} {xy[1]}")
        # PAUSE of its own kind: tap_text's default is its own 0.3 s, and only a default after owes OLD's rest
        time.sleep(PAUSE[owe or "tap"] if after is None else after)
        if owe:
            self.owe(owe, after)

    def taps(self, points, gap=0.05, after=None, owe="taps"):
        """owe, here and in tap and tap_text: the PAUSE/OLD kind the touch sleeps and owes, or None
        when the caller polls for what the touch brings"""
        cmd = f"; sleep {gap}; ".join(f"input tap {x} {y}" for x, y in points)
        if cmd:
            self.sh(cmd)
        time.sleep(PAUSE[owe or "taps"] if after is None else after)
        if owe:
            self.owe(owe, after)

    def swipe(self, a, b, ms=300, after=None):
        self.sh(f"input swipe {a[0]} {a[1]} {b[0]} {b[1]} {ms}")
        self._at_top = False   # a script's own swipe may have scrolled the page; scroll() sets it after
        time.sleep(PAUSE["swipe"] if after is None else after)
        self.owe("swipe", after)

    def hold(self, xy, ms):
        self.swipe(xy, xy, ms)

    def tap_drift(self, xy, dx=2, dy=1, ms=60, after=None):
        """a tap whose finger moves (dx, dy) before the lift, all in one input swipe: DOWN, a few
        MOVE, UP within ms, short of a long press. input tap sends DOWN and UP alone"""
        self.swipe(xy, (xy[0] + dx, xy[1] + dy), ms, after=after)

    def touch(self, *steps):
        """('down', x, y) / ('move', x, y) / ('up', x, y) / ('sleep', s), one shell; the finger can
        stay down across a dump when split into calls"""
        parts = []
        for st in steps:
            if st[0] == "sleep":
                parts.append(f"sleep {st[1]}")
            else:
                parts.append(f"input motionevent {st[0].upper()} {st[1]} {st[2]}")
        self.sh("; ".join(parts))

    def visible(self, text, s, where="app", contains=False):
        """a node with this text whose centre is inside all its ancestors (not scrolled under a bar)"""
        pool = s.app() if where == "app" else s.ime() if where == "ime" else s.nodes
        # an edge-to-edge page (API 35+) scrolls rows under the navigation bar or taskbar: a tap there is the bar's
        nav = [m.b[1] for m in s.nodes if m.pkg != PKG and m.rid in ("back", "home", "recent_apps")]
        under = min(nav) if nav and where == "app" else None
        found = []
        for n in pool:
            if not (contains and (text in n.text or text in n.desc) or
                    not contains and (n.text == text or n.desc == text)):
                continue
            x, y = n.c
            a, ok = n.parent, n.b[2] > n.b[0] and n.b[3] > n.b[1]
            while a is not None and ok:
                ok = a.b[0] <= x < a.b[2] and a.b[1] <= y < a.b[3]
                if a.cls in ("RecyclerView", "ListView", "ScrollView") and ok:
                    ok = a.b[1] + 20 <= y < a.b[3] - 20
                a = a.parent
            if ok and (under is None or y < under):
                found.append(n)
        # a category header and its row can share a title (词库与短语 → 用户词库): prefer the clickable one
        def tappable(n):
            a = n
            for _ in range(3):
                if a is None:
                    return False
                if a.clickable:
                    return True
                a = a.parent
            return False
        return next((n for n in found if tappable(n)), found[0] if found else None)

    def tap_text(self, text, where="app", contains=False, scroll=True, after=None, owe="tap_text"):
        """owe=None: the caller polls for what the tap brings (goto, choose), no old pause owed"""
        s = self.screen()
        n = self.visible(text, s, where, contains)
        if not n and scroll:
            # a fresh page is at its top already, so look down first; a page come back to scrolled is found by top-and-down after
            if self._scrolled:
                self.scroll_top()
            n, s = self._scan_down(text, where, contains)
            if not n and not self._at_top:
                self.scroll_top()
                n, s = self._scan_down(text, where, contains)
            end = time.time() + 1.5
            # a row a choice above it had put in anew fades in, not on screen to a reader till then; a page that does
            # not scroll was looked through sooner
            while not n and time.time() < end:
                time.sleep(0.15)
                s = self.screen()
                n = self.visible(text, s, where, contains)
        if n:
            # what was on screen as it was tapped (the screen it was found on): goto waits for a change from this
            self._tapped_on = s.texts()
            # owe=None sleeps tap_text's pause still (nothing owed: the caller polls)
            self.tap(n.c, after if owe or after is not None else PAUSE["tap_text"], owe=owe)
            self._at_top = False
            return n
        raise Blocked(f"no 「{text}」 on screen")

    def _scan_down(self, text, where, contains):
        """(the node, the screen it is on), scrolling down to it; (None, the last screen) when not there"""
        s = None
        for _ in range(10):
            s = self.screen()
            n = self.visible(text, s, where, contains)
            if n or not self.scroll(s):
                return n, s
        return None, s

    def scroll(self, s=None, up=False):
        """scroll the app's biggest scrollable list one screen; False when it did not move"""
        s = s or self.screen()
        lists = [n for n in s.app() if n.scrollable]
        if not lists:
            return False
        n = max(lists, key=lambda n: (n.b[2] - n.b[0]) * (n.b[3] - n.b[1]))
        x0, y0, x1, y1 = n.b
        # the list's end can move by its bottom padding with no new text, and a row from under the bar has moved
        def seen(s):
            return [(n.text, n.b) for n in s.app() if n.text]
        before = seen(s)
        a, b = (x1 // 2, y0 + (y1 - y0) * 3 // 4), (x1 // 2, y0 + (y1 - y0) // 5)
        self.swipe(b if up else a, a if up else b, 400, after=0.6)
        moved = seen(self.screen()) != before
        if moved:
            self._scrolled, self._at_top = not up, False
        return moved

    def scroll_top(self):
        for _ in range(10):
            if not self.scroll(up=True):
                break
        self._scrolled, self._at_top = False, True

    def all_texts(self):
        """texts of the whole scrolling page, top to bottom, scrolling down to its end"""
        self.scroll_top()
        seen = []
        for _ in range(12):
            s = self.screen()
            for t in s.texts():
                if t not in seen:
                    seen.append(t)
            if not self.scroll(s):
                break
        return seen

    def keys(self, refresh=False):
        """label -> centre, from the keyboard on screen: a letter key by its letter, the others by
        name: space bksp shift enter globe , . 符 123 (and the nine keys' digits). A canvas-drawn key
        is one node (label as text, corner and scene id as Node.alt, Node.key), found by its id too
        (`q`, `backspace`)"""
        if self._keys and not refresh:
            return self._keys
        kb = self.need_keyboard()
        names = {"button_space": "space", "button_backspace": "bksp", "button_caps": "shift",
                 "button_return": "enter", "button_lang": "globe", "button_comma": ",",
                 "button_period": ".", "button_confirm": "enter"}
        k = {}
        ids = []
        for n in kb.walk():
            if not n.clickable:
                continue
            if n.key:
                ids.append((n.key, n.c))
            if n.rid in names:
                k[names[n.rid]] = n.c
                continue
            byd = {"退格": "bksp", "切换语言": "globe", "Shift": "shift", "大小写": "shift"}
            if n.desc in byd or n.desc.startswith("空格"):
                k.setdefault(byd.get(n.desc, "space"), n.c)
                continue
            t = [m.text for m in n.walk() if m.text] + ([n.alt] if n.alt else [])
            if t and t[0] not in k:
                k[t[0].lower()] = n.c
            for x in t[1:]:   # the nine keys: "ABC" over "2"; a table's roots over their letter (日 over a)
                if len(x) == 1 and (x.isdigit() or "a" <= x <= "z"):
                    k.setdefault(x, n.c)
        # the scene's ids last: an alias only where no label or name took it
        for key, c in ids:
            k.setdefault(key, c)
        self._keys = k
        return k

    def held(self, key):
        """[key] (a node of the keyboard) held: the texts shown the while, outside the keyboard's own keys; let
        go where it went down (its first typed, if any)"""
        kb = self.need_keyboard()
        on_keys = {t for n in kb.walk() if n.clickable for t in n.texts()}
        self.touch(("down", *key.c), ("sleep", 0.9))
        shown = [n.text for n in self.screen().nodes if n.text and not n.clickable and n.text not in on_keys]
        self.touch(("up", *key.c))
        time.sleep(0.5)
        return shown

    def face(self, *texts):
        """the keyboard's key whose face is one of [texts]"""
        kb = self.need_keyboard()
        n = next((n for n in kb.walk() if n.clickable and n.texts() and n.texts()[0] in texts), None)
        check(n is not None, f"键盘上没有 {texts[0]}")
        return n

    def need_keyboard(self, timeout=20):
        """our keyboard's view, waited for. Not up after a few seconds (the system may fall back to
        LatinIME after a `pm clear`, or the field lost the request): ours set again and the field
        tapped, once. Blocked with what was current, so a log tells a lost keyboard from a dead process"""
        # the window slides up: settled once its bounds and each key's read the same twice, or are where they last
        # settled. The view's alone do not tell: read node by node while it slides, one key's can be off the screen
        kb = [self._kb_at] if self._kb_at else []

        def up(s):
            v = s.find(rid="keyboard_view", where="ime")
            at = v and (v.b, *(n.b for n in v.walk() if n.clickable))
            settled = v is not None and kb == [at]
            kb[:] = [at] if v else []
            if settled:
                self._kb_at = at
            return v if settled else None
        try:
            return self.wait(up, min(6, timeout), what="the keyboard")
        except Blocked:
            pass
        diag = ""
        if self.sh("settings get secure default_input_method").strip() != IME:
            try:
                ensure_ime(self)
            except Blocked as e:   # its own block would hide what is said below
                diag = f"；{e}"
        f = self.field()
        if f:
            # open_page's point: a tall field's text keeps its cursor at the end
            self.tap((f.b[2] - 40, f.b[3] - 25) if f.b[3] - f.b[1] > 150 else f.c, 0.5)
        kb.clear()   # bounds from before the tap do not count as the first of two
        self._kb_at = None
        try:
            return self.wait(up, max(1, timeout - 6), what="the keyboard")
        except Blocked:
            cur = self.sh("settings get secure default_input_method").strip().split("/")[0]
            alive = bool(self.sh(f"pidof {PKG}").strip())
            raise Blocked(f"timed out waiting for the keyboard（当前输入法 {cur}，进程{'在' if alive else '不在'}，"
                          f"前台 {self.top_activity().split('/')[-1]}{diag}）")

    def key_node(self, label, s=None):
        s = s or self.screen()
        kb = s.find(rid="keyboard_view", where="ime")
        for n in kb.walk() if kb else []:
            if n.clickable:
                t = [m.text for m in n.walk() if m.text]
                if t and (t[0].lower() == label or label.isdigit() and label in t[1:]):
                    return n
        return None

    def type(self, keys, after=None):
        """tap letters (and , . on the bottom row); ' ' is the space key"""
        # the keys read afresh: one-handed, floating, a panel or another layout move them
        k = self.keys(refresh=True)
        pts = []
        for ch in keys:
            name = "space" if ch == " " else ch
            if name not in k:
                k = self.keys(refresh=True)
                if name not in k:
                    raise Blocked(f"no key {ch!r}")
            pts.append(k[name])
        self.taps(pts, after=after, owe="type")

    def glide(self, word, nine=False, after=0.8):
        """a finger over the word's keys without lifting (input motionevent moves, ~6 per hop);
        nine: over the nine keys' digit keys"""
        k = self.keys(refresh=True)
        digit = {c: dg for dg, ls in zip("23456789", ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wxyz"])
                 for c in ls}
        pts = []
        for c in word.lower():
            p = k[digit[c]] if nine else k[c]
            if not pts or pts[-1] != p:
                pts.append(p)
        self.touch(*path_steps(pts), ("up", *pts[-1]))
        time.sleep(after)

    def press(self, name, n=1, after=None):
        k = self.keys(refresh=True)
        if name not in k:
            k = self.keys(refresh=True)
        if name not in k:
            raise Blocked(f"no key {name}")
        self.taps([k[name]] * n, after=after, owe="press")

    def space(self):
        self.press("space")

    def bksp(self, n=1):
        self.press("bksp", n)

    def enter(self):
        self.press("enter")

    def cands(self, timeout=8, want=None):
        """the candidate bar, waiting for it to show (and, with want, to contain want), once the
        input method is idle"""
        self.idle()
        end = time.time() + timeout
        c = []
        while time.time() < end:
            c = self.candidates()
            if c and (want is None or any(want in x for x in c)):
                return c
            time.sleep(0.3)
        if want is not None:
            self.evidence(f"要 {want}，候选是 {c}")
        return c

    def evidence(self, note):
        """what tells a tap the keyboard never got from one it got and did not type, kept till the case ends: many a
        miss is meant, so only a failed case's last is written (kept_evidence)"""
        # the dispatcher keeps its last few events only: read now; the log keeps them till the case ends
        queue = self.sh("dumpsys input | grep -A60 RecentQueue")
        self._evidence = f"{note}\npreedit: {self.preedit()}\n\n{queue}"

    def end_screen(self):
        """what the screen showed as the case failed, into the run's directory (kept by a rerun): the picture, and the
        nodes with their places"""
        stem = os.path.join(self.run.dir if self.run else OUT, f"{self.case.id if self.case else 'typed'}-{datetime.datetime.now():%H%M%S}-end")
        with open(f"{stem}.png", "wb") as f:
            f.write(self.adb("exec-out", "screencap", "-p", binary=True))
        write_atomic(f"{stem}.txt", "\n".join(f"{n!r} {n.pkg} {n.wtype}" for n in self.screen().nodes if n.text or n.desc or n.rid))

    def kept_evidence(self):
        """end_screen; the last miss's evidence and the log, into the run's directory"""
        self.end_screen()
        if not getattr(self, "_evidence", None):
            return
        pids = "".join(f"| {p} " for p in self.sh(f"pidof {PKG}").split())
        log = self.sh(f"logcat -d -v threadtime -t 8000 | grep -E \"InputDispatcher|InputMethod' publisher{pids}\"")
        where = self.run.dir if self.run else OUT
        name = f"{self.case.id if self.case else 'typed'}-{datetime.datetime.now():%H%M%S}.txt"
        write_atomic(os.path.join(where, name), f"{self._evidence}\n{log}")
        self._evidence = None

    def all_cands(self, pages=1):
        """the bar and the expanded list's first pages, the list closed again"""
        self.idle()
        s = self.screen()
        bar = self.candidates(s)
        b = s.find(desc="展开候选词列表", where="ime")
        if b:
            self.tap(b.c, 0.6)
        elif not s.find(rid="expanded_candidate_view", where="ime"):   # not already open
            return bar
        more = []
        for i in range(pages):
            s = self.screen()
            grid = s.find(rid="expanded_candidate_view", where="ime")
            more += [n.text for n in (grid.walk() if grid else []) if n.text and n.cls == "TextView"
                     and n.text not in more]
            nxt = s.find(desc="更多候选词", where="ime")
            if i + 1 < pages and nxt:
                self.tap(nxt.c, 0.5)
            else:
                break
        c = s.find(desc="隐藏候选词列表", where="ime")
        if c:
            self.tap(c.c, 0.5)
        return self.candidates(s) + more

    def preedit_glyphs(self):
        """x spans of the glyphs drawn in the composing row (from a screenshot), and the row's y"""
        from PIL import Image
        row = self.code_row()
        if not row:
            raise Blocked("no composing row")
        im = Image.open(io.BytesIO(self.adb("exec-out", "screencap", "-p", binary=True))).convert("L")
        x0, y0, x1, y1 = row.b
        bg = im.getpixel((x1 - 3, y0 + 3))
        ink = [any(abs(im.getpixel((x, y)) - bg) > 90 for y in range(y0 + 4, y1 - 4)) for x in range(x0, x1)]
        spans, start = [], None
        for i, v in enumerate(ink + [False]):
            if v and start is None:
                start = i
            elif not v and start is not None:
                spans.append((x0 + start, x0 + i - 1))
                start = None
        return spans, (y0 + y1) // 2

    def _grid_pick(self, which, after, pages=10):
        """the open expanded list: which on this page, then the pages after it, then before it"""
        def hit(s2):
            grid = s2.find(rid="expanded_candidate_view", where="ime")
            for n in (grid.walk() if grid else []):
                if n.cls == "TextView" and (n.text == which or n.text.split(" ", 1)[0] == which):
                    return n
            return None
        for step in ("更多候选词", "上一页候选词"):
            for _ in range(pages):
                s2 = self.screen()
                n = hit(s2)
                if n:
                    self.tap(n.c, after)
                    return n.text
                b = s2.find(desc=step, where="ime")
                if not b or not b.enabled:
                    break
                self.tap(b.c, 0.5)
        return None

    def pick(self, which, s=None, after=0.6):
        """tap a candidate: by 1-based position or by text (exact first, then prefix). The expanded
        list counts too: after a pick from it while more is left to convert, the list stays open
        (the bar's button then reads 隐藏候选词列表), so an open list is searched, and paged"""
        s = s or self.screen()
        bar = s.find(rid="candidate_view", where="ime")
        is_open = bool(s.find(rid="expanded_candidate_view", where="ime"))
        if not bar and not is_open:
            raise Fail("no candidates to pick from")
        items = sorted(bar.kids, key=lambda n: n.b[0]) if bar else []
        if isinstance(which, int):
            if which > len(items):
                raise Fail(f"no candidate {which}: {self.candidates(s)}")
            self.tap(items[which - 1].c, after)
            return (items[which - 1].texts() or [""])[0]
        for it in items:
            t = (it.texts() or [""])[0]
            if t == which or t.split(" ", 1)[0] == which:
                self.tap(it.c, after)
                return t
        if not is_open:   # further along: open the expanded list
            b = s.find(desc="展开候选词列表", where="ime")
            if b:
                self.tap(b.c, 0.6)
                is_open = True
        if is_open:
            got = self._grid_pick(which, after)
            if got is not None:
                return got
            c = self.screen().find(desc="隐藏候选词列表", where="ime")
            if c:
                self.tap(c.c, 0.5)
        raise Fail(f"「{which}」 not in candidates {self.candidates(s)}")

    def long_pick(self, which, s=None):
        """long-press a candidate; returns the menu's texts"""
        s = s or self.screen()
        bar = s.find(rid="candidate_view", where="ime")
        items = sorted(bar.kids, key=lambda n: n.b[0]) if bar else []
        it = None
        if isinstance(which, int):
            it = items[which - 1] if which <= len(items) else None
        else:
            it = next((i for i in items if (i.texts() or [""])[0] == which), None)
        if not it:
            raise Fail(f"no candidate {which}: {self.candidates(s)}")
        self.hold(it.c, 900)
        end = time.time() + 4
        while time.time() < end:
            s = self.screen()
            if any(n.wtype not in (None, "2") and n.pkg == PKG for n in s.nodes) or \
                    s.find(contains="不再显示", where="all"):
                break
            time.sleep(0.3)
        return s.texts(where="all")

    def toolbar(self, s=None):
        """the bar above the keys shows the toolbar (no candidates, no preedit)"""
        s = s or self.screen()
        return bool(s.find(desc="展开工具栏", where="ime")) and not self.candidates(s)

    def clear(self):
        """empty the composing text and the field: backspace while there is something"""
        for _ in range(6):
            s = self.screen()
            c = s.find(desc="隐藏候选词列表", where="ime")
            if c:
                self.tap(c.c, 0.5)
                s = self.screen()
            p, t = self.preedit(s), self.field_text(s) or ""
            if not p and not t:
                return
            # committed text alone: reload the page instead of backspacing, as a backspace right after a commit unlearns it
            top = self.top_activity()
            on_page = self.page and "webview_shell" in top or self.host is not None and "TypingHostActivity" in top
            if not p and on_page:
                break
            if "|" in p:   # the cursor inside the composing row: backspace stops at its start
                break
            if p and on_page:
                # the composing text only, a key at a time: a backspace past it takes the commit back
                for _ in range(40):
                    self.press("bksp", 1, after=0.15)
                    if not self.preedit():
                        break
                continue
            self.press("bksp", min(len(p) + len(t) + 1, 40), after=0.3)
        if self.page or self.host is not None:
            if self.page:
                self.open_page(self.page)
            else:
                open_host(self, **self.host)
            if not self.preedit() and not self.field_text():
                return
        raise Blocked("could not empty the field")

    def testbed(self, page=""):
        """the testbed app (:testbed, uat/TESTBED.md) at one page ("" its list): installed from its
        built APK where missing (emulators start from a read-only snapshot without it), or Blocked"""
        if "package:" not in self.sh(f"pm path {TESTBED}"):
            apk = testbed_apk()
            if not apk:
                raise Blocked("没装输入测试台：./gradlew :testbed:assembleDebug")
            self.adb("install", "-r", apk, check=True, timeout=600)
        extra = f" --es page {shlex.quote(page)}" if page else ""
        self.sh(f"am start -W -n {TESTBED}/.MainActivity{extra}")
        self.page = None  # else soft_reset takes the testbed's field for the test page's

    def testbed_state(self):
        """the testbed's native fields on screen: {name: {text, selStart, selEnd, compStart, compEnd,
        focused, batch, connections, hint, desc}} (its debug build's StateProvider; compStart -1: nothing
        composing). Read again while a field is inside the IME's batch edit (batch > 0): half an edit"""
        for _ in range(TESTBED_READS):
            r = subprocess.run(["adb", "-s", self.serial, "shell", f"content query --uri content://{TESTBED}.state"],
                               capture_output=True, text=True, timeout=60)
            out = r.stdout
            i = out.find("json=")
            if i < 0:
                raise Blocked(f"输入测试台的状态读不到：{(out.strip() + ' ' + r.stderr.strip())[:300]}")
            fields = {f["name"]: f for f in json.loads(out[i + 5:].strip())}
            if not any(f.get("batch", 0) > 0 for f in fields.values()):
                return fields
            time.sleep(0.1)
        raise Blocked(f"输入测试台：读了 {TESTBED_READS} 次，输入法的批量编辑还没结束")

    def open_field(self, name):
        self.open_page(name)

    def open_page(self, page="text"):
        """the test page showing one field, tapped: the keyboard is up"""
        if not self._webview:
            self._webview = "package:" in self.sh("pm path org.chromium.webview_shell")
        if not self._webview:
            raise Blocked("这台没有测试页的浏览器（webview_shell 要 API 34+）")
        ensure_fixtures(self)
        self.reload_n += 1
        url = f"http://127.0.0.1:8000/fields.html?r={self.reload_n}#{page}"
        self.sh(f"am start -a android.intent.action.VIEW -d '{url}' -n {BROWSER}")
        # coming from another app the browser's window slides in, so bounds must read the same twice before the tap
        last = []

        def ready(s):
            if not page_loaded(self, s):
                return None
            for n in s.app():
                if n.cls == "EditText" and n.pkg == "org.chromium.webview_shell" and n.rid != "url_field":
                    settled = last == [n.b]
                    last[:] = [n.b]
                    return n if settled else None
        try:
            f = self.wait(ready, 20, what="the test page")
        except Blocked:   # seen once after the system file picker: the browser did not come back
            self.sh(f"am force-stop org.chromium.webview_shell; am start -a android.intent.action.VIEW "
                    f"-d '{url}' -n {BROWSER}")
            f = self.wait(ready, 20, what="the test page")
        for i in range(3):
            if i:   # where the field is now, not where it was on the first try
                f = self.wait(ready, 10, what="the test page")
            # near the field's bottom-right corner: in a field with text the cursor lands at its end
            at = (f.b[2] - 40, f.b[3] - 25) if f.b[3] - f.b[1] > 150 else f.c
            self.tap(at, 0.8)
            # after a hardware key (one plugged, or adb's input text) a tap in a web field tells the input method nothing; the touch keyboard comes back by its button
            s = self.screen()
            b = s.find(desc="显示屏幕键盘", where="ime")
            if b and not s.find(rid="keyboard_view", where="ime"):
                self.tap(b.c, 0.8)
            try:
                self.need_keyboard(8 + 8 * i)
                break
            except Blocked:
                if i == 2:
                    raise
                ensure_ime(self)
        self.page = page
        self.host = None
        self._keys = None
        self._at_top = False

    def at_home(self, s):
        """the settings home: the app's name as the title and the search button"""
        return (s.find(desc="搜索设置") or s.find(desc="Search settings")) and \
            any(n.text.startswith(("幽默输入法", "Youmo")) and n.parent and n.parent.rid == "toolbar"
                for n in s.app())

    def open_settings(self):
        """the settings home: back out of the app's pages rather than relaunching it (a relaunch with
        CLEAR_TASK left a finishing activity that took the next tap away)"""
        self._at_top = False
        for _ in range(8):
            if "MainActivity" not in self.top_activity():
                self.sh(f"am start -W -n {MAIN}")
                time.sleep(0.5)
            s = self.screen()
            if self.at_home(s):
                return
            self.back()
        raise Blocked("could not reach the settings home")

    def back(self, after=None):
        self._at_top = False   # the page come back to keeps its place: may be scrolled
        self.sh("input keyevent KEYCODE_BACK")
        time.sleep(PAUSE["back"] if after is None else after)
        self.owe("back", after)

    def im_label(self, s=None):
        s = s or self.screen()
        sp = s.find(rid="button_space", where="ime") or next(
            (n for n in s.ime() if n.desc.startswith("空格")), None)
        return sp.desc if sp else ""

    def to_letters(self, s=None):
        """a number pad, a panel or the emoji search left up: its `back` key until the letters show,
        three at most (the symbol panel over a number pad, the emoji search over its panel); the screen then"""
        s = s or self.screen()
        for _ in range(3):
            back = next((n for n in s.ime() if n.key == "back"), None)
            if not back or s.find(rid="button_lang", where="ime"):
                break
            self.tap(back.c, 0.6)
            self._keys = None
            s = self.screen()
        return s

    def switch_im(self, label):
        """the globe key until the space key names this input method"""
        for _ in range(8):
            # the name after 「空格，」 whole: 拼音 is in 五笔拼音 too
            if label == self.im_label().split("，", 1)[-1]:
                self._keys = None
                return
            self.to_letters()   # a number pad or a panel up: the letters first
            self.press("globe", after=0.8)
            self._keys = None
        raise Blocked(f"地球键切不到「{label}」：{self.im_label()}")

    def rotate(self, r):
        """0 portrait, 1 landscape: the display resized to 2340x1080, so the apps get a landscape
        configuration (w851dp, "land") through the same change as on a turn; the cases' landscape
        coordinates assume this size"""
        self.sh("wm size 2340x1080" if r else "wm size reset")
        self.rot = r
        self._keys = None
        self._kb_at = None   # the keyboard is laid out again: its old bounds are not where it settles
        # until the apps are laid out for the new size, then a moment for the keyboard to come back
        wide = lambda s: max((n.b[2] for n in s.nodes), default=0)
        try:
            self.wait(lambda s: wide(s) > 1200 if r else 0 < wide(s) <= 1080, 6, step=0.2,
                      what="the new screen size")
        except Blocked:
            pass
        time.sleep(0.6 if not SLOW else 2.0)

    def expand_toolbar(self):
        s = self.screen()
        if not s.find(desc="隐藏工具栏", where="ime") and not s.find(desc="展开工具栏", where="ime") \
                and not self.preedit(s):
            # the next-word suggestions hold the bar after a commit: hiding and showing the keyboard brings the toolbar back
            self.back(0.8)
            f = next((n for n in self.screen().app() if n.focused and "Edit" in n.cls), None) or \
                next((n for n in self.screen().app() if "Edit" in n.cls and n.rid != "url_field"), None)
            if f:
                self.tap((f.b[2] - 30, f.b[3] - 20) if f.b[3] - f.b[1] > 150 else (f.b[2] - 30, f.c[1]), 1.0)
            s = self.screen()
            if not s.find(desc="展开工具栏", where="ime") and "q" in self.keys(refresh=True):
                # suggestions can outlast a new page and a backspace; a letter typed and taken back clears them
                self.type("q", after=0.4)
                self.press("bksp", after=0.6)
                s = self.screen()
        if not s.find(desc="隐藏工具栏", where="ime"):
            self.tap_text("展开工具栏", where="ime", scroll=False)

    def hide_keyboard(self):
        n = self.screen().find(desc="收起键盘", where="ime")
        if n:
            self.tap(n.c)
            self._kb_at = None   # gone: the next one up slides in again

    def row(self, title, s=None):
        s = s or self.screen()
        n = s.find(text=title, rid="title") or s.find(text=title)
        return n.row() if n else None

    def goto(self, *titles):
        """from where we are, tap each title in turn (scrolling to it), each time until the screen
        changed (the page opened) rather than a fixed second"""
        for t in titles:
            self.tap_text(t, after=0.2 if not SLOW else 1.0, owe=None)
            before = self._tapped_on
            now = self.wait_changed(before)
            if now == before:
                # a tap right after the activity (re)starts can be lost: still the same page, tap again
                self.tap_text(t, after=0.2 if not SLOW else 1.0, owe=None)
                now = self.wait_changed(before)
            self.wait_settled(now)
            self._scrolled, self._at_top = False, False

    def wait_changed(self, before, timeout=3):
        """the screen's texts once they are not before, or as they are at timeout"""
        end = time.time() + timeout
        now = self.screen().texts()
        while time.time() < end and now == before:
            time.sleep(0.15)
            now = self.screen().texts()
        return now

    def wait_settled(self, now, timeout=2):
        """changed is not arrived: the pages slide in, and a frame mid-way has both or neither.
        Settled once two reads agree"""
        end = time.time() + timeout
        while time.time() < end:
            time.sleep(0.15)
            again = self.screen().texts()
            if again == now:
                return
            now = again

    def switch(self, title, on):
        """set a switch/checkbox preference; returns whether it was changed"""
        for _ in range(8):
            s = self.screen()
            r = self.row(title, s)
            # the pages run edge to edge: a row whose middle is behind the navigation bar is not tapped there (its
            # middle is the home button); on android-36 the launcher draws the three buttons, not systemui
            nav = [n.b[1] for n in s.nodes if n.pkg in ("com.android.systemui", "com.google.android.apps.nexuslauncher")
                   and n.b[1] > 1200 and n.b[3] > n.b[1]]
            if r and nav and r.c[1] >= min(nav) - 10 and self.scroll(s):
                continue
            if r:
                w = [n for n in r.walk() if n.cls in ("Switch", "SwitchCompat", "CheckBox", "SwitchMaterial")]
                if not w:
                    raise Blocked(f"「{title}」 has no switch")
                if w[0].checked != on:
                    was, cls = w[0].checked, w[0].cls
                    self.tap(r.c, 0.8)
                    state, dialog = self._switch_wait(title, cls, was)
                    if state == was and not dialog:
                        # a tap right after the activity (re)starts can be lost: again only when nothing happened for 2 s
                        self.tap(r.c, 0.8)
                        state, dialog = self._switch_wait(title, cls, was)
                    if state == on:
                        # read again after a pause: a late first tap after the second turns it back, which must fail here
                        time.sleep(0.8)
                        state, _ = self._switch_read(title, cls)
                    if state != on:
                        raise Fail(f"「{title}」 did not turn {'on' if on else 'off'}")
                    return True
                return False
            if not self.scroll(s):
                break
        raise Blocked(f"no setting 「{title}」")

    def _switch_read(self, title, cls):
        """(the row's switch checked, None when the row or its switch is not on screen; a dialog shown)"""
        s = self.screen()
        r = self.row(title, s)
        w = [n for n in r.walk() if n.cls == cls] if r else []
        return (w[0].checked if w else None), any(n.rid in ("alertTitle", "button1") for n in s.nodes)

    def _switch_wait(self, title, cls, was, timeout=2):
        """_switch_read, polled until the switch is not was (or gone) or a dialog shows, or timeout"""
        end = time.time() + timeout
        while True:
            state, dialog = self._switch_read(title, cls)
            if state != was or dialog or time.time() >= end:
                return state, dialog
            time.sleep(0.15)

    def choose(self, title, option):
        """a list preference: the module's choose (exact option first, then a prefix)"""
        choose(self, title, option)

    def summary(self, title, s=None):
        r = self.row(title, s)
        if not r:
            return None
        t = [n.text for n in r.walk() if n.rid == "summary"]
        return t[0] if t else None

    def pref_rows(self):
        """the whole preference page top to bottom: [(title, summary, is_category)]"""
        self.scroll_top()
        rows, seen = [], set()
        for _ in range(12):
            s = self.screen()
            for n in s.app():
                if n.rid != "title" or not n.text:
                    continue
                r = n.row()
                if r.parent is None:   # not in a clickable row: a category title
                    key = ("cat", n.text)
                    item = (n.text, "", True)
                else:
                    summ = [k.text for k in r.walk() if k.rid == "summary" and k.text]
                    key = ("row", n.text)
                    item = (n.text, summ[0] if summ else "", False)
                if key not in seen:
                    seen.add(key)
                    rows.append(item)
            if not self.scroll(s):
                break
        return rows

    def png(self):
        from PIL import Image
        self.settle()
        return Image.open(io.BytesIO(self.adb("exec-out", "screencap", "-p", binary=True))).convert("RGB")

    def lum(self, box, im=None):
        """mean luminance 0..255 of a box of the screen"""
        im = (im or self.png()).crop(box).convert("L").resize((40, 40))
        px = list(im.getdata())
        return sum(px) / len(px)

    def top_activity(self):
        # Android 10 has no top one
        out = self.sh("dumpsys activity activities | grep -m1 topResumedActivity") or \
            self.sh("dumpsys activity activities | grep -m1 mResumedActivity")
        m = re.search(r"\{[^ ]+ [^ ]+ ([^ ]+)", out)
        return m.group(1) if m else out.strip()

    def shot(self, region="kb", note="", png=None):
        """a screenshot of a region, kept for the group's contact sheet: kb (candidate bar and keys),
        field (the field down to the keyboard's bottom), app (the app window), top (upper half),
        full; or a (x0, y0, x1, y1) box"""
        from PIL import Image
        if png is None:
            self.settle()
            png = self.adb("exec-out", "screencap", "-p", binary=True)
        im = Image.open(io.BytesIO(png)).convert("RGB")
        W, H = im.size
        if isinstance(region, tuple):
            box = region
        elif region == "kb" or region == "field":
            s = self.screen()
            top = [n for n in s.ime() if n.rid == "candidate_view" or n.desc == "展开工具栏"]
            kb = s.find(rid="input_window", where="ime")
            keys = s.find(rid="keyboard_view", where="ime")
            # the candidate bar's, not a layout's horizontal scroll column among the keys
            y0 = min((n.b[1] for n in s.ime() if n.cls == "HorizontalScrollView" and not (keys and keys.b[1] <= n.b[1] < keys.b[3])), default=None)
            if y0 is None:
                y0 = min((n.b[1] for n in top), default=kb.b[1] if kb else H // 2)
            y1 = kb.b[3] if kb else H
            if region == "field":
                f = self.field(s)
                y0 = max(0, (f.b[1] if f else y0) - 10)
            box = (0, y0, W, y1)
        elif region == "top":
            box = (0, 0, W, H // 2)
        elif region == "app":
            box = (0, 60, W, H - 130)
        else:
            box = (0, 0, W, H)
        im = im.crop(box)
        scale = 360 / im.width
        im = im.resize((360, max(1, int(im.height * scale))))
        if self.run:
            self.run.add_shot(self.case, im, note)
        return im


class IosLoop:
    """the XCUITest command loop (ios/UITests/UatLoop.swift) through a directory: a command written as <n>.cmd
    (json: op and its arguments), its answer read from <n>.out (value, or error)"""

    def __init__(self, dir, proc=None, timeout=60):
        self.dir, self.proc, self.timeout, self.n = dir, proc, timeout, 0

    def call(self, op, timeout=None, **args):
        self.n += 1
        cmd, out = (os.path.join(self.dir, f"{self.n}.{x}") for x in ("cmd", "out"))
        write_atomic(cmd, json.dumps({"op": op, **args}, ensure_ascii=False))
        end = time.time() + (timeout or self.timeout)
        while not os.path.exists(out):
            if self.proc and self.proc.poll() is not None:
                raise Blocked(f"iOS 的测试循环已退出（{op}）")
            if time.time() > end:
                raise Blocked(f"iOS 的测试循环没有回答 {op}")
            time.sleep(0.05)
        with open(out, encoding="utf-8") as f:
            r = json.load(f)
        os.remove(out)
        if os.path.exists(cmd):
            os.remove(cmd)
        if r.get("error"):
            raise Blocked(f"iOS：{r['error']}")
        return r.get("value")


# the iOS keyboard's keys by accessibility id: key-<this>; a character or step name not here is its own
IOS_KEYS = {" ": "space", ",": "comma", ".": "period", "bksp": "backspace"}
# the baselines the iOS keyboard has, as the app's launch arguments (its only input method is pinyin)
# the field as the Android page's 普通文本: no capital at a sentence's start
IOS_BASES = {b: ["-pinyinKeyboard", keyboard, "-inputMethods", methods, "-engineOptions", "", "-fieldCaps", "never"] for b, keyboard, methods in (
    ("B0", "Full", "engine-pinyin,keyboard-us"), ("B0-九键", "NineKeys", "engine-pinyin,keyboard-us"),
    ("B0-英文", "Full", "keyboard-us,engine-pinyin"), ("B0-五笔", "Full", "engine-wubi,engine-pinyin,keyboard-us"),
    ("B0-双拼", "Full", "engine-shuangpin,engine-pinyin,keyboard-us"),
    ("B0-小鹤双拼", "Full", "engine-shuangpin,engine-pinyin,keyboard-us"),
    ("B0-笔画", "Full", "engine-stroke,engine-pinyin,keyboard-us"))}
IOS_BUNDLE = "io.github.sraw.youmo"


class IosDriver(Driver):
    """iOS: the keyboard on a simulator, through an XCUITest command loop (IosLoop); keys, candidates and the field
    by their accessibility ids alone, so a new look of the keyboard leaves the driver as it is"""
    platform, NAME = "ios", "iOS"

    def __init__(self, udid, run=None, loop=None):
        self.udid, self.run, self.loop = udid, run, loop
        self.port = f"ios-{udid[:8]}"
        self._step = None
        self._args = IOS_BASES["B0"]

    def _do(self, what, op, **args):
        if not self.loop:
            self._cannot(what)
        return self.loop.call(op, **args)

    def _tap(self, id, what):
        self._do(what, "tap", id=f"key-{IOS_KEYS.get(id, id)}")

    def type(self, keys, after=None):
        # one command for the word: a command a key, slow under load, left more than the keyboard's UNHEARD_MS (1.5 s)
        # between letters, and each letter was taken for a word of its own
        self._do(f"点键 {keys!r}", "taps", ids=[f"key-{IOS_KEYS.get(ch, ch)}" for ch in keys])
        if after:
            time.sleep(after)

    def press(self, name, n=1, after=None):
        for _ in range(n):
            self._tap(name, f"点 {name} 键")
        if after:
            time.sleep(after)

    def _bar(self):
        got = self._do("读候选栏", "list", prefix="cand-") or []
        return [label for _, label in sorted(got, key=lambda x: int(x[0].rsplit("-", 1)[1]))]

    def cands(self, timeout=8, want=None):
        end = time.time() + timeout
        while True:
            c = self._bar()
            if (c and (want is None or any(want in x for x in c))) or time.time() >= end:
                return c
            time.sleep(0.3)

    def pick(self, which, *, after=0.6):
        c = self._bar()
        if isinstance(which, int):
            i = which - 1 if 0 < which <= len(c) else None
        else:
            i = next((i for i, t in enumerate(c) if t == which or t.split(" ", 1)[0] == which), None)
        if i is None:
            raise Fail(f"没有候选 {which!r}：{c}")
        self._do(f"选候选 {which!r}", "tap", id=f"cand-{i}")
        if after:
            time.sleep(after)
        return c[i]

    def preedit(self):
        return self._do("读码行", "label", id="preedit") or ""

    def field_text(self):
        return self._do("读输入框", "value", id="field") or ""

    def expect_field(self, want, timeout=3.0, msg=None):
        ok = want if callable(want) else (lambda t: t == want)
        end = time.time() + timeout
        while True:
            got = self.field_text()
            if ok(got):
                return got
            if time.time() >= end:
                raise Fail(msg.replace("{got}", got) if msg else f"框里是「{got}」，不是「{want}」")
            time.sleep(0.2)

    def clear(self):
        # a backspace takes a letter of the pinyin or a character of the field; bounded by what was there
        for _ in range(len(self.field_text()) + 64):
            if not self.field_text() and not self._bar():
                return
            self._tap("bksp", "清空输入框")
        raise Fail(f"清不空：框里还有「{self.field_text()}」")

    def shot(self, region="kb", note=""):
        """the whole screen at any region: the keyboard's place is not read on iOS yet"""
        if not self.loop:
            self._cannot("截图")
        from PIL import Image
        # to a file: simctl's "-" for stdout gives nothing on this Xcode
        with tempfile.TemporaryDirectory() as tmp:
            out = os.path.join(tmp, "shot.png")
            subprocess.run(["xcrun", "simctl", "io", self.udid, "screenshot", "--type=png", out],
                           capture_output=True, check=True)
            im = Image.open(out).convert("RGB")
        im = im.resize((360, max(1, int(im.height * 360 / im.width))))
        if self.run:
            self.run.add_shot(self.case, im, note)
        return im

    def open_field(self, name):
        if name != "text":
            raise Blocked(f"iOS 的测试 App 只有一个框，没有「{name}」")
        self._do(f"打开「{name}」框", "tap", id="field")

    def reach(self, base, page):
        """the case's baseline afresh: the app relaunched with nothing learned, its field focused, our keyboard up"""
        if base not in IOS_BASES:
            raise Blocked(f"iOS 的键盘还没有基线 {base}")
        if page not in (None, "text"):
            raise Blocked(f"iOS 的测试 App 只有一个框，没有「{page}」")
        self._do("重开 App", "terminate")
        self.forget_learned()
        self._args = IOS_BASES[base]
        self._do("重开 App", "launch", args=self._args, timeout=240)

    def settings(self, **values):
        """the keyboard's settings by their keys, the app relaunched with them as -engineOptions (which clears the
        rest of those it names first)"""
        said = {k: ("true" if v else "false") if isinstance(v, bool) else str(v).replace("\n", "\\n")
                for k, v in values.items()}
        # the app splits the argument at commas
        if any("," in v for v in said.values()):
            raise Blocked(f"iOS 的启动参数写不了带逗号的设置：{said}")
        args = list(self._args)
        args[args.index("-engineOptions") + 1] = ",".join(f"{k}={v}" for k, v in said.items())
        self._do("重开 App", "terminate")
        self._do("重开 App", "launch", args=args, timeout=240)

    def slide(self, key, across, down=0):
        """a finger down on the key, moved so many letter widths across and down, lifted"""
        self._do(f"在 {key} 键上滑", "drag", id=f"key-{IOS_KEYS.get(key, key)}", x=across, y=down)
        time.sleep(0.6)

    def long_pick(self, which):
        c = self._bar()
        i = next((i for i, t in enumerate(c) if t == which or t.split(" ", 1)[0] == which), None)
        if i is None:
            raise Fail(f"没有候选 {which!r}：{c}")
        self._do(f"长按候选 {which!r}", "hold", id=f"cand-{i}")
        time.sleep(0.5)
        return [label for _, label in self._menu()]

    def menu_texts(self):
        return [label for _, label in self._menu()]

    def _menu(self):
        return [(id, label) for id, label in (self._do("读菜单", "list", prefix="menu-") or [])]

    def menu_tap(self, label):
        lines = self._menu()
        id = next((id for id, l in lines if l == label or id == f"menu-{label}"), None)
        if id is None:
            raise Fail(f"菜单里没有「{label}」：{[l for _, l in lines]}")
        self._do(f"点菜单的「{label}」", "tap", id=id)
        time.sleep(0.6)

    def tap_key_at(self, key, fx, fy):
        self._do(f"点在 {key} 键的 ({fx}, {fy})", "tapAt", id=f"key-{IOS_KEYS.get(key, key)}", x=fx, y=fy)

    def hold_key(self, key, ms=900):
        self._do(f"长按 {key} 键", "hold", id=f"key-{IOS_KEYS.get(key, key)}", secs=ms / 1000)
        time.sleep(0.6)

    def bar_texts(self):
        return [label for _, label in (self._do("读栏", "list", prefix="bar-") or [])] + self._bar() + [self.preedit()]

    def forget_learned(self):
        """the engine's learned words (the App Group's engine/) gone, the keyboard process stopped so it reads anew"""
        group = subprocess.run(["xcrun", "simctl", "get_app_container", self.udid, IOS_BUNDLE,
                                f"group.{IOS_BUNDLE}"], capture_output=True, text=True, check=True).stdout.strip()
        for f in ("engine", "engine.lock"):
            p = os.path.join(group, f)
            if os.path.isdir(p):
                shutil.rmtree(p)
            elif os.path.exists(p):
                os.remove(p)
        # this simulator's keyboard alone: other simulators' run beside it
        subprocess.run(["pkill", "-f", f"Devices/{self.udid}/.*YoumoKeyboard.appex/YoumoKeyboard"])


HDC = os.environ.get("HDC", "/Applications/DevEco-Studio.app/Contents/sdk/default/openharmony/toolchains/hdc")
HARMONY_BUNDLE = "io.github.sraw.youmo"
HARMONY_FAULTS = "/data/log/faultlog/faultlogger/"
# the signing profile's data group, where the app and the keyboard share settings and packs
HARMONY_GROUP = "group.1516753898738609155"


def signed_group(bm_dump):
    """whether the installed build's signing profile grants the data group: bm dump's validDataGroupIds, the declared
    ones that profile allows (dataGroupIds is module.json5's, there in every build)"""
    return bool(re.search(r'"validDataGroupIds":\s*\[[^\]]*"' + re.escape(HARMONY_GROUP) + '"', bm_dump))
# the HarmonyOS keyboard's keys by the ids it logs; a character or step name not here is its own
HARMONY_KEYS = {" ": "space", ",": "comma", ".": "period", "bksp": "backspace"}
# the same character's key on an address or email keyboard, which logs it by another id
HARMONY_KEY_ALTS = {"period": "dot", "@": "at"}
# the baselines the HarmonyOS keyboard has: the input method added after 拼音 and 英文, and how many presses of 🌐 reach
# the one typed with; a page's field by its id in the app
HARMONY_BASES = {"B0": (None, 0), "B0-英文": (None, 1), "B0-双拼": ("engine-shuangpin", 2), "B0-小鹤双拼": ("engine-shuangpin", 2),
                 "B0-五笔": ("engine-wubi", 2),
                 "B0-仓颉": ("engine-cangjie", 2), "B0-自然码": ("engine-ziranma", 2), "B0-二笔": ("engine-erbi", 2),
                 "B0-五笔拼音": ("engine-wubipinyin", 2), "B0-笔画": ("engine-stroke", 2)}
# baselines that are B0 with 拼音's 键盘 chosen on the settings page
HARMONY_PINYIN_KEYBOARDS = {"B0-九键": "九键"}
HARMONY_BASES.update({b: HARMONY_BASES["B0"] for b in HARMONY_PINYIN_KEYBOARDS})
HARMONY_FIELDS = {"text": "try-lines", "url": "try-url", "email": "try-email"}
TRY_FIELDS = {*HARMONY_FIELDS.values(), "try-number"}
# the HarmonyOS testbed (harmony-testbed/, uat/TESTBED-harmony.md) and its built, unsigned HAP
HARMONY_TESTBED = "io.github.sraw.youmo.testbed"
HARMONY_TESTBED_HAP = os.path.join(REPO, "harmony-testbed/entry/build/default/outputs/default/entry-default-unsigned.hap")
# emu-keyboard.sh's names as @ohos.multimodalInput.keyCode's (letters and digits as themselves)
HARMONY_HARD_KEYS = {"ESC": 2070, "MINUS": 2057, "EQUAL": 2058, "BACKSPACE": 2055, "TAB": 2049, "ENTER": 2054,
                     "CTRL": 2072, "RCTRL": 2073, "SHIFT": 2047, "RSHIFT": 2048, "ALT": 2045, "RALT": 2046,
                     "META": 2076, "SPACE": 2050, "CAPS": 2074, "COMMA": 2043, "DOT": 2044, "SLASH": 2064,
                     "SEMI": 2062, "APOS": 2063, "GRAVE": 2056, "LBRACE": 2059, "RBRACE": 2060, "BSLASH": 2061,
                     "HOME": 2081, "END": 2082, "UP": 2012, "DOWN": 2013, "LEFT": 2014, "RIGHT": 2015,
                     "PGUP": 2068, "PGDN": 2069, "PAGEUP": 2068, "PAGEDOWN": 2069, "DEL": 2071}
# the text pack the driver imports where the app has none: HARMONY_TEXT_PACK, else the build's newest
HARMONY_STORAGE = "/storage/media/100/local/files/Docs"
HARMONY_DOWNLOAD = f"{HARMONY_STORAGE}/Download"


def newest_text_pack():
    return max(glob.glob(os.path.join(REPO, "app/build/packs/youmo-text-v*.youmopack")), key=os.path.getmtime, default=None)


def harmony_pack():
    return os.environ.get("HARMONY_TEXT_PACK") or newest_text_pack()


def harmony_voice_pack():
    """the voice pack a case imports itself: HARMONY_VOICE_PACK, else the build's newest basic one; None without either"""
    return os.environ.get("HARMONY_VOICE_PACK") or max(
        glob.glob(os.path.join(REPO, "app/build/packs/youmo-voice-basic-v*.youmopack")), key=os.path.getmtime, default=None)


# where uat/tools/harmony-haps.sh leaves the UAT builds, one directory each: main (with the text pack) and nopack (without)
HARMONY_HAPS = os.path.join(OUT, "harmony-haps")
# what a case needs of HarmonyOS beside the main package, after "harmony," in its needs=: nopack runs on the package without
# a text pack alone, bothpacks on that one too; voicepack imports a voice pack itself; unfolded wants a foldable's open screen
HARMONY_NOPACK, HARMONY_BOTH, HARMONY_VOICE, HARMONY_UNFOLDED = "nopack", "bothpacks", "voicepack", "unfolded"


def harmony_wants(c):
    return set((c.needs or "").split(":", 1)[0].split(","))


def harmony_lacks(c, package, width):
    """why [c] cannot run on the installed [package] ("main", "nopack") and a screen [width] px wide, or None"""
    wants = harmony_wants(c)
    if HARMONY_NOPACK in wants and package != "nopack":
        return "要不带文字包的测试包：uat/tools/harmony-haps.sh 编，uat.py run --platform harmony --haps 装上跑"
    if not wants & {HARMONY_NOPACK, HARMONY_BOTH} and package == "nopack":
        return "要自带文字包的测试包：uat/tools/harmony-haps.sh 编，uat.py run --platform harmony --haps 装上跑"
    if HARMONY_VOICE in wants and not harmony_voice_pack():
        return "要语音包：HARMONY_VOICE_PACK 指一个，或先 ./gradlew :app:packVoicePack"
    if HARMONY_UNFOLDED in wants and width < 1800:
        return f"要展开的折叠屏（Mate X7 模拟器），这台屏宽 {width} px"
    return None
KEY_LOG_RE = re.compile(r"youmo: key (\S+)=(-?\d+),(-?\d+),(-?\d+),(-?\d+)")


class HdcShell:
    """one HarmonyOS device through hdc: a shell command, the screen's layout (uitest dumpLayout), a file back"""

    def __init__(self, serial):
        self.serial = serial

    def _hdc(self, *args, **kw):
        try:
            return subprocess.run([HDC, "-t", self.serial, *args], capture_output=True, timeout=120, **kw)
        except subprocess.TimeoutExpired:
            raise Blocked("hdc 两分钟没有应答") from None

    def sh(self, cmd):
        return self._hdc("shell", cmd, text=True).stdout

    def layout(self):
        self.sh("uitest dumpLayout -p /data/local/tmp/uat-layout.json")
        return json.loads(self.sh("cat /data/local/tmp/uat-layout.json") or "{}")

    def recv(self, remote, local):
        self._hdc("file", "recv", remote, local)

    def send(self, local, remote):
        self._hdc("file", "send", local, remote)

    def send_app(self, local, name):
        """local into the app's own files as name (a debug build's alone)"""
        said = self._hdc("file", "send", "-b", HARMONY_BUNDLE, local, f"data/storage/el2/base/files/{name}", text=True).stdout
        if "FileTransfer finish" not in said:
            raise Blocked(f"没放进 App 的目录：{said.strip()[-160:]}")

    def install(self, path):
        return self._hdc("install", "-r", path, text=True).stdout

    def restart(self, timeout=180):
        self._hdc("target", "boot")
        end = time.time() + timeout
        time.sleep(5)
        while "true" not in self.sh("param get bootevent.boot.completed"):
            if time.time() >= end:
                raise Blocked(f"鸿蒙重启后 {timeout} s 没起来")
            time.sleep(3)
            self._hdc("tconn", self.serial)
        # the screen on and staying so, the launcher up
        self.sh("power-shell wakeup; power-shell setmode 602")
        time.sleep(8)


def _layout_nodes(node, prefix):
    """{id: attributes} of the layout's nodes whose id starts with prefix; one of no text of its own (a candidate drawn a
    character at a time under its readings) reads as the texts inside its bounds"""
    out, stack = {}, [node]
    while stack:
        n = stack.pop()
        a = n.get("attributes", {})
        if str(a.get("id", "")).startswith(prefix) and a.get("bounds"):
            if not a.get("text") and n.get("children"):
                a = dict(a, text="".join(t for t in _inside(n, a["bounds"])))
            out.setdefault(a["id"], a)
        stack.extend(n.get("children", []))
    return out


def _inside(node, bounds):
    x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", bounds))
    for c in node.get("children", []):
        a = c.get("attributes", {})
        b = list(map(int, re.findall(r"-?\d+", a.get("bounds", ""))))
        # zhuyin's readings stand inside, beside each character
        zhuyin = all("\u3105" <= ch <= "\u312f" or ch in "ˊˇˋ˙⋮" for ch in a.get("text", "-"))
        # a character's cell may end a pixel past the candidate's, as ArkUI rounds each apart; a reading is far outside
        if b and a.get("text") and not zhuyin and x1 - 2 <= b[0] and b[2] <= x2 + 2 and y1 - 2 <= b[1] and b[3] <= y2 + 2:
            yield a["text"]
        yield from _inside(c, bounds)


def _layout_text(node, text, but=None):
    """the attributes of the layout's first node that reads text, its id not but"""
    stack = [node]
    while stack:
        n = stack.pop()
        a = n.get("attributes", {})
        if a.get("text") == text and a.get("bounds") and (but is None or a.get("id") != but):
            return a
        stack.extend(reversed(n.get("children", [])))
    return None


def _layout_all(node, text):
    """the bounds of every node of the layout that reads text"""
    a = node.get("attributes", {})
    here = [a["bounds"]] if a.get("text") == text and a.get("bounds") else []
    return here + [b for n in node.get("children", []) for b in _layout_all(n, text)]


def _layout_texts(node):
    """the layout's texts, in order"""
    return [node.get("attributes", {}).get("text", "")] + [t for n in node.get("children", []) for t in _layout_texts(n)]


def _middle(bounds):
    x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", bounds))
    return (x1 + x2) // 2, (y1 + y2) // 2


# 设置's pages on HarmonyOS (Settings.ets CATEGORIES), as Android's home has them: the page each settings-<key> row is on.
# A row of the home itself (voice, hardware, backup, about) needs none.
HARMONY_SETTING_PAGES = {
    "methods": ["methods", "pinyin-keyboard", "shuangpin-keyboard", "english-keyboard", "t9_multi_tap", "t9_english_typing",
                "t9-letters", "english_auto_caps", "english-words", "engine/ShuangpinProfile",
                "engine/ShuangpinKeysShown", "engine/ShuangpinUnpairedSlips", "engine/WubiVersion", "engine/Stroke/",
                "engine/EnglishSuggest", "engine/EnglishAutoSpace"],
    "typing": ["key-drawing", "stroke-lift", "stroke_plain_keys", "auto_pairs", "addresses", "pause", "double-space", "aux-import",
               "fuzzy", "fuzzy-", "corrections", "engine/StrokeSingles", "engine/StrokeMode", "engine/ToneMode", "engine/Prediction", "engine/SpacePicksPrediction",
               "engine/Emoji", "engine/Symbols", "engine/BuiltInPhrases", "engine/ModelLevel", "engine/CandidateReading",
               "engine/Fuzzy/", "engine/LatinWords", "engine/Chaizi", "engine/Abbreviations", "engine/AuxCode", "engine/FuzzyEven"],
    "words": ["words-", "items-", "custom-phrases", "quick-phrases", "common-words", "rare-chars", "base-dictionaries",
              "word-files", "use-habits", "clear-learned", "auto-backup", "kept-backups"],
    "look": ["follow-dark", "themes", "size-style", "layouts", "keyboard_style_portrait", "keyboard_style_landscape", "split_dock",
             "wide_side", "board-styles", "floating_handle", "always_show_floating_handle"],
    "keys": ["key-swipes", "toolbar", "gestures", "popup_on_key_press", "letter_case", "long-press", "swipe_up", "swipe_down", "swipe_left",
             "swipe_right", "swipe-places", "swipe_guard_typing", "space_swipe_move_cursor"],
    "sound": ["haptic", "vibration_strength_level", "sound", "button-sound-volume", "key-sound-source"],
    "clip": ["clipboard", "emoji-tone"],
}
HARMONY_SETTING_HOME = ("voice", "hardware", "backup", "about")


def harmony_setting_page(key):
    """the page of 设置 that settings-<key> is on: None for the home's own rows; the longest name that fits wins
    (words-english is 词库与短语's, english-words 输入法's)"""
    if key in HARMONY_SETTING_HOME:
        return None
    best = None
    for page, names in HARMONY_SETTING_PAGES.items():
        for name in names:
            fits = key.startswith(name) if name.endswith(("-", "/")) else key == name
            if fits and (best is None or len(name) > best[1]):
                best = (page, len(name))
    if best is None and key.startswith("engine/") and key.count("/") >= 2:
        return "methods"  # a table's own options (engine/<table>/<option>)
    if best is None:
        raise Blocked(f"不知道鸿蒙的设置 settings-{key} 在哪一页")
    return best[0]


class HarmonyDriver(Driver):
    """HarmonyOS: `hdc shell uitest uiInput` to tap, `uitest dumpLayout` to read the field and the candidates (by the
    ids the keyboard gives them); the canvas keyboard's keys at the places it logs (hilog `key <id>=l,t,r,b`, px in
    the `keyboard` canvas)"""
    platform, NAME = "harmony", "鸿蒙"

    def __init__(self, serial, run=None, hdc=None):
        self.serial, self.run, self.hdc = serial, run, hdc
        self.port = f"harmony-{serial}"
        self.field = HARMONY_FIELDS["text"]
        # the testbed's web page field field_text reads from the page's log, as uitest sees no node for it
        self.web_field = None
        self._keys = None
        self._step = None
        self._faults = None
        self._testbed_put = False
        # whether the build has the data group the keyboard reads settings from; told by the first reset
        self.grouped = True

    def _need(self, what):
        if not self.hdc:
            self._cannot(what)

    def now(self):
        """the device's clock, as the fault logs' names have it: 14 digits"""
        said = self.hdc.sh("date +%Y%m%d%H%M%S").strip()
        if not re.fullmatch(r"\d{14}", said):
            raise Blocked(f"读不到鸿蒙的时间：{said[:80]}")
        return said

    def faults(self):
        """the crashes and freezes of ours logged since the last call (the first notes what is there): (when, on the
        device's clock, what), in turn. The system brings the keyboard back by itself, so a case may pass over one"""
        listed = self.hdc.sh(f"ls {HARMONY_FAULTS} && echo listed").split()
        if listed[-1:] != ["listed"]:
            raise Blocked(f"读不到鸿蒙的闪退记录：{' '.join(listed)[:80]}")
        ours = {f for f in listed if re.match(rf"(jscrash|cppcrash|appfreeze|sysfreeze|rustpanic)-{re.escape(HARMONY_BUNDLE)}[-:]", f)}
        out = []
        for f in ours - (ours if self._faults is None else self._faults):
            when = re.search(r"-(\d{14})\d*(\.log)?$", f)
            what = " / ".join(self.hdc.sh(f"head -30 {HARMONY_FAULTS}{f}").split("\n"))[:600]
            out.append((when[1] if when else "", f"闪退或卡死 {f}：{what}"))
        self._faults = ours
        return sorted(out)

    def _click(self, x, y):
        self.hdc.sh(f"uitest uiInput click {x} {y}")

    def _node(self, id, layout=None):
        return _layout_nodes(layout or self.hdc.layout(), id).get(id)

    def every_key(self):
        """the latest scene's keys as logged, [(id, (left, top, right, bottom))] in the canvas, those of a split keyboard's
        halves twice; none while it is being logged"""
        return [(m[1], tuple(int(v) for v in m.groups()[1:])) for m in self._logged_keys()]

    def _logged_keys(self):
        lines = self.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: key'").splitlines()
        start = max((i for i, l in enumerate(lines) if "youmo: keys:" in l), default=None)
        if start is None:
            # the ring buffer dropped the head: the key lines left may mix several layouts, so none yet (reach waits)
            return []
        logged = [m for m in (KEY_LOG_RE.search(l) for l in lines[start + 1:]) if m]
        # still being logged: a key not there yet would be told as one the keyboard lacks; counted by lines, as a split
        # keyboard (an unfolded screen) has g and v on both halves
        return logged if len(logged) >= int(lines[start].rsplit(":", 1)[1]) else []

    def _key_places(self):
        """the keys of the latest scene the keyboard logged, moved to the screen by the keyboard canvas's place"""
        keys = {}
        for m in self._logged_keys():
            keys.setdefault(m[1], tuple(int(v) for v in m.groups()[1:]))
        canvas = self._node("keyboard")
        if not keys or not canvas:
            return {}
        x0, y0 = map(int, re.findall(r"-?\d+", canvas["bounds"])[:2])
        self._boxes = {k: (x0 + l, y0 + t, x0 + r, y0 + b) for k, (l, t, r, b) in keys.items()}
        return {k: (x0 + (l + r) // 2, y0 + (t + b) // 2) for k, (l, t, r, b) in keys.items()}

    def _place(self, key, what):
        """key's middle on the screen; the keys read anew when it is not among them (a case may clear them, or the
        keyboard changed)"""
        if not self._keys or key not in self._keys:
            self._keys = self._key_places()
        if key not in self._keys and HARMONY_KEY_ALTS.get(key) in self._keys:
            key = HARMONY_KEY_ALTS[key]
        if key not in self._keys:
            raise Blocked(f"鸿蒙的键盘上没有键 {key!r}（{what}）")
        return self._keys[key]

    def _tap(self, key, what):
        self._need(what)
        self._click(*self._place(HARMONY_KEYS.get(key, key), what))

    def type(self, keys, after=None):
        for ch in keys:
            self._tap(ch, f"点键 {keys!r}")
        if after:
            time.sleep(after)

    def press(self, name, n=1, after=None):
        for _ in range(n):
            self._tap(name, f"点 {name} 键")
        if after:
            time.sleep(after)

    def _bar(self, layout=None):
        got = _layout_nodes(layout or self.hdc.layout(), "cand-")
        return [(got[k].get("text", ""), got[k]) for k in sorted(got, key=lambda k: int(k.rsplit("-", 1)[1]))]

    def cands(self, timeout=8, want=None):
        self._need("读候选栏")
        end = time.time() + timeout
        while True:
            c = [t for t, _ in self._bar()]
            if (c and (want is None or any(want in x for x in c))) or time.time() >= end:
                return c
            time.sleep(0.3)

    def pick(self, which, *, after=0.6):
        self._need(f"选候选 {which!r}")
        bar = self._bar()
        if isinstance(which, int):
            i = which - 1 if 0 < which <= len(bar) else None
        else:
            i = next((i for i, (t, _) in enumerate(bar) if t == which or t.split(" ", 1)[0] == which), None)
        if i is None:
            raise Fail(f"没有候选 {which!r}：{[t for t, _ in bar]}")
        self._click(*_middle(bar[i][1]["bounds"]))
        if after:
            time.sleep(after)
        return bar[i][0]

    def _text(self, id, what):
        self._need(what)
        n = self._node(id)
        return (n or {}).get("text", "")

    def preedit(self):
        return self._text("preedit", "读码行")

    def field_text(self):
        if self.web_field:
            # a web page's field is no node: the value the page logged last (a password's, its length)
            said = [e for e in self.testbed_log(self.web_field) if e.get("event") == "web_input"]
            return str(said[-1].get("value", said[-1].get("length", ""))) if said else ""
        return self._text(self.field, "读输入框")

    def expect_field(self, want, timeout=3.0, msg=None):
        ok = want if callable(want) else (lambda t: t == want)
        end = time.time() + timeout
        while True:
            got = self.field_text()
            if ok(got):
                return got
            if time.time() >= end:
                raise Fail(msg.replace("{got}", got) if msg else f"框里是「{got}」，不是「{want}」")
            time.sleep(0.2)

    def clear(self):
        # a backspace takes a letter of the pinyin or a character of the field; bounded by what was there
        for _ in range(len(self.field_text()) + 64):
            if not self.field_text() and not self._bar():
                return
            self._tap("bksp", "清空输入框")
        raise Fail(f"清不空：框里还有「{self.field_text()}」")

    def shot(self, region="kb", note=""):
        """the whole screen at any region, as iOS's"""
        self._need("截图")
        from PIL import Image
        with tempfile.TemporaryDirectory() as tmp:
            local = os.path.join(tmp, "s.png")
            self.hdc.sh("uitest screenCap -p /data/local/tmp/uat-shot.png")
            self.hdc.recv("/data/local/tmp/uat-shot.png", local)
            im = Image.open(local).convert("RGB")
        im = im.resize((360, max(1, int(im.height * 360 / im.width))))
        if self.run:
            self.run.add_shot(self.case, im, note)
        return im

    def turn(self, landscape):
        """the app's window turned by its uat build (UatReset.ets), the screen and the keyboard with it"""
        self._need("转屏")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat {'landscape' if landscape else 'portrait'}")
        self._keys = None
        time.sleep(3)
        _, _, wide, high = map(int, re.findall(r"-?\d+", self.hdc.layout()["attributes"]["bounds"]))
        if (wide > high) != landscape:
            raise Blocked(f"屏幕没有转过去：{wide}×{high}")

    def open_field(self, name):
        self._need(f"打开测试页的「{name}」框")
        if name not in HARMONY_FIELDS:
            raise Blocked(f"鸿蒙的 App 页上没有「{name}」框")
        self.field, self.web_field = HARMONY_FIELDS[name], None
        node = self._node(self.field)
        if not node:
            # under the keyboard, where the page does not scroll to it
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(1)
            node = self._node(self.field)
        if not node:
            raise Blocked(f"鸿蒙的 App 页上找不到「{name}」框，屏上是 {self._shown()}")
        # the page may move between the look and the tap (it scrolls as the keyboard comes, its first card changes
        # height), and another field gets the tap: once more then
        for _ in range(4):
            self._click(*_middle(node["bounds"]))
            time.sleep(0.4)
            fields = _layout_nodes(self.hdc.layout(), "try-")
            wrong = [k for k, a in fields.items() if a.get("focused") == "true" and k in TRY_FIELDS and k != self.field]
            if not wrong:
                return
            node = fields.get(self.field, node)
        raise Blocked(f"点了四次「{name}」框，焦点还在 {wrong}")

    def testbed(self, page="", field=None):
        """the testbed at one page ("" its list), installed from its built HAP at the run's first; field: the id of the field
        tapped, which field_text then reads"""
        self._need("打开输入测试台")
        # this checkout's, once a run: the one a run of another branch left there has other pages (KB-384 found its text)
        if not self._testbed_put:
            if not os.path.exists(HARMONY_TESTBED_HAP):
                raise Blocked("没编输入测试台：harmony-testbed 里 hvigorw assembleHap（uat/TESTBED-harmony.md）")
            self.hdc.sh(f"bm uninstall -n {HARMONY_TESTBED}")
            said = self.hdc.install(HARMONY_TESTBED_HAP)
            if "successfully" not in said:
                raise Blocked(f"输入测试台没装上：{said.strip()[-160:]}")
            self._testbed_put = True
        # a field's case starts from an empty page and log (the web page logs its fields' places once, as it loads)
        if field:
            self.hdc.sh(f"aa force-stop {HARMONY_TESTBED}; hilog -r")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_TESTBED} --ps page {shlex.quote(page or '')}")
        time.sleep(1.5)
        self.web_field = field if page == "web" else None
        if self.web_field:
            self._click(*self._web_place(field))
            self._keys = None
            time.sleep(1)
        elif field:
            node = self._node(field)
            if not node:
                raise Blocked(f"输入测试台的「{page}」页上找不到 {field}")
            self.field = field
            self._click(*_middle(node["bounds"]))
            self._keys = None
            time.sleep(1)

    def _web_place(self, field):
        """a field of the testbed's web page, which uitest sees as one node: where the page logged it, CSS px times
        devicePixelRatio from the Web node's corner"""
        end = time.time() + 10
        while not (said := [e for e in self.testbed_log("page") if e.get("event") == "web_rects"]):
            if time.time() >= end:
                raise Blocked("输入测试台的网页没记下框的位置")
            time.sleep(0.5)
        box, k = said[-1]["rects"].get(field), said[-1]["dpr"]
        web = self._node("web")
        if not box or not web:
            raise Blocked(f"输入测试台的网页上找不到 {field}")
        x0, y0 = map(int, re.findall(r"-?\d+", web["bounds"])[:2])
        return round(x0 + (box[0] + box[2] / 2) * k), round(y0 + (box[1] + box[3] / 2) * k)

    def testbed_log(self, field=None):
        """the testbed's events since hilog was last cleared, oldest first: one dict a line (tag Testbed)"""
        out = []
        for line in self.hdc.sh("hilog -x | grep 'Testbed: {'").splitlines():
            try:
                e = json.loads(line[line.index("{"):])
            except ValueError:
                continue
            if field is None or e.get("field") == field:
                out.append(e)
        return out

    def reach(self, base, page):
        """the case's baseline afresh: the app's data and the data group's (the words learned, the settings) cleared but
        for the text pack, the app started, its field focused, ours the input method"""
        self._need("重开 App")
        if base not in HARMONY_BASES:
            raise Blocked(f"鸿蒙的键盘还没有基线 {base}")
        if page not in (None, "text"):
            raise Blocked(f"鸿蒙的 App 页上没有「{page}」框")
        self.room()
        # the keys logged before are another board's, the last case's; first, as a keyboard started anew logs a board once
        # (with no log limits, which dropped them while the keyboard started, and room for them: 1 MB is full in seconds)
        self.hdc.sh("hilog -Q pidoff; hilog -Q domainoff; hilog -G 16M; hilog -r")
        # the testbed too: a field of its left focused keeps the keyboard's engine on the learning the reset clears
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa force-stop {HARMONY_TESTBED}")
        self.hdc.sh(f"bm clean -n {HARMONY_BUNDLE} -d")
        self._reset_group()
        # not once the field is focused: it stops the keyboard just started, which comes again only at another tap
        # in full mode: the system refuses the panel of a keyboard in the basic one, a new install's
        self.hdc.sh(f"ime -e {HARMONY_BUNDLE} -f; ime -s {HARMONY_BUNDLE}")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        self.at_home()
        self._import_pack()
        added = HARMONY_BASES[base][0]
        self._set_methods(["engine-pinyin", "keyboard-us"] + ([added] if added else []))
        # as Android's and iOS's baselines: a case that wants 句首自动大写 opens it, the others type lowercase as they did
        # (where the keyboard reads only its own sandbox, nothing can reach it: the field focused all the same)
        if self.grouped:
            self.settings(english_auto_caps=False)
        else:
            self._come_up()
        self.press("lang", HARMONY_BASES[base][1], after=0.5)
        if base in HARMONY_PINYIN_KEYBOARDS:
            self.choose_keyboard("pinyin", HARMONY_PINYIN_KEYBOARDS[base])

    def _shown(self):
        """what the screen says, for a case blocked by a page it did not expect"""
        return [t for t in _layout_texts(self.hdc.layout()) if t][:12]

    def skip_guide(self, timeout=0):
        """the first-run guide, or a version's introduction, over the home page left by its 跳过; whether there was one"""
        end = time.time() + timeout
        while not (skip := self._node("guide-skip")):
            if time.time() >= end:
                return False
            time.sleep(0.5)
        self._click(*_middle(skip["bounds"]))
        time.sleep(1)
        return True

    def at_home(self, timeout=20):
        """the app just started is waited for until its home page is there, the guide over it skipped; Blocked with what is
        shown in its place"""
        end = time.time() + timeout
        while True:
            layout = self.hdc.layout()
            if self._node("guide-skip", layout):
                self.skip_guide()
            elif self._node("open-settings", layout) or self._node(HARMONY_FIELDS["text"], layout):
                return
            if time.time() >= end:
                raise Blocked(f"鸿蒙的 App 打开 {timeout} s 还不在首页，屏上是 {self._shown()}")
            time.sleep(0.5)

    def _come_up(self):
        self.open_field("text")
        # the keyboard comes up and logs its keys a moment after the field is focused
        end = time.time() + 30
        tap = time.time() + 6
        self._keys = self._key_places()
        while not self._keys:
            if time.time() >= end:
                raise Blocked("鸿蒙的键盘 30 s 没出来")
            # stopped as its last case's process was, it may come only at another tap
            if time.time() >= tap:
                tap += 8
                # up with a line of its log dropped all the same: closed, it logs them again as it opens
                if self._node("keyboard"):
                    self.hdc.sh("uitest uiInput keyEvent Back")
                    time.sleep(0.6)
                self.open_field("text")
            time.sleep(0.5)
            self._keys = self._key_places()

    def settings(self, **values):
        """text settings no page writes, put there by the app's uat build; the keyboard started anew with them"""
        self._need("写设置")
        # the app writes into its own sandbox then, which the keyboard never reads: the case would fail on defaults
        if not self.grouped:
            raise Blocked("这个鸿蒙包没有应用数据组，键盘收不到设置")
        for key, value in values.items():
            self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; hilog -r")
            typed = " --ps type bool" if isinstance(value, bool) else " --ps type int" if isinstance(value, int) else ""
            text = str(value).lower() if isinstance(value, bool) else str(value)
            self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat set --ps key {key} --ps value {urllib.parse.quote(text, safe='')}{typed}")
            end = time.time() + 15
            while "youmo: uat: set" not in self.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: uat'"):
                if time.time() >= end:
                    raise Blocked(f"鸿蒙的 App 没写下 {key}")
                time.sleep(0.3)
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; hilog -r; ime -s {HARMONY_BUNDLE}")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        time.sleep(2)
        self._come_up()

    def _reset_group(self, again=True):
        """the data group emptied but for the text pack, which bm clean leaves whole: by the app's uat build, started
        for that alone (UatReset.ets), as nothing outside it may write there"""
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat reset")
        end = time.time() + 15
        while not (said := re.findall(r"youmo: uat: (reset|not reset.*)", self.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: uat'"))):
            if time.time() >= end:
                raise Blocked("鸿蒙的 App 没清数据组（要 UAT=1 harmony/tools/build-hap.sh 编的包）")
            time.sleep(0.3)
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
        # the keyboard, which the system starts again as it is stopped, can have an engine open before the app looks
        if again and "an engine is on the learning" in said[-1]:
            self.hdc.sh("hilog -r")
            return self._reset_group(again=False)
        # a build without the group has nothing there
        self.grouped = "no data group" not in said[-1]
        if not self.grouped:
            # the signing profile, not the app, says whether there is one: an app that cannot reach its group is broken
            if getattr(self, "signed_group", None) is None:
                self.signed_group = signed_group(self.hdc.sh(f"bm dump -n {HARMONY_BUNDLE}"))
                if not self.signed_group:
                    print("鸿蒙：这个包没有应用数据组，要设置、导入的用例都记阻塞（YOUMO_OHOS_PROFILE=agc-debug 编的包才有）",
                          file=sys.stderr)
            if self.signed_group:
                raise Fail(f"包带数据组 {HARMONY_GROUP}，App 却拿不到：{said[-1]}")
        if said[-1] != "reset" and self.grouped:
            raise Blocked(f"鸿蒙的 App 没清掉数据组：{said[-1]}")

    def _uat_voice(self, ask, local=None, remote=None, timeout=120):
        """the UAT build's [ask] of the voice pack or the microphone (UatReset.ets), [local] put in the app's files as
        [remote] first: what it did"""
        if local:
            self.hdc.send_app(local, remote)
        # it looks at what it is asked as it is made alone
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
        self.hdc.sh("hilog -r")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat {ask}")
        end = time.time() + timeout
        while not (said := re.findall(rf"youmo: uat: (.*{ask}.*|not .*)", self.hdc.sh("hilog -x -D 0x5970 | grep 'youmo: uat'"))):
            if time.time() >= end:
                raise Blocked(f"鸿蒙的 App {timeout} s 没做完 {ask}")
            time.sleep(1)
        # it ends itself; the keyboard reads what is new as it starts
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}; aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        self.at_home()
        return said[-1].strip()

    def import_voice(self):
        """a voice pack imported, gone again with the next baseline"""
        said = self._uat_voice("voice-pack", harmony_voice_pack(), "voice.youmopack")
        if not re.match(r"voice-pack \d", said):
            raise Blocked(f"语音包没导进去：{said}")

    def hear(self, wav):
        """[wav] (16 kHz mono) what the keyboard's microphone hears from now to the next baseline: needs no grant"""
        said = self._uat_voice("voice-clip", wav, "clip.wav")
        if said != "voice-clip":
            raise Blocked(f"录音没放进去：{said}")

    def package(self):
        """the installed UAT build: "main" carries its text pack, "nopack" does not"""
        dump = self.hdc.sh(f"bm dump -n {HARMONY_BUNDLE}")
        if '"entry"' not in dump:
            raise Blocked(f"鸿蒙上没装幽默输入法：{dump.strip()[:80]}")
        return "main" if '"textpack"' in dump else "nopack"

    def install(self, directory):
        """the package in [directory] in place of the one there: its HAP, then its text pack's HSP"""
        files = [os.path.join(directory, f) for f in ("entry-default-signed.hap", "textpack-default-signed.hsp")]
        self.hdc.sh(f"bm uninstall -n {HARMONY_BUNDLE}")
        for f in files:
            if os.path.exists(f):
                said = self.hdc.install(f)
                if "successfully" not in said:
                    raise Blocked(f"没装上 {f}：{said.strip()[-160:]}")
        self.hdc.sh(f"ime -e {HARMONY_BUNDLE} -f; ime -s {HARMONY_BUNDLE}")
        # told of the build before
        self.signed_group = None
        self._keys = None

    def free_mb(self):
        """what is free of the device's data partition; None where df does not say"""
        m = re.search(r"^\S+\s+\d+\s+\d+\s+(\d+)\s+\d+%", self.hdc.sh("df -k /data/local/tmp"), re.M)
        return int(m[1]) // 1024 if m else None

    def room(self, least=1200):
        """the emulator started anew where less than [least] MB is free: each pack imported and deleted since it started
        keeps its size of the disk till then, and an import that finds none fails the case"""
        free = self.free_mb()
        if free is None or free >= least or not self.serial.startswith(("127.0.0.1:", "localhost:")):
            return
        self.hdc.restart()
        self._keys = None
        free = self.free_mb()
        if free is not None and free < least:
            raise Blocked(f"鸿蒙的存储重启后只剩 {free} MB，导入资源包要 {least} MB：清 {HARMONY_DOWNLOAD}")

    def width(self):
        return int(re.findall(r"-?\d+", self.hdc.layout().get("attributes", {}).get("bounds", "[0,0][0,0]"))[2])

    def hold(self, i):
        """the bar's i-th candidate held: its menu's lines"""
        self._need("长按候选")
        bar = self._bar()
        if not 0 < i <= len(bar):
            raise Fail(f"没有第 {i} 个候选：{[t for t, _ in bar]}")
        x, y = _middle(bar[i - 1][1]["bounds"])
        self.hdc.sh(f"uitest uiInput longClick {x} {y}")
        time.sleep(0.8)
        return self.menu_lines()

    def hold_node(self, id):
        """the node of id held (a candidate in the opened grid): its menu's lines"""
        node = self._node(id)
        if not node:
            raise Blocked(f"鸿蒙的键盘上找不到 {id}")
        x, y = _middle(node["bounds"])
        self.hdc.sh(f"uitest uiInput longClick {x} {y}")
        time.sleep(0.8)
        return self.menu_lines()

    def key_size(self):
        """the letters' width and row pitch in px, for a slide measured in rows (a fold's keys are wide and low)"""
        self._need("滑")
        (qx, qy), (wx, _), (_, ay) = (self._place(k, "滑") for k in "qwa")
        return wx - qx, ay - qy

    def slide(self, key, across, down=0):
        """a finger down on the key, moved so many key widths across and down, lifted"""
        self._need("滑")
        x, y = self._place(key, "滑")
        width = self.key_size()[0]
        self.hdc.sh(f"uinput -T -m {x} {y} {round(x + across * width)} {round(y + down * width)} 300")
        time.sleep(0.6)

    def write(self, strokes, *after):
        """the strokes (hw_strokes.py's, each a straight line to its end: uinput draws no other) written over the letters,
        one of a single place a tap, a number a wait in seconds; then those keys tapped. All in one shell command: hdc's pause between two would
        end the character"""
        self._need("写字")
        xs, ys = zip(*(self._place(k, "写字") for k in "qpzm"))
        left, top, wide, high = min(xs), min(ys), max(xs) - min(xs), max(ys) - min(ys)
        do = []
        for s in strokes:
            if isinstance(s, float):
                do.append(f"sleep {s}")
                continue
            (x, y), to = [(round(left + x * wide), round(top + y * high)) for x, y in (s[0], s[-1])]
            do.append(f"uinput -T -d {x} {y} -u {x} {y}" if len(s) == 1 else "uinput -T -m {} {} {} {} 120".format(x, y, *to))
        do += ["uinput -T -d {0} {1} -u {0} {1}".format(*self._place(k, "写字")) for k in after]
        self.hdc.sh("; ".join(do))

    def burst(self, keys):
        """tapped with no pause, in one injection"""
        self._need("连点")
        self.hdc.sh("uinput -T " + " ".join("-d {0} {1} -u {0} {1}".format(*self._place(k, "连点")) for k in keys))
        time.sleep(0.6)

    def both(self, one, other):
        """two fingers down together, a key each"""
        self._need("两指")
        self.hdc.sh("uinput -T -m " + " ".join("{0} {1} {0} {1}".format(*self._place(k, "两指")) for k in (one, other)) + " 80")
        time.sleep(0.6)
    def up_then(self, key, *keys):
        """key flicked up and keys tapped at once after it, sooner than the field answers on a slow machine"""
        self._need("连点")
        x, y = self._place(key, "连点")
        up = round(1.5 * (self._place("w", "连点")[0] - self._place("q", "连点")[0]))
        taps = " ".join("-d {0} {1} -u {0} {1}".format(*self._place(k, "连点")) for k in keys)
        self.hdc.sh(f"uinput -T -m {x} {y} {x} {y - up} 100; uinput -T {taps}")
        time.sleep(1.5)

    def kb(self, verb, *args):
        """a hardware keyboard's keys, as Device.kb (uat/tools/emu-keyboard.sh's verbs and names), by uinput -K"""
        self._need("按实体键盘")
        code = lambda k: HARMONY_HARD_KEYS[k] if k in HARMONY_HARD_KEYS else (
            2017 + ord(k.lower()) - ord("a") if len(k) == 1 and k.isalpha() else
            2000 + int(k) if len(k) == 1 and k.isdigit() else None)
        marks = {" ": "SPACE", "-": "MINUS", "=": "EQUAL", ",": "COMMA", ".": "DOT", "/": "SLASH", ";": "SEMI",
                 "'": "APOS"}
        names = [marks.get(ch, ch) for ch in args[0]] if verb == "type" else list(args)
        codes = [code(k) for k in names]
        if None in codes:
            raise Blocked(f"鸿蒙的实体键盘没有键 {names[codes.index(None)]!r}")
        if verb == "combo":
            downs = " ".join(f"-d {c}" for c in codes)
            ups = " ".join(f"-u {c}" for c in reversed(codes))
            self.hdc.sh(f"uinput -K {downs} {ups}")
        else:
            self.hdc.sh("; ".join(f"uinput -K -d {c} -u {c}" for c in codes))

    def hard_window(self):
        """the hardware keyboard's window, by its keyboard icon (None: not up), and whether the touch keyboard is"""
        layout = self.hdc.layout()
        return self._node("hw-keyboard", layout), self._node("keyboard", layout) is not None

    def hard_icon(self):
        """the window's keyboard icon tapped"""
        self._tap_node("hw-keyboard")
        time.sleep(1.0)

    def long_pick(self, which):
        bar = [t for t, _ in self._bar()]
        i = next((i for i, t in enumerate(bar) if t == which or t.split(" ", 1)[0] == which), None)
        if i is None:
            raise Fail(f"没有候选 {which!r}：{bar}")
        return list(self.hold(i + 1))

    def tap_key_at(self, key, fx, fy):
        id = HARMONY_KEYS.get(key, key)
        self._keys = self._key_places()
        if id not in self._keys:
            raise Blocked(f"鸿蒙的键盘上没有键 {id!r}")
        l, t, r, b = self._boxes[id]
        self._click(int(l + (r - l) * fx), int(t + (b - t) * fy))

    def hold_key(self, key, ms=900):
        id = HARMONY_KEYS.get(key, key)
        self._keys = self._key_places()
        if id not in self._keys:
            raise Blocked(f"鸿蒙的键盘上没有键 {id!r}")
        self.keep(id, ms)

    def bar_texts(self):
        return [t for t in _layout_texts(self.hdc.layout()) if t]

    def menu_texts(self):
        return list(self.menu_lines())

    def keep(self, key, ms):
        """a finger kept on the key"""
        self._need("按住")
        x, y = self._place(key, "按住")
        self.hdc.sh(f"uinput -T -d {x} {y} -i {ms} -u {x} {y}")
        time.sleep(0.6)

    def menu_lines(self):
        got = _layout_nodes(self.hdc.layout(), "menu-")
        return {a.get("text", ""): k for k, a in got.items() if k != "menu-out"}

    def menu_tap(self, label):
        lines = self.menu_lines()
        if label not in lines:
            raise Fail(f"菜单里没有「{label}」：{list(lines)}")
        self._tap_node(lines[label])

    def undone(self):
        """撤销 tapped in the notice of what a menu's line did: (the notice, the candidates before the tap). In one read
        of the screen: the notice stays 3 s"""
        layout = self.hdc.layout()
        said, undo = self._node("said", layout), self._node("undo-act", layout)
        if not said or not undo:
            raise Fail("没有带撤销的提示")
        self._click(*_middle(undo["bounds"]))
        time.sleep(0.6)
        return said.get("text", ""), [t for t, _ in self._bar(layout)]

    def told(self):
        """what the page's field told the app it holds (onChange)"""
        return self._text("try-told", "读 App 收到的字")

    def menu_node(self, id):
        """the open long-press menu's line of id, the menu scrolled to it: it is as high as the keyboard, and a line under
        its fold is in no layout. None where the menu ends without it"""
        prefix, last = id.rsplit("-", 1)[0] + "-", None
        for _ in range(6):
            lines = _layout_nodes(self.hdc.layout(), prefix)
            if id in lines:
                return lines[id]
            low = max(lines.values(), key=lambda n: _middle(n["bounds"])[1], default=None)
            if low is None or low["bounds"] == last:
                return None
            last = low["bounds"]
            x, y = _middle(last)
            self.hdc.sh(f"uitest uiInput swipe {x} {y} {x} {max(y - 300, 1)} 1000")
            time.sleep(0.6)
        return None

    def menu_lines_of(self, prefix):
        """every line of the open long-press menu by its text, those under its fold too: {text: id}"""
        found = {}
        for _ in range(6):
            lines = _layout_nodes(self.hdc.layout(), prefix)
            down = sorted(lines, key=lambda k: _middle(lines[k]["bounds"])[1])
            new = {lines[k].get("text", ""): k for k in down if k not in found.values()}
            if not new:
                return found
            found.update(new)
            x, y = max((_middle(n["bounds"]) for n in lines.values()), key=lambda p: p[1])
            self.hdc.sh(f"uitest uiInput swipe {x} {y} {x} {max(y - 300, 1)} 1000")
            time.sleep(0.6)
        return found

    def _tap_node(self, id):
        # what opened it may still be moving in, and on a loaded machine a dump comes back without the keyboard
        end = time.time() + 3
        while not (node := self._node(id)):
            if time.time() >= end:
                raise Blocked(f"鸿蒙的 App 页上找不到 {id}")
            time.sleep(0.3)
        self._click(*_middle(node["bounds"]))
        time.sleep(0.6)

    def open_bar(self):
        """the toolbar opened where it is shut: › tapped until its ⋯ is there, as a loaded emulator can hold the finger's
        lift back past 长按延迟, and › held does nothing"""
        for _ in range(3):
            # the toolbar left open has its ⋯: › would shut it
            layout = self.hdc.layout()
            if self._node("bar-more", layout) or not self._node("bar-menu", layout):
                return
            self._tap_node("bar-menu")

    def bar(self, key):
        """the idle bar's button of key tapped: on the bar, in the toolbar shut, or behind ⋯"""
        if not self._node(f"bar-{key}"):
            self.open_bar()
        if not self._node(f"bar-{key}") and self._node("bar-more"):
            self._tap_node("bar-more")
        self._tap_node(f"bar-{key}" if self._node(f"bar-{key}") else f"more-{key}")

    def fill(self, id, text, over=False):
        """text put into the app's field of id by the system, past the keyboard: after what it holds, or over it"""
        node = self._node(id)
        if not node:
            raise Blocked(f"鸿蒙的 App 页上找不到 {id}")
        x, y = _middle(node["bounds"])
        if over:
            self._click(x, y)
            time.sleep(0.5)
            self.hdc.sh("uitest uiInput keyEvent 2072 2017; uitest uiInput keyEvent 2055")
        self.hdc.sh(f"uitest uiInput inputText {x} {y} '{text}'")
        time.sleep(0.8)

    def _back_home(self):
        """from a page of the app to its home page"""
        for _ in range(6):
            layout = self.hdc.layout()
            if self._node("open-settings", layout):
                break
            if any(self._node(id, layout) for id in ("pack-import", *HARMONY_FIELDS.values())):
                # there, scrolled to the field: another Back, once the keyboard is away, would leave the app
                if self._node("keyboard", layout) or self._node("gate", layout):
                    self.hdc.sh("uitest uiInput keyEvent Back")
                    time.sleep(0.6)
                self._scroll_to("open-settings", back=True)
                break
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)

    def _open_settings(self, key):
        """from the app's home, 设置 and the page of it that settings-<key> is on"""
        self._tap_node("open-settings")
        if self._node("settings-no-group"):
            raise Blocked("这个鸿蒙包没有应用数据组，键盘看不到设置")
        if page := harmony_setting_page(key):
            self._scroll_to(f"settings-cat-{page}")
            self._tap_node(f"settings-cat-{page}")

    def look(self, dark=None, font=None):
        """the app's colours (dark: "on", "off", "system") and text size (font: a scale, 1 the system's) set by its uat
        build (UatReset.ets uatLook): the system's own switches are pages of its settings app"""
        self._need("深色模式和字号")
        args = (f" --ps dark {dark}" if dark else "") + (f" --ps font {font}" if font is not None else "")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE} --ps uat look{args}")
        time.sleep(2)

    def settings_page(self, page):
        """设置's home, then its page (a key of HARMONY_SETTING_PAGES, or a home row: voice, hardware, backup, about);
        None: the home alone"""
        self._back_home()
        self._tap_node("open-settings")
        if page:
            row = f"settings-{page}" if page in HARMONY_SETTING_HOME else f"settings-cat-{page}"
            self._scroll_to(row)
            self._tap_node(row)
        time.sleep(0.6)

    def app_page(self, row, refuse=True):
        """the app's 设置 page, then its row settings-<row>'s page"""
        self._back_home()
        self._open_settings(row)
        self._scroll_to(f"settings-{row}")
        self._tap_node(f"settings-{row}")
        if refuse:
            self._refuse_permission()

    def _refuse_permission(self):
        """the system's dialog for a permission the page just opened asks for (剪贴板 asks to read the pasteboard where the
        HAP declares it) refused: it covers the page, and Back does not shut it"""
        buttons = _layout_nodes(self.hdc.layout(), "permission_dialog_vertical_button_")
        if buttons:
            self._click(*_middle(buttons[max(buttons)]["bounds"]))
            time.sleep(0.8)
        else:
            self.answer_permission("不允许", "禁止", "Deny")

    def answer_permission(self, *choices):
        """the first of choices there is tapped in the system's permission dialog; once refused it is 设置's own sheet that
        is asked, where a choice is done by the button under the list. Whether there was one"""
        layout = self.hdc.layout()
        choice = next(filter(None, (_layout_text(layout, t) for t in choices)), None)
        if not choice:
            return False
        done = next(filter(None, (_layout_text(layout, t) for t in ("确定", "Confirm"))), None)
        self._click(*_middle(choice["bounds"]))
        time.sleep(0.8)
        if done:
            self._click(*_middle(done["bounds"]))
            time.sleep(0.8)
        return True

    def _scroll_to(self, id, back=False):
        """the page scrolled until id is well on the screen, not under its bottom edge or the gesture bar; back: towards
        the page's top"""
        for _ in range(12):
            layout = self.hdc.layout()
            node = self._node(id, layout)
            bottom = int(re.findall(r"-?\d+", layout.get("attributes", {}).get("bounds", "[0,0][0,2400]"))[3]) or 2400
            if node and 0 < _middle(node["bounds"])[1] < bottom * 0.85:
                return
            ends = (bottom * 2 // 5, bottom * 3 // 4) if back else (bottom * 3 // 4, bottom * 2 // 5)
            self.hdc.sh(f"uitest uiInput swipe 600 {ends[0]} 600 {ends[1]} 2000")
            time.sleep(0.6)

    def hard_settings(self, **chosen):
        """设置 → 实体键盘: a list's option chosen by its name (window, orientation, page_size), a switch turned (shortcuts),
        the font size dragged to its end (font="max"); then the field again"""
        self._need("实体键盘设置页")
        self.app_page("hardware")
        for key, value in chosen.items():
            id = "hard-" + key.replace("_", "-")
            node = self._node(id)
            if not node:
                raise Blocked(f"鸿蒙的实体键盘设置页上没有 {id}")
            if isinstance(value, bool):
                if node.get("checked") != str(value).lower():
                    self._tap_node(id)
            elif key == "font":
                x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", node["bounds"]))
                y = (y1 + y2) // 2
                self.hdc.sh(f"uitest uiInput swipe {x1 + 10} {y} {x2 + 40} {y} 600")
                time.sleep(0.8)
            else:
                self._tap_node(id)
                # the menu's option is laid out after the list's own text of the same words
                options = []
                stack = [self.hdc.layout()]
                while stack:
                    n = stack.pop()
                    a = n.get("attributes", {})
                    if a.get("text") == value and a.get("bounds") and a.get("id") != id:
                        options.append(a)
                    stack.extend(reversed(n.get("children", [])))
                if not options:
                    raise Blocked(f"鸿蒙的实体键盘设置页上没有「{value}」")
                self._click(*_middle(options[-1]["bounds"]))
                time.sleep(0.8)
        self.back_to_field()

    def back_to_field(self):
        """from a page of 设置 to the home page's field"""
        self._back_home()
        self.open_field("text")
        time.sleep(2)

    def restart(self, name):
        """the app and the keyboard killed, the app started, the field of name the first one focused"""
        self.hdc.sh(f"aa force-stop {HARMONY_BUNDLE}")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        time.sleep(3)
        self.open_field(name)
        time.sleep(3)

    def switch(self, key, *states):
        """the app's 设置 page, its switch of key turned to each of states in turn, and back to the field"""
        self._need(f"设置里的 {key}")
        self._back_home()
        self._open_settings(key)
        self._scroll_to(f"settings-{key}")
        for on in states:
            if (self._node(f"settings-{key}") or {}).get("checked") != str(on).lower():
                self._tap_node(f"settings-{key}")
        self._back_home()
        self.open_field("text")
        time.sleep(2)

    def choose_keyboard(self, slot, name):
        """the app's 设置 page, slot's keyboard (pinyin, shuangpin, english) chosen by its name, and back to the field"""
        self.choose_option(f"{slot}-keyboard", name)

    def choose_option(self, key, name):
        """the app's 设置 page, key's list opened and name chosen of it, and back to the field"""
        self._need(f"设置里的 {name}")
        self._home()
        self._open_settings(key)
        self._scroll_to(f"settings-{key}")
        # the menu's item, not the page's group or row of the same name (拼音 → 九键)
        before = set(_layout_all(self.hdc.layout(), name))
        self._tap_node(f"settings-{key}")
        rows = [b for b in _layout_all(self.hdc.layout(), name) if b not in before]
        if not rows:
            raise Blocked(f"鸿蒙的设置页上没有「{name}」")
        self._click(*_middle(rows[0]))
        time.sleep(0.8)
        self._back_home()
        self.hdc.sh("hilog -r")
        self._shown_anew()

    def import_layout(self, local):
        """设置 → 布局, local imported and put to use where the page offers it, then the field again: what the page said"""
        self._need("布局页")
        self._home()
        self._open_settings("layouts")
        self._scroll_to("settings-layouts")
        self._tap_node("settings-layouts")
        name = "uat-" + os.path.basename(local)
        self.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}")
        self._tap_node("layouts-add")
        self._click(*_middle(_layout_text(self.hdc.layout(), "导入布局文件")["bounds"]))
        self._choose(name)
        self._await("layout-sheet-ok", "布局的导入确认")
        said = (self._node("layout-sheet-text") or {}).get("text", "")
        self._tap_node("layout-sheet-ok")
        time.sleep(1)
        layout = self.hdc.layout()
        if slots := _layout_nodes(layout, "layout-slot-"):
            for slot in slots:
                self._tap_node(slot)
            self._tap_node("layout-sheet-ok")
        elif use := _layout_text(layout, "用"):
            self._click(*_middle(use["bounds"]))
        else:
            raise Fail(f"导入后没问用在哪：{said}")
        time.sleep(1)
        self.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")
        for _ in range(2):
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)
        self.hdc.sh("hilog -r")
        self._shown_anew()
        return said

    def _shown_anew(self):
        """the field tapped, and its keyboard's keys logged: on a busy machine seconds later"""
        self._refocus()
        end = time.time() + 20
        while not (keys := self._key_places()) and time.time() < end:
            time.sleep(0.5)
        self._keys = keys

    def _import_pack(self):
        """a text pack imported where the app says there is none it can use; a case's start leaves the pack, so a run's
        first case alone waits for it, and one after a case that deleted it"""
        # under the steps, below a phone's screen while there are steps left to explain
        self._scroll_to("pack-import")
        # the page looks for the pack as it opens, and says nothing till it has looked
        for _ in range(20):
            state = (self._node("pack-state") or {}).get("text", "")
            if state and state != "文字包现在读不了":
                break
            time.sleep(0.5)
        # Index.ets's words for a build without the data group; with no pack of its own the keyboard only gates, a case would fail on nothing of its own
        if state.startswith("读不到和键盘共用的数据"):
            self._scroll_to("open-settings", back=True)
            # the app's own pack types without the group, and is no step to do
            if not self._node("home-step-pack"):
                return
            raise Blocked("这个鸿蒙包里没有文字包，又没有应用数据组导入不了：用 TEXT_PACK=… 或 YOUMO_OHOS_PROFILE=agc-debug 编")
        if not self._node("pack-import") or re.match(r"(文字包|随应用自带，|正在用导入的|导入的 v\d+ 打不开，正在用自带的) ?v\d+（", state):
            self._scroll_to("home-step-on", back=True)
            return
        said = self._import_file(self.pack_file())
        self._scroll_to("home-step-on", back=True)
        if not said.startswith("已导入"):
            raise Blocked(f"鸿蒙的 App 没导入文字包：{said}")

    def pack_file(self):
        pack = harmony_pack()
        if not pack or not os.path.isfile(pack):
            raise Blocked("没有给鸿蒙导入的文字包：HARMONY_TEXT_PACK 指一个，或先 ./gradlew :app:packTextPack")
        return pack

    def _import_file(self, local):
        """the app's 导入文字包, local picked in the system's file picker: what the page says at the end"""
        name = "uat-" + os.path.basename(local)
        self.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}")
        try:
            self._tap_node("pack-import")
            self._choose(name)
            end = time.time() + 120
            while not (said := self._node("pack-said")):
                if time.time() >= end:
                    raise Blocked("鸿蒙的 App 120 s 没导完文字包")
                time.sleep(1)
        except Blocked:   # a pack left there would fill the emulator
            self.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")
            raise
        if "there" not in self.hdc.sh(f"ls {HARMONY_DOWNLOAD}/{name} && echo there"):
            raise Fail("导入以后，下载里的原文件没有了")
        self.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")
        return said["text"]

    def _choose(self, name):
        """name, of the downloads, picked in the system's file picker that is open"""
        # an emulator started anew can be in English; the app opens the picker in Download, an older one in 最近
        steps = [("浏览", "Browse"), ("我的手机", "My phone"), ("Download", "Download")]
        end = time.time() + 30
        while time.time() < end:
            layout = self.hdc.layout()
            if node := _layout_text(layout, name):
                self._click(*_middle(node["bounds"]))
                time.sleep(1)
                return
            for i, (text, english) in enumerate(steps):
                if node := _layout_text(layout, text) or _layout_text(layout, english):
                    self._click(*_middle(node["bounds"]))
                    del steps[:i + 1]
                    time.sleep(1)
                    break
            else:
                time.sleep(0.5)
        raise Blocked(f"鸿蒙的文件选择器里找不到「{name}」，屏上是 {self._shown()}")

    def themes_page(self):
        """the app's 设置 → 主题, from the home page"""
        self._need("主题页")
        self._home()
        self._open_settings("themes")
        self._scroll_to("settings-themes")
        self._tap_node("settings-themes")
        self._await("theme-pixel", "主题页")

    def _await(self, id, what, timeout=30):
        end = time.time() + timeout
        while not (node := self._node(id)):
            if time.time() >= end:
                raise Fail(f"{timeout} s 没等到{what}（{id}）")
            time.sleep(0.5)
        return node

    def import_theme(self, local):
        """主题's ＋ → 导入主题文件 with local picked: the sheet's title and text, or ("", what refused it)"""
        name = os.path.basename(local)
        self.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}")
        self._tap_node("themes-add")
        self._click(*_middle(_layout_text(self.hdc.layout(), "导入主题文件")["bounds"]))
        self._choose(name)
        end = time.time() + 70
        while True:
            layout = self.hdc.layout()
            if self._node("theme-sheet-title", layout):
                got = self._node("theme-sheet-title", layout)["text"], self._node("theme-sheet-text", layout)["text"]
                break
            if _layout_text(layout, "导入错误"):
                texts = [t for t in _layout_texts(layout) if t]
                got = "", texts[texts.index("导入错误") + 1]
                self._click(*_middle(_layout_text(layout, "确定")["bounds"]))
                time.sleep(0.6)
                break
            if time.time() >= end:
                raise Fail("70 s 没导入完主题")
            time.sleep(0.5)
        self.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")
        return got

    def theme_cards(self):
        return [k[len("theme-"):] for k in _layout_nodes(self.hdc.layout(), "theme-") if not k.startswith("theme-version-")]

    def leave_themes(self):
        """from the themes page to the home page, its field tapped"""
        for _ in range(2):
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.8)
        self._refocus()

    def delete_theme(self, name):
        """the theme's card held, 删除, 删除"""
        x, y = _middle(self._node(f"theme-{name}")["bounds"])
        self.hdc.sh(f"uitest uiInput longClick {x} {y}")
        for _ in range(2):
            time.sleep(1)
            self._click(*_middle(_layout_text(self.hdc.layout(), "删除")["bounds"]))
        time.sleep(1.5)

    def backup_page(self):
        """the app's 设置 → 备份与恢复, from the home page, once it has looked for a restore to go on with"""
        self._need("备份页")
        self._home()
        self._open_settings("backup")
        self._scroll_to("settings-backup")
        self._tap_node("settings-backup")
        self._await("backup-undo", "备份页")
        self._backup_done("备份页")

    def _backup_done(self, what):
        end = time.time() + 60
        while self._node("backup-busy", layout := self.hdc.layout()):
            if time.time() >= end:
                raise Fail(f"60 s 没做完：{what}")
            time.sleep(0.5)
        return [t for t in _layout_texts(layout) if t]

    def make_backup(self, local):
        """备份全部, saved among the downloads and received into local"""
        self._tap_node("backup-export")
        end = time.time() + 60
        while ".youmobackup" not in " ".join(filter(None, _layout_texts(layout := self.hdc.layout()))):
            if time.time() >= end:
                raise Fail("60 s 没等到存文件的页")
            time.sleep(0.5)

        def tappable(node):
            a = node.get("attributes", {})
            if a.get("type") == "Column" and a.get("clickable") == "true":
                yield _middle(a["bounds"])
            for c in node.get("children", []):
                yield from tappable(c)
        # the picker's ✓, which has no text: the last at its top right
        self._click(*max(tappable(layout), key=lambda m: m[0] - m[1]))
        time.sleep(1)
        said = self._backup_done("备份全部")
        files = self.hdc.sh(f"find {HARMONY_STORAGE} -name 'youmo_*.youmobackup' 2>/dev/null").split()
        if not files:
            raise Fail(f"没找到存下的备份：{said[-6:]}")
        self.hdc.recv(files[-1], local)
        self.hdc.sh(f"rm -f {' '.join(files)}")
        return said

    def read_backup(self, local):
        """从备份恢复 with local picked: the question asked, or what refused it"""
        name = "uat-" + os.path.basename(local)
        self.hdc.send(local, f"{HARMONY_DOWNLOAD}/{name}")
        self._tap_node("backup-import")
        self._choose(name)
        said = self._backup_done("读备份")
        self.hdc.sh(f"rm -f {HARMONY_DOWNLOAD}/{name}")
        return (self._node("backup-question") or {}).get("text") or " ".join(said)

    def restore_read(self):
        """the question answered 恢复, and done"""
        self._tap_node("backup-restore")
        return self._backup_done("恢复")

    def undo_restore(self):
        self._tap_node("backup-undo")
        self._click(*_middle(_layout_text(self.hdc.layout(), "确定")["bounds"]))
        time.sleep(0.6)
        return self._backup_done("撤销")

    def tap_and_kill(self, id, wait):
        """id tapped, and wait seconds later the app and the keyboard killed and the app started again"""
        x, y = _middle(self._node(id)["bounds"])
        self.hdc.sh(f"uitest uiInput click {x} {y}; sleep {wait}; aa force-stop {HARMONY_BUNDLE}")
        self.hdc.sh(f"ime -s {HARMONY_BUNDLE}")
        self.hdc.sh(f"aa start -a EntryAbility -b {HARMONY_BUNDLE}")
        time.sleep(3)

    def hold_emoji(self):
        """the emoji panel's first emoji held: how many choices it opens"""
        x1, y1, x2, y2 = map(int, re.findall(r"-?\d+", self._node("emoji-list")["bounds"]))
        # under the section's header
        self.hdc.sh(f"uitest uiInput longClick {x1 + (x2 - x1) // 14} {y1 + (y2 - y1) // 3}")
        time.sleep(0.8)
        return len(_layout_nodes(self.hdc.layout(), "choice-"))

    def _home(self):
        """the app's home page without the keyboard over it"""
        layout = self.hdc.layout()
        if self._node("keyboard", layout) or self._node("gate", layout):
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.6)
        if not self._node("pack-import"):
            self._scroll_to("pack-import")
            there = self._node("pack-import")
            self._scroll_to("home-step-on", back=True)
            if not there:
                raise Blocked("鸿蒙的 App 不在首页，或这个包没有应用数据组，导入不了文字包")
        elif not self._node("open-settings"):
            # a turn of the screen leaves the page scrolled to the field
            self._scroll_to("open-settings", back=True)

    def import_pack(self, local=None):
        """the home page's 导入文字包 with local (the run's text pack), then the field again: what the page said"""
        self._need("导入文字包")
        self._home()
        said = self._import_file(local or self.pack_file())
        self._refocus()
        return said

    def delete_pack(self):
        """the home page's 删除, confirmed, then the field again"""
        self._need("删除文字包")
        self._home()
        self._tap_node("pack-delete")
        yes = _layout_text(self.hdc.layout(), "删除", but="pack-delete")
        if not yes:
            raise Blocked("鸿蒙的 App 没问要不要删除文字包")
        self._click(*_middle(yes["bounds"]))
        time.sleep(0.6)
        self._refocus()

    def _refocus(self):
        self.open_field("text")
        time.sleep(2)

    def gate(self):
        """the title of the notice over the keyboard; empty for none"""
        return self._text("gate-title", "读键盘上的提示页")

    def pack_state(self):
        """the home page's line of the text pack; the keyboard put away and the page scrolled when it is under them"""
        self._need("读首页上文字包的状态")
        if self._node("pack-state"):
            return self._text("pack-state", "读首页上文字包的状态")
        return (self.home_node("pack-state") or {}).get("text", "")

    def home_node(self, id):
        """a node of the home page, the keyboard put away and the page scrolled to it when they hide it, then the
        keyboard back as it was: the case goes on typing"""
        if node := self._node(id):
            return node
        up = self._node("keyboard") or self._node("gate")
        if up:
            self.hdc.sh("uitest uiInput keyEvent Back")
            time.sleep(0.6)
        self._scroll_to(id)
        node = self._node(id)
        if up:
            self._scroll_to(HARMONY_FIELDS["text"], back=True)
            self._refocus()
        return node

    def _set_methods(self, want):
        """the app's 输入法 page to list want, in order"""
        layout = self.hdc.layout()
        if not self._node("open-settings", layout):
            return
        self._tap_node("open-settings")
        if self._node("settings-no-group"):
            if len(want) > 2:
                raise Blocked("这个鸿蒙包没有应用数据组，加的输入法键盘收不到")
        else:
            self._tap_node("settings-cat-methods")
            self._tap_node("settings-methods")
            for im in want:
                if not self._node(f"method-{im}"):
                    self._tap_node("method-add")
                    self._scroll_to(f"method-add-{im}")
                    self._tap_node(f"method-add-{im}")
            for im in [i for i in self._methods() if i not in want]:
                self._tap_node(f"method-remove-{im}")
            for at, im in enumerate(want):
                for _ in range(self._methods().index(im) - at):
                    self._tap_node(f"method-up-{im}")
        self._back_home()

    def _methods(self):
        rows = _layout_nodes(self.hdc.layout(), "method-up-")
        return [k[len("method-up-"):] for k in sorted(rows, key=lambda k: _middle(rows[k]["bounds"])[1])]


def ime_ready(d):
    """after a clear the engine prepares its data on the first keyboard: wait for candidates"""
    d.type("ni", after=0.3)
    c = d.cands(timeout=60)
    if not c:
        raise Blocked("the engine gave no candidates in 60 s")
    d.bksp(3)


def ensure_ime(d):
    """ours as the current keyboard. After `pm clear` the system may fall back to its own keyboard
    a moment after `ime set` (seen: LatinIME), so set it until it holds"""
    stable = 0
    for _ in range(20):
        cur = d.sh("settings get secure default_input_method").strip()
        if cur == IME:
            stable += 1
            if stable >= 2:
                return
        else:
            stable = 0
            d.sh(f"ime enable {IME}; ime set {IME}")
        time.sleep(0.7)
    raise Blocked(f"输入法设不成幽默：{cur}")


# baselines "B0-<x>": B0, then this input method added and switched to by the globe key; the third is 双拼's 键盘
IM_BASES = {"B0-五笔": ("五笔", "五笔", None),
            "B0-二笔": ("二笔", "二笔", None), "B0-仓颉": ("仓颉", "仓颉", None),
            "B0-双拼": ("双拼", "双拼", None), "B0-小鹤双拼": ("双拼", "双拼", None),
            "B0-自然码": ("自然码", "自然码", None), "B0-五笔拼音": ("五笔拼音", "五笔拼音", None),
            "B0-笔画": ("笔画", "笔画", None),
            "B0-英文": (None, "英文", None),
            "B0-18键": ("双拼", "双拼", "18 键"), "B0-九键双拼": ("双拼", "双拼", "九键")}
# baselines that are B0 with 拼音's 键盘 set to this; the space key still names 拼音
PINYIN_KEYBOARDS = {"B0-14键": "14 键", "B0-拼音18键": "18 键", "B0-九键": "九键", "B0-注音九键": "注音九键", "B0-注音全键盘": "注音全键盘"}


def block_candidate(d, which, note):
    """long-press the candidate which, shoot the menu, then 屏蔽 and its confirmation (a row of its
    own); returns the menu's texts, then the confirmation's"""
    if d.platform != "android":
        menu = d.long_pick(which)
        d.shot("full", note)
        check("屏蔽" in menu, f"长按「{which}」的菜单里没有屏蔽：{menu[:12]}")
        d.menu_tap("屏蔽")
        confirm = d.menu_texts()
        d.menu_tap("确定屏蔽")
        time.sleep(0.8)
        return menu + confirm
    menu = d.long_pick(which)
    d.shot("full", note)
    check("屏蔽" in menu, f"长按「{which}」的菜单里没有屏蔽：{[t for t in menu if len(t) < 12][:12]}")
    d.tap_text("屏蔽", where="all", scroll=False, after=0.6)
    confirm = d.screen().texts(where="all")
    d.shot("full", note + "：点屏蔽后的确认")
    d.tap_text("确定屏蔽", where="all", scroll=False, after=0.8)
    return menu + confirm


def add_im(d, name):
    """settings 输入法 → 添加 → name"""
    d.hide_keyboard()
    d.open_settings()
    d.goto("输入法")
    d.tap_text("添加", scroll=False, after=1.2)
    # the whole name: 五笔 is not 五笔拼音
    s = d.screen()
    n = next((k for k in s.app() if k.text == name), None)
    if n:
        d.tap(n.c, 1.2)
    else:
        # scrolled to: landscape (B0-横屏) shows only the top of the list
        d.tap_text(name, after=1.2)
    s = d.screen()
    if not any(n.text == name for n in s.app()):
        raise Blocked(f"添加「{name}」后输入法页是 {s.texts()[:8]}")


@both_builds
def clear_keeping_packs(d):
    """the app's data cleared as `pm clear` does, but for the resource packs (files/packs in its
    device-protected storage), imported once per device. A debug build's run-as deletes the rest, the
    input method disabled first so the system does not restart it halfway (ensure_ime turns it back
    on). A release build is not debuggable: pm clear, then the packs through the file picker"""
    if BUILD == "release":
        d.sh(f"pm clear {PKG}")
        skip_guide(d)
        import_packs_ui(d)
        # guide_done's one setting of the baselines, turned off as a user does
        gear(d, "英文")
        d.switch("句首自动大写", False)
        return
    # what pm clear resets besides the files: the microphone's denial flags and the per-app language (absent on API 29)
    d.sh(f"ime disable {IME}; am force-stop {PKG}; pm revoke {PKG} android.permission.RECORD_AUDIO 2>/dev/null; "
         f"pm clear-permission-flags {PKG} android.permission.RECORD_AUDIO user-set user-fixed 2>/dev/null; "
         f"cmd locale set-app-locales {PKG} --locales '' 2>/dev/null; "
         f"rm -rf /sdcard/Android/data/{PKG}/* /sdcard/Android/data/{PKG}/.[!.]* 2>/dev/null")
    # each step must succeed and is checked: a refused rm or failed cd would leave the last case's data under the next
    out = d.sh(f"run-as {PKG} sh -c " + shlex.quote(
        f"find /data/user/0/{PKG} -mindepth 1 -maxdepth 1 -exec rm -rf {{}} + && "
        f"cd /data/user_de/0/{PKG} && find . -mindepth 1 -maxdepth 1 ! -name files -exec rm -rf {{}} + && "
        f"{{ [ ! -d files ] || {{ cd files && find . -mindepth 1 -maxdepth 1 ! -name packs -exec rm -rf {{}} + ; }} ; }} && "
        f"[ -z \"$(ls -A /data/user/0/{PKG})\" ] && "
        f"[ -z \"$(ls -A /data/user_de/0/{PKG}/files 2>/dev/null | grep -vx packs)\" ] && echo cleared"))
    if "cleared" not in out:
        raise Blocked(f"run-as 清数据失败：{out.strip()[:120]}")
    guide_done(d)


def guide_done(d):
    """the guide and the version intros as a user past them has them: a cleared app keeping its packs is
    otherwise taken for an upgrade, and its intros open over the settings (21-guide.md sets its own)"""
    # and 句首自动大写 off, the baselines' one change (README 基线状态): the cases' English is written in lower case
    app_prefs(d, {"guide_pending": False, "intro_never": True, "intro_seen": "", "english_auto_caps": False})


def engine_probe(d, method="get", arg=None):
    """RustEngineProbe's answer as {key: value} (content call's Bundle[{k=v, ...}])"""
    out = d.sh(f"content call --uri {RUST_URI} --method {method}" + (f" --arg {arg}" if arg else ""))
    m = re.search(r"Bundle\[\{(.*)\}\]", out)
    if not m:
        raise Blocked(f"引擎探针没有回答：{out.strip()[:160]}")
    return dict(kv.split("=", 1) for kv in re.split(r", (?=\w+=)", m.group(1)) if "=" in kv)


def engine_check(d):
    """UAT_G12: the engine loaded (no failure told) and the files it maps as it starts all mapped. A case
    without its engine is blocked, never passed"""
    if not G12:
        return
    got = engine_probe(d)
    if got.get("failed") != "none":
        raise Blocked(f"引擎没能加载：failed={got.get('failed')} remakes={got.get('remakes')}")
    mapped = got.get("mapped", "?").split(",")
    missing = [n for n in RUST_OPENED if n not in mapped]
    if missing:
        raise Blocked(f"Rust 引擎没映射上：{missing}（mapped={got.get('mapped')}）")


def app_prefs(d, values):
    """the app's preferences file with [values] (bool, int or str) in place of those keys, the app stopped first
    (a running one writes back what it holds); pushed, as run-as reads /data/local/tmp"""
    prefs = f"/data/user/0/{PKG}/shared_prefs/{PKG}_preferences.xml"
    d.sh(f"am force-stop {PKG}")
    xml = prefs_xml(d.sh(f"run-as {PKG} cat {prefs} 2>/dev/null"), values)
    with tempfile.NamedTemporaryFile("w", suffix=".xml", delete=False, encoding="utf-8") as f:
        f.write(xml)
    try:
        d.adb("push", f.name, "/data/local/tmp/youmo-uat-prefs.xml", check=True)
    finally:
        os.unlink(f.name)
    out = d.sh(f"chmod 644 /data/local/tmp/youmo-uat-prefs.xml; run-as {PKG} sh -c " + shlex.quote(
        f"mkdir -p {os.path.dirname(prefs)} && cp /data/local/tmp/youmo-uat-prefs.xml {prefs} && echo wrote"))
    if "wrote" not in out:
        raise Blocked(f"run-as 写设置失败：{out.strip()[:120]}")


def prefs_xml(old, values):
    """the SharedPreferences file [old] (no <map>: none yet) with [values] (bool, int or str) in place of those keys"""
    try:
        root = ET.fromstring(old) if "<map" in old else ET.Element("map")
    except ET.ParseError as e:
        # written over, a file not read would lose every setting in it
        raise Blocked(f"读不懂设置文件：{e}") from None
    for el in [el for el in root if el.get("name") in values]:
        root.remove(el)
    for k, v in values.items():
        if isinstance(v, bool):
            ET.SubElement(root, "boolean", name=k, value=str(v).lower())
        elif isinstance(v, int):
            ET.SubElement(root, "int", name=k, value=str(v))
        else:
            ET.SubElement(root, "string", name=k).text = v
    return "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n" + ET.tostring(root, encoding="unicode") + "\n"


def skip_guide(d):
    """a release build cleared by pm clear opens on the full guide: 跳过引导, as a user past it"""
    d.sh(f"am start -W -n {MAIN}")
    s = d.wait(lambda x: x if x.find(text="跳过引导") or d.at_home(x) else None, timeout=20, what="引导或设置首页")
    if s.find(text="跳过引导"):
        d.tap(s.find(text="跳过引导").c, 1.0)


@both_builds
def reset(d, base, page):
    """the app as freshly installed (but for the resource packs), then the baseline"""
    clear_keeping_packs(d)
    d.sh("settings put system accelerometer_rotation 0; "
         "settings put system user_rotation 0; wm size reset; cmd uimode night no")
    d.rot = 0
    ensure_ime(d)
    d._keys = None
    if not base.startswith("B0"):
        raise Blocked(f"unknown baseline {base}")
    plug(d, base)
    # the microphone allowed again on every baseline (VO-01 revokes it itself)
    d.sh(f"pm grant {PKG} android.permission.RECORD_AUDIO 2>/dev/null")
    if d.voice or d.voice_fun:
        d.clip_mic()   # what the talks hear: Device.say's clips (the emulator runs with no audio)
    d.open_page("text")   # the engine's first load is waited for on the letters
    ime_ready(d)
    engine_check(d)
    if base != "B0-设置" and page != "text":
        d.open_page(page)
    if base == "B0-设置":
        d.hide_keyboard()
        d.open_settings()
    elif base in IM_BASES:
        name, label, keyboard = IM_BASES[base]
        if name:
            add_im(d, name)
            if name == "双拼":
                shuangpin_scheme(d, keyboard, "小鹤" if base == "B0-小鹤双拼" else "自然码")
            d.open_page(page)
        d.switch_im(label)
    elif base in PINYIN_KEYBOARDS:
        pinyin_keyboard(d, PINYIN_KEYBOARDS[base])
        d.open_page(page)
    elif base == "B0-横屏":
        d.rotate(1)
        d.open_page(page)
    elif base == "B0-手写":
        handwriting(d, True)
    elif base not in ("B0", "B0-实体", "B0-语音"):
        raise Blocked(f"unknown baseline {base}")


def handwriting(d, on, offered=True):
    """handwriting is the toolbar's 手写 toggle, kept across fields and restarts: lit for B0-手写, off
    for every other baseline. Where [offered] (every Chinese input method) a missing button blocks, so
    one left on is never unseen; English and a password field grey it out and a hardware keyboard has
    none"""
    tapped = False
    for _ in range(3):
        s = d.screen()
        b = s.find(desc="手写", where="ime")
        if not b and tapped and not on:
            # turned off while predictions show: that 手写 shows only while handwriting is on, so it goes rather than dims
            d._keys = None
            return
        if not b:
            if not offered and not on:
                return
            raise Blocked("工具栏上没有「手写」")
        if b.checked == on:
            d._keys = None
            return
        d.tap(b.c, 0.6)
        tapped = True
    raise Blocked(f"「手写」按钮点了没变成{'开' if on else '关'}")


def plug(d, base):
    """B0-实体: the emulator's USB keyboard plugged in; any other baseline: unplugged"""
    want = base == "B0-实体"
    # gesture nav while plugged: with no touch keyboard the IME window takes touches only over the nav bar, so accessibility under three-button nav leaves it out
    nav = "gestural" if want else "threebutton"
    overlay = f"com.android.internal.systemui.navbar.{nav}"
    changed = f"[x] {overlay}" not in d.sh(f"cmd overlay list android | grep -F '{overlay}'")
    if changed:
        d.sh(f"cmd overlay enable-exclusive --category {overlay}")
    if d.kb_plugged() != want:
        d.kb("up" if want else "down")
        changed = True
    if changed:
        time.sleep(3)


PREFILLED = ("long",)   # the test page's fields that come with text


def soft_reset(d, base, page):
    """between two cases on a clean state: nothing composing, an empty field, the start page"""
    plug(d, base)
    if base == "B0-设置":
        d.open_settings()
        return
    s = d.screen()
    want_rot = 1 if base == "B0-横屏" else 0
    if getattr(d, "rot", 0) != want_rot:   # a case turned the screen
        d.rotate(want_rot)
        s = d.screen()
    s = d.to_letters(s)   # a case left a number pad or a panel up
    fold = s.find(desc="隐藏工具栏", where="ime")   # a case left the toolbar open: the next starts closed
    if fold:
        d.tap(fold.c, 0.4)
    if page in PREFILLED:   # its text is part of the case: a fresh page
        d.open_page(page)
    else:
        if d.page != page or not d.field(s) or not s.find(rid="keyboard_view", where="ime"):
            d.open_page(page)
        d.clear()
    d.switch_im(IM_BASES[base][1] if base in IM_BASES else "拼音")
    # no button where handwriting is not offered: English, a password field, a hardware keyboard (no toolbar on screen)
    handwriting(d, base == "B0-手写", offered=base not in ("B0-英文", "B0-实体") and page != "password")


# scripts go by place where the tree tells too little: portrait 1080x2340 at 440 dpi, default keyboard height, three-button nav
BAR_BOTTOM = 1560                     # the toolbar / candidate bar's lower edge: the keys or a panel below
PANEL_TOP, PANEL_BOTTOM = 1550, 2090  # a panel's content (symbols, emoji, clipboard rows)


def check(ok, msg):
    if not ok:
        raise Fail(msg)


def has(cands, word):
    """word is a candidate (a candidate's comment, after a space, left out)"""
    return any(c == word or c.split(" ", 1)[0] == word for c in cands)


def first(cands):
    return cands[0].split(" ", 1)[0] if cands else ""


def home(d, *path):
    """the settings home, then each title in turn"""
    d.open_settings()
    if path:
        d.goto(*path)


def mark_place(d, way, place):
    """按键's 滑动图标位置 page: [way]'s (上滑, 下滑, 左滑, 右滑; on) mark put at [place], then back"""
    d.tap_text("滑动图标位置", after=1.0)
    d.tap_text(way, after=0.6)
    d.tap_text(place, after=0.6)
    d.back(0.8)


def choose(d, title, option):
    """a list preference: its row, then the option whose text starts with option (确定 if any)"""
    # the last page's 已修改 撤销 bar stays up over this one's bottom rows and takes a tap meant for them
    d.wait(lambda s: not s.find(rid="snackbar_text"), 10, step=0.15, what="the undo bar to go")
    d.tap_text(title, after=0.2 if not SLOW else 1.0, owe=None)

    def dialog(s):
        return s.find(rid="select_dialog_listview") or s.find(rid="alertTitle")

    before = d._tapped_on
    # as goto: a tap right after the page opened can be lost
    if d.wait_changed(before) == before:
        d.tap_text(title, after=0.2 if not SLOW else 1.0, owe=None)

    def opt(s):
        # the options in the dialog only: the row behind it shows the current value as its summary
        box = dialog(s)
        pool = [n for n in box.walk()] if box and box.rid == "select_dialog_listview" else s.app()
        return next((n for n in pool if n.text == option), None) or \
            next((n for n in pool if n.text.startswith(option) and n.text != title and n.rid != "summary"), None)
    try:   # the dialog up, then the option in it (bounds only: ended as soon as it shows)
        d.wait(dialog, 10, step=0.15)
        n = d.wait(opt, 5, step=0.15)
    except Blocked:
        raise Blocked(f"「{title}」里没有「{option}」：{d.screen().texts()[:12]}")
    d.tap(n.c, 0.3 if not SLOW else 1.0)
    # a 确定 only in a dialog still up: one fading out lets the tap through to the rows behind it
    s = d.screen()
    ok = s.find(text="确定") if dialog(s) else None
    if ok:
        d.tap(ok.c, 0.3 if not SLOW else 1.0)
    try:   # the dialog gone
        d.wait(lambda s: not dialog(s), 3, step=0.15)
    except Blocked:
        pass


def path_steps(pts, per_hop=6):
    """a finger down on the first point and over the others (touch steps), not lifted"""
    steps = [("down", *pts[0])]
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        steps += [("move", x0 + (x1 - x0) * i // per_hop, y0 + (y1 - y0) * i // per_hop)
                  for i in range(1, per_hop + 1)]
    return steps


def sym_char(d, ch):
    """a character from the 符 panel's 英文/常用/数学 categories"""
    d.press("符", after=1.0)
    for name in ("英文", "常用", "数学"):
        n = d.visible(name, d.screen(), where="ime")
        if n:
            d.tap(n.c, 0.6)
        for _ in range(4):
            s = d.screen()
            # a canvas-drawn cell has its symbol as words, not as a view's text
            m = next((m for m in s.ime() if (m.text or m.desc) == ch and m.c[0] > 200 and PANEL_TOP < m.c[1] < PANEL_BOTTOM), None)
            if m:
                d.tap(m.c, 0.9)
                d._keys = None
                return
            d.swipe((640, 2000), (640, 1700), 400)
    raise Blocked(f"符号面板里找不到「{ch}」")


def glide_on(d, im=None, page="text", add=None, option="滑行输入"):
    """通用输入 → 在键上划 set to option (滑行输入; 键盘手写 too) after adding the input method add, the test page, then im"""
    if add:
        add_im(d, add)
    home(d, "通用输入")
    choose(d, "在键上划", option)
    d.open_page(page)
    if im:
        d.switch_im(im)


def gear(d, im_name):
    """settings 输入法: the gear on an input method's row"""
    home(d, "输入法")
    s = d.screen()
    n = s.find(text=im_name)
    g = [k for k in n.parent.kids if k.cls == "ImageButton"] if n and n.parent else []
    if not g:
        raise Blocked(f"输入法页没有「{im_name}」的齿轮")
    d.tap(g[0].c, 1.2)


def pinyin_keyboard(d, option):
    """输入法 → 拼音's 键盘 set to option (全键盘, 18 键, 14 键, 九键, 注音九键 or 注音全键盘); stays on the page"""
    gear(d, "拼音")
    choose(d, "键盘", option)


def shuangpin_keyboard(d, option):
    """输入法 → 双拼's 键盘 set to option (全键盘, 18 键, 14 键 or 九键); stays on the page"""
    gear(d, "双拼")
    choose(d, "键盘", option)


def shuangpin_scheme(d, keyboard=None, scheme="自然码"):
    """输入法 → 双拼's 方案 set to 自然码, as most 双拼 baselines have it (a new install's is 小鹤), and its
    键盘 to keyboard if given; stays on the page"""
    gear(d, "双拼")
    choose(d, "双拼方案", scheme)
    if keyboard:
        choose(d, "键盘", keyboard)


# the grouped keyboards' codes and a tap's place are private use: none may reach a field
def has_keyboard_code(t):
    return any(unicodedata.category(c) == "Co" for c in t or "")


def keys_at(d, keys, at, after=0.6):
    """tap the letter or digit keys of keys one by one, the key at i where at[i] says: None its centre,
    or (fx, fy) within its bounds (0 left or top edge, 1 right or bottom), a finger off the middle"""
    if len(at) != len(keys):
        raise ValueError(f"at {at} for {keys}")
    if d.platform != "android":
        for ch, place in zip(keys, at):
            d.type(ch) if place is None else d.tap_key_at(ch, *place)
            time.sleep(0.3)
        time.sleep(after)
        return
    k = d.keys(refresh=True)
    s = d.screen()
    pts = []
    for ch, place in zip(keys, at):
        if ch not in k:
            raise Blocked(f"键盘上没有 {ch}：{sorted(k)[:20]}")
        if place is None:
            pts.append(k[ch])
            continue
        # the key's node by its centre (the nine keys' digit is no text of theirs)
        kb = s.find(rid="keyboard_view", where="ime")
        n = next((m for m in (kb.walk() if kb else []) if m.clickable and m.c == k[ch]), None)
        if not n:
            raise Blocked(f"键盘上没有 {ch} 的边界")
        fx, fy = place
        pts.append((int(n.b[0] + (n.b[2] - n.b[0]) * fx), int(n.b[1] + (n.b[3] - n.b[1]) * fy)))
    d.taps(pts, gap=0.3, after=after)


def swipe_settings(d, **values):
    """the keyboard's settings (bool or str) set, the test page's field up again and empty: Android's preferences
    file, iOS's launch arguments, HarmonyOS's uat build"""
    if d.platform == "android":
        app_prefs(d, values)
        d.open_page("text")
        d.clear()
    else:
        d.settings(**values)


def swipe_key(d, key, across, down=0, ms=200):
    """a finger down on key, moved so many letter widths across and down in ms, lifted"""
    if d.platform != "android":
        d.slide(key, across, down)
        return
    k = d.keys(refresh=True)
    (x, y), width = k[key], k["w"][0] - k["q"][0]
    d.swipe((x, y), (x + round(across * width), y + round(down * width)), ms, after=0.8)


def grouped_keys(d, groups, *, after=0.6, at=None, drift=None):
    """tap the 14 or 18 keys by their letters ("bn ui gh"), a key a word; "'" is the separator key.
    at: where across each key to tap, a value a word (0 left edge, 1 right; None centre), as the 14
    keys weigh a letter by the half tapped; drift: the index of the one key tapped with a few pixels'
    MOVE before the lift (Device.tap_drift)"""
    k = d.keys(refresh=True)
    s = d.screen() if at is not None else None
    if at is not None and len(at) != len(groups.split()):
        raise ValueError(f"at {at} for {groups}")
    pts = []
    for i, g in enumerate(groups.split()):
        name = "sep" if g == "'" else g
        if name == "sep":
            n = d.screen().find(desc="分词", where="ime")
            if not n:
                raise Blocked("键盘上没有分词键")
            pts.append(n.c)
            continue
        if name not in k:
            raise Blocked(f"键盘上没有 {g.upper()}：{sorted(k)[:20]}")
        if at is None or at[i] is None:
            pts.append(k[name])
            continue
        n = d.key_node(name, s)
        if not n:
            raise Blocked(f"键盘上没有 {g.upper()} 的边界")
        pts.append((int(n.b[0] + (n.b[2] - n.b[0]) * at[i]), k[name][1]))
    if drift is None:
        d.taps(pts, gap=0.3, after=after)
        return
    # the drifting tap is one input swipe: separate motionevent calls are slow enough to be a long press
    if pts[:drift]:
        d.taps(pts[:drift], gap=0.3, after=0.3)
    d.tap_drift(pts[drift], after=0.3)
    if pts[drift + 1:]:
        d.taps(pts[drift + 1:], gap=0.3, after=after)
    else:
        time.sleep(after)


HOST_PKG = "io.github.sraw.youmo.debug"
HOST = f"{HOST_PKG}/org.fcitx.fcitx5.android.input.TypingHostActivity"


def open_host(d, **extras):
    """the debug build's TypingHostActivity, a native EditText with what a web field cannot have:
    next=True (an IME_ACTION_NEXT field and a second one under it), noLearning=True
    (IME_FLAG_NO_PERSONALIZED_LEARNING), sensitiveClip="…" (that text on the clipboard marked
    sensitive), clip="…" with clipTimes=n. Not exported: started as root. A release run has no debug
    package: it is installed for this case as a host only, its input method disabled so the system
    has one 幽默输入法 (SET-01's wizard must see one), and removed when the case ends"""
    if BUILD == "release":
        # removed when the case ends, whoever installed it; registered once a case (clear() reopens it)
        if not any(getattr(u, "unhost", False) for u in d.after_case):
            u = lambda: unhost(d)   # noqa: E731
            u.unhost = True
            d.after_case.append(u)
        if not d.sh(f"pm path {HOST_PKG}").strip():
            apk = newest_apk("debug")
            if not apk:
                raise Blocked(f"正式包跑时要 debug 包当测试宿主：{no_apk('debug')}")
            d.adb("install", "-r", apk, check=True, timeout=600)
        d.sh(f"ime disable {HOST_PKG}/org.fcitx.fcitx5.android.input.FcitxInputMethodService")
        ensure_ime(d)
    args = " ".join(f"--ez {k} {str(v).lower()}" if isinstance(v, bool) else f"--ei {k} {v}" if isinstance(v, int) else f"--es {k} {shlex.quote(v)}"
                    for k, v in extras.items())
    # a new task each time: the extras of this start, not an instance left from another case
    d.root(f"am start -W -f 0x10008000 -n {HOST} {args}")
    d.wait(lambda s: s.find(rid="keyboard_view", where="ime") and d.field(s), 15, what="the test host's field")
    d.page = None
    # started afresh by clear() as a page is reloaded; the clip is not put on the clipboard again
    d.host = {k: v for k, v in extras.items() if k not in ("sensitiveClip", "clip", "clipTimes")}
    d._keys = None


def in_picker(d, timeout=8):
    """until the system's file picker (DocumentsUI) is in front and shows its content; the caller still
    checks top_activity and says what failed"""
    def shown(s):
        return "documentsui" in d.top_activity() and any(n.pkg.endswith("documentsui") and n.text for n in s.nodes)
    try:
        d.wait(shown, timeout, step=0.2, what="the file picker")
    except Blocked:
        pass


def to_downloads(d, s=None):
    """下载 in the file picker: through its roots drawer, opened by its ☰ (found by its accessibility
    description, not a place), or tapped where a wide window lists the roots with no ☰; blocked where
    neither shows"""
    s = s or d.screen()
    # read again at each try: the picker slides in, and ☰ was seen where it no longer is
    for _ in range(4):
        menu = next((n for n in s.nodes if n.desc in ("显示根目录", "Show roots")), None)
        if not menu:
            break
        d.tap(menu.c, 1.0)
        s = d.screen()
        if d.visible("下载", s):
            d.tap_text("下载", scroll=False, after=2.0)
            return
    root = next((n for n in s.nodes if n.pkg.endswith("documentsui") and n.text in ("下载", "Downloads")), None)
    if not root:
        raise Blocked("文件选择里找不到「显示根目录」（☰），也没有「下载」")
    d.tap(root.c, 2.0)


def unhost(d):
    """the debug package a release run installed as a host: gone, or said so (SET-01 would see two)"""
    out = d.sh(f"pm uninstall {HOST_PKG}").strip()
    if "Success" not in out:
        print(f"! {d.case.id if d.case else ''}: pm uninstall {HOST_PKG}: {out[:80]}", flush=True)


def page_loaded(d, s):
    """the test page of the last load, by its title (fields.html writes its r= there): till it shows, the page before
    it is on screen with its field and, over it, its keyboard"""
    return any(n.cls == "WebView" and n.text.endswith(f" {d.reload_n}") for n in s.app())


def open_url(d, page, field=0):
    """the test page with this hash (or "" for all fields), the field-th field tapped"""
    d.reload_n += 1
    url = f"http://127.0.0.1:8000/fields.html?r={d.reload_n}" + (f"#{page}" if page else "")
    d.sh(f"am start -a android.intent.action.VIEW -d '{url}' -n {BROWSER}")
    def ready(s):
        f = [n for n in s.app() if n.cls == "EditText" and n.pkg == "org.chromium.webview_shell"
             and n.rid != "url_field"]
        return f if len(f) > field and page_loaded(d, s) else None
    f = d.wait(ready, 20, what="the test page")
    d.tap(f[field].c, 1.0)
    d.page = None
    d.host = None
    d._keys = None


def read_json(path, default=None):
    if not os.path.exists(path):
        return default
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def write_atomic(path, text):
    """a crash half-way leaves the old file, not half a new one"""
    tmp = f"{path}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        f.write(text)
    os.replace(tmp, path)


# a checkout of this repo or another project's under a home directory, a session's temporary directory (named after the
# directory it runs in, so after the user), Python's own, any other home; files/home/… is a path in the app
_STOP = r"\s`'\"，；：。、（）()"
_END = rf"(?=[/{_STOP}]|$)"
LOCAL_PATHS = [(re.compile(rf"(?:(?<![\w.-])(?:/Users|/home)/[^/{_STOP}]+|~)/workspace/youmo-(?:ime[^/{_STOP}]*|050(?:/merge)?)(?:/|(?=[{_STOP}]|$))"), ""),
               (re.compile(rf"(?:/private)?/tmp/claude-\d+/(?:[^/{_STOP}]+/)*scratchpad{_END}"), "<tmp>"),
               (re.compile(rf"(?:/private)?/tmp/claude-\d+(?:/-[^/{_STOP}]+)?(?:/[0-9a-f]{{8}}-[0-9a-f-]{{27}})?{_END}"), "<tmp>"),
               (re.compile(rf"(?:/private)?/var/folders/[^/{_STOP}]+/[^/{_STOP}]+(?:/[TC0])?{_END}"), "<tmp>"),
               (re.compile(rf"(?<![\w.-])(?:/Users|/home)/[^/{_STOP}]+"), "~")]


def no_local_paths(text):
    """[text] as a record in git may have it: paths from the repo's root, none that names this machine's user or directories"""
    text = text.replace(REPO + os.sep, "")
    for pattern, by in LOCAL_PATHS:
        text = pattern.sub(by, text)
    return text


def write_record(path, text):
    """a run's file under uat/runs, which is committed"""
    write_atomic(path, no_local_paths(text))


class Run:
    """one run per date and version: a rerun of some cases replaces only their results and shots"""

    def __init__(self, name, ids, platform="android"):
        self.name = name
        self.dir = os.path.join(OUT, name)
        os.makedirs(self.dir, exist_ok=True)
        # what the matrix reads (run_platform), not the name
        write_atomic(os.path.join(self.dir, "platform"), platform + "\n")
        self.build = {"build": BUILD} if platform == "android" else {}   # of the attempts made now
        self.lock = threading.Lock()
        self.ids = ids
        rj, sj = os.path.join(self.dir, "results.json"), os.path.join(self.dir, "shots.json")
        self.results = {k: tuple(v) for k, v in read_json(rj, {}).items()}
        old = read_json(sj, [])
        # a rerun keeps the attempts before it: a first run's failure tells a flaky case from a broken one
        self.prev = {cid: attempts_of(self.results[cid]) for cid in ids if cid in self.results}
        # held till each is run again, so a rerun stopped half-way keeps the cases it did not reach
        self.held = {cid: self.results.pop(cid) for cid in self.prev}
        self.spans = []     # [port, case id, start, end] of every case ended, for "beside"
        self.active = {}    # port: (case id, start) of the case running there now
        self.shots = old         # [case id, group, file, note]
        self.stale = set(ids)    # whose shots are of the run before: gone once the case is run again
        self.away = set()        # recorded 在别处跑 by this run

    def _drop_old_shots(self, cid):
        if cid not in self.stale:
            return
        self.stale.discard(cid)
        self.shots = [x for x in self.shots if x[0] != cid]
        for f in os.listdir(self.dir):
            if f.endswith(".png") and f.rsplit("-", 1)[0] == cid:
                os.remove(os.path.join(self.dir, f))

    def _ran_before(self, cid):
        """cid's result from before this run, if a build ran it: this run's 在别处跑 says nothing newer"""
        was = self.held.get(cid)
        return was if was and was[0] != "在别处跑" and build_ran(was) else None

    def add_shot(self, c, im, note):
        with self.lock:
            self._drop_old_shots(c.id)
            n = sum(1 for x in self.shots if x[0] == c.id) + 1
            f = f"{c.id}-{n}.png"
            im.save(os.path.join(self.dir, f))
            self.shots.append([c.id, c.group, f, note])

    def save(self):
        with self.lock:
            res = json.dumps({k: list(v) for k, v in {**self.held, **self.results}.items()}, ensure_ascii=False)
            shots = json.dumps(self.shots, ensure_ascii=False)
            # inside the lock: both device threads write the same .tmp files
            write_atomic(os.path.join(self.dir, "results.json"), res)
            write_atomic(os.path.join(self.dir, "shots.json"), shots)

    def started(self, port, cid):
        with self.lock:
            self.active[port] = (cid, time.time())

    def record(self, c, state, seen, dev, secs):
        with self.lock:
            end = time.time()
            start = end - secs
            self.active.pop(dev, None)
            # what the other device ran meanwhile (emulators share the host's CPU)
            beside = [x[1] for x in self.spans if x[0] != dev and x[2] < end and x[3] > start] + \
                     [cid for p, (cid, s) in self.active.items() if p != dev and s <= end]
            self.spans.append([dev, c.id, start, end])
            before = self.prev.pop(c.id, [])
            if state == "在别处跑":
                self.away.add(c.id)
            if state == "在别处跑" and (was := self._ran_before(c.id)):
                self.results[c.id] = was
            else:
                self._drop_old_shots(c.id)
                att = before + [{"at": datetime.datetime.now().isoformat(timespec="seconds"),
                                 "dev": dev, "state": state, "seen": seen,
                                 "secs": round(secs, 1), "beside": list(dict.fromkeys(beside)), **self.build}]
                self.results[c.id] = (state, seen, dev, secs, att)
            tag = {"通过": ".", "失败": "F", "阻塞": "B", "跳过": "s", "待看图": "v", "在别处跑": "o"}[state]
            print(f"{tag} {c.id} {state} [{dev} {secs:.0f}s]" + (f" {seen[:80]}" if state in ("失败", "阻塞") else ""),
                  flush=True)
        self.save()   # as each case ends: a runner stopped half-way keeps what it ran

    def amend(self, c, state, why):
        """c, recorded already, is found out: failed, or blocked where it had not failed"""
        with self.lock:
            was, seen, dev, secs, att = self.results[c.id]
            if state == "阻塞" and was == "失败":
                return
            seen = why + (f"；{seen}" if seen else "")
            att = att[:-1] + [{**att[-1], "state": state, "seen": seen}]
            self.results[c.id] = (state, seen, dev, secs, att)
            print(f"{'F' if state == '失败' else 'B'} {c.id} {state} [{dev}] {why[:80]}", flush=True)
        self.save()


def stepped(d, e):
    """the message, after the step it happened in (Device.step) when the case named one"""
    return f"「{d._step}」这一步：{e}" if getattr(d, "_step", None) else str(e)


def screen_back(d):
    """The display's size and density reset once a case ends: a case left in landscape or at another
    density fails the next ones that need no reset"""
    if getattr(d, "platform", None) in ("ios", "harmony"):
        return
    out = d.sh("wm size; wm density")
    if "Override" in out:
        d.sh("wm size reset; wm density reset")
        d.rot = 0
        d._keys = None
        d._kb_at = None


BOARD = os.environ.get("UAT_BOARD")


def board_record(d, method, case=None, out=None):
    """UAT_BOARD=<dir>: each case's touches recorded by the debug build (BoardRecordProvider) into <dir>/<case>.board,
    for app/src/test/resources/board (BoardReplayTest). A case that restarted the app lost its recording: none written.
    A field already open at `start` is written first, so a case may type into the field it found"""
    out = out or BOARD
    if not out or BUILD != "debug" or getattr(d, "platform", None) in ("ios", "harmony"):
        return None
    # the provider takes a name of 64 at most
    name = re.sub(r"[^A-Za-z0-9_-]", "_", case or "")[:64]
    got = d.sh(f"content call --uri content://{PKG}.board --method {method}" + (f" --arg {name}" if case else ""))
    m = re.search(r"path=([^,}]+)", got)
    if method != "stop":
        return None
    if not m:
        print(f"  board: {name} not written: {got.strip()[:200]}")
        return None
    os.makedirs(out, exist_ok=True)
    dest = os.path.join(out, name + ".board")
    with open(dest, "wb") as f:
        f.write(d.adb("exec-out", f"run-as {PKG} cat {m.group(1).strip()}", binary=True))
    return dest


def run_case(d, c, run):
    d.case = c
    d._step = None
    d.after_case = []   # undone when the case ends, however it ends (open_host's package)
    d._evidence = None
    t0 = time.time()
    run.started(d.port, c.id)
    ran = False   # an unmet case touched nothing: no screen_back for it
    try:
        unmet = c.unmet(d)
        if unmet:
            raise unmet[0](unmet[1])
        ran = True
        board_record(d, "start")
        seen = c.fn(d) or ""
        state = "待看图" if c.visual else "通过"
    except Fail as e:
        state, seen = "失败", stepped(d, e)
    except Blocked as e:
        state, seen = "阻塞", stepped(d, e)
    except Skip as e:
        state, seen = "跳过", str(e)
    except Elsewhere as e:
        state, seen = "在别处跑", str(e)
    except (Exception, SystemExit) as e:  # a script error, a helper's sys.exit: blocked, with where
        tb = traceback.extract_tb(e.__traceback__)[-1]
        state, seen = "阻塞", stepped(d, f"脚本出错 {type(e).__name__}: {e} ({os.path.basename(tb.filename)}:{tb.lineno})")
    if ran:
        board_record(d, "stop", c.id)
    if state in ("失败", "阻塞") and hasattr(d, "kept_evidence"):
        try:
            d.kept_evidence()
        except Exception:   # evidence only: the case's state stands
            pass
    for undo in reversed(d.after_case):
        try:
            undo()
        except Exception:   # a cleanup that failed leaves the next reset to it
            pass
    try:
        if ran:
            screen_back(d)
    except Exception:   # the next case's reset does it
        pass
    run.record(c, state, seen, d.port, time.time() - t0)
    return state


class Scheduler:
    """groups to devices: each device takes the next group; a device with no group left takes the
    remaining state-changing cases from the tail of a group in progress (each needs a reset anyway).
    The heavy cases come after all of it, one at a time, each once no other device runs anything"""

    def __init__(self, cases, run, ports, voice=True, voice_fun=False):
        groups = {}
        for c in cases:
            if not c.heavy or not c.heavy_here():
                groups.setdefault(c.group, []).append(c)
        for g in groups.values():
            g.sort(key=lambda c: (c.order(), c.id))
        # biggest groups first, so the stealing at the end has small pieces
        self.pending = sorted(groups.values(), key=lambda g: -sum(3 if c.mutates else 1 for c in g))
        self.heavy = [[c] for c in sorted((c for c in cases if c.heavy and c.heavy_here()), key=lambda c: c.id)]
        self.active = []
        self.busy = set()   # the ports running a group now
        self.stopped = {}   # port: why its thread ended before the cases did
        self.left = {}      # case id: the port that ended with it in its group
        self.lock = threading.Condition()
        self.run, self.ports, self.voice, self.voice_fun = run, ports, voice, voice_fun

    def next_group(self, port=None):
        with self.lock:
            self.busy.discard(port)
            self.lock.notify_all()
            g, stolen = self._next()
            while g is None and self.heavy:
                if not self.busy:
                    g, stolen = self.heavy.pop(0), False
                    break
                self.lock.wait()
                g, stolen = self._next()
            if g is not None:
                self.busy.add(port)
            return g, stolen

    def _next(self):
        if self.pending:
            g = self.pending.pop(0)
            self.active.append(g)
            return g, False
        for g in sorted(self.active, key=len, reverse=True):
            tail = [c for c in g[1:] if c.mutates is True or c.clean]
            if len(tail) >= 2:
                cut = len(tail) // 2
                stolen = tail[-cut:]
                for c in stolen:
                    g.remove(c)
                stolen = list(stolen)
                self.active.append(stolen)
                return stolen, True
        return None, False

    def take(self, g):
        with self.lock:
            return g.pop(0) if g else None

    def device_loop(self, port):
        d = Device(port, self.run, self.voice, self.voice_fun)
        g = []
        try:
            if not d.start_dumper():
                d.stop_dumper()   # falls back to `uiautomator dump`
                print(f"emulator-{port}: Dumper not up, reading the screen by `uiautomator dump`: the canvas "
                      "keys' corners and scene ids are not read, so cases tapping a key by its corner digit "
                      "or id fail as an unknown key", flush=True)
            while True:
                g, stolen = self.next_group(port)
                if g is None:
                    return
                dirty = None   # None: not at the baseline; "learn"; True
                while True:
                    c = self.take(g)
                    if c is None:
                        break
                    if c.unmet(d):   # skipped or blocked as it is: no reset for it
                        run_case(d, c, self.run)
                        continue
                    try:
                        if dirty is None or dirty is True or (dirty == "learn" and c.clean):
                            reset(d, c.base, c.page)
                            dirty = False
                        else:
                            soft_reset(d, c.base, c.page)
                    except (Exception, SystemExit) as e:   # any: the case is blocked, the device goes on
                        d.case = c
                        try:
                            d.end_screen()
                        except Exception:   # evidence only
                            pass
                        tb = traceback.extract_tb(e.__traceback__)[-1]
                        where = "" if isinstance(e, (Blocked, Fail)) else \
                            f"{type(e).__name__} ({os.path.basename(tb.filename)}:{tb.lineno}) "
                        self.run.record(c, "阻塞", f"基线没到：{where}{e}", d.port, 0)
                        dirty = None
                        continue
                    run_case(d, c, self.run)
                    if c.mutates is True or dirty is True:
                        dirty = True
                    elif c.mutates == "learn" and not dirty:
                        dirty = "learn"
                    # a case that failed half-way may have left anything behind
                    if self.run.results[c.id][0] in ("失败", "阻塞") and c.mutates:
                        dirty = True
        except BaseException as e:  # a sys.exit too: said, and the other devices go on
            why = str(e) if isinstance(e, (Blocked, SystemExit)) else f"{type(e).__name__}: {e}"
            self.stopped[port] = why
            self.left.update({c.id: port for c in g or ()})
            print(f"device {port} stopped: {why}", flush=True)
        finally:
            self.done(port)   # a device stopped holds back no heavy case
            d.stop_dumper()

    def why_left(self, cid):
        """why case cid was not reached: its own device's end, else every device's"""
        ends = {self.left[cid]: self.stopped[self.left[cid]]} if cid in self.left else self.stopped
        return "没跑到（设备停了" + "".join(f"；{p}：{why}" for p, why in ends.items()) + "）"

    def done(self, port):
        """port runs nothing now and will take no more"""
        with self.lock:
            self.busy.discard(port)
            self.lock.notify_all()


def build_sheets(run, cases):
    from PIL import Image, ImageDraw, ImageFont
    # neither font on this host: PIL's own (Latin only), the sheets still made and the results written
    font = Fonts(ImageFont.truetype(FONT, 15) if FONT else ImageFont.load_default(),
                 ImageFont.truetype(FONT_LATIN, 14) if FONT_LATIN else None)
    from PIL import Image as _I
    groups = {}
    for cid, group, f, note in run.shots:
        if os.path.exists(os.path.join(run.dir, f)):
            groups.setdefault(group, []).append((cid, _I.open(os.path.join(run.dir, f)), note))
    for f in os.listdir(run.dir):
        if f.startswith("sheet-"):
            os.remove(os.path.join(run.dir, f))
    paths = []
    for group, shots in sorted(groups.items()):
        shots = sorted(shots, key=lambda x: x[0])
        tiles = []
        for cid, im, note in shots:
            c = CASES.get(cid)
            if c is None:
                continue
            cap = f"{cid} {note}".strip() + "\n预期：" + (c.expect or "")
            lines = wrap(cap, font, im.width - 8)[:7]
            hh = 6 + 19 * len(lines)
            t = Image.new("RGB", (im.width, hh + im.height), "white")
            dr = ImageDraw.Draw(t)
            for i, ln in enumerate(lines):
                font.draw(dr, (4, 3 + 19 * i), ln)
            t.paste(im, (0, hh))
            tiles.append(t)
        if not tiles:
            continue
        cols = min(5, len(tiles))
        rows = [tiles[i:i + cols] for i in range(0, len(tiles), cols)]
        W = cols * 370 + 10
        H = sum(max(t.height for t in r) + 10 for r in rows) + 10
        sheet = Image.new("RGB", (W, H), (200, 200, 200))
        y = 10
        for r in rows:
            x = 10
            for t in r:
                sheet.paste(t, (x, y))
                x += 370
            y += max(t.height for t in r) + 10
        p = os.path.join(run.dir, f"sheet-{group.replace('·', '-')}.png")
        sheet.save(p)
        paths.append(p)
    return paths


class Fonts:
    """CJK from the fallback font, Latin and digits from a Latin one (the fallback has none)"""

    def __init__(self, cjk, latin):
        self.cjk, self.latin = cjk, latin or cjk

    def pick(self, ch):
        return self.latin if ord(ch) < 0x2000 else self.cjk

    def getlength(self, text):
        return sum(self.pick(ch).getlength(ch) for ch in text)

    def draw(self, dr, xy, text):
        x, y = xy
        for ch in text:
            f = self.pick(ch)
            dr.text((x, y + (1 if f is self.latin else 0)), ch, fill="black", font=f)
            x += f.getlength(ch)


def wrap(text, font, width):
    out = []
    for para in text.split("\n"):
        line = ""
        for ch in para:
            if font.getlength(line + ch) > width:
                out.append(line)
                line = ch
            else:
                line += ch
        out.append(line)
    return out


def counts_text(results):
    """the counts of what ran here; the cases that run elsewhere after them, apart"""
    counts, away = {}, 0
    for st, *_ in results.values():
        if st == "在别处跑":
            away += 1
        else:
            counts[st] = counts.get(st, 0) + 1
    return "，".join(f"{k} {v}" for k, v in sorted(counts.items())) + \
        (f"（另有在别处跑 {away} 条，不计入）" if away else "")


def attempts_of(v):
    """a result's attempts; a result from before they were kept counts as its one attempt"""
    if len(v) > 4:
        return list(v[4])
    defaults = ["", "", "-", 0]
    st, seen, dev, secs = list(v)[:4] + defaults[len(v):]
    return [{"at": "", "dev": dev, "state": st, "seen": seen, "secs": secs, "beside": []}]


def result_cell(v):
    """the state, and the attempts before the last when there were any: 通过（第 2 次；第 1 次 失败：…）"""
    att = attempts_of(v)
    if len(att) < 2:
        return v[0]
    before = "；".join(f"第 {i} 次 {a['state']}" + (f"：{a['seen'][:60]}" if a["state"] in ("失败", "阻塞") else "")
                      for i, a in enumerate(att[:-1], 1))
    return f"{v[0]}（第 {len(att)} 次；{before}）".replace("|", "/").replace("\n", " ")


def build_ran(v):
    """the build a result's last attempt ran on; "" where it ran elsewhere or no build was noted"""
    return "" if v[0] == "在别处跑" else attempts_of(v)[-1].get("build", "")


def by_id(i):
    return (i.split("-")[0], int(re.sub(r"\D", "", i) or 0), i)


def table(results):
    """the results file's table, from results.json's {id: [state, seen, …]}; the cases that run
    elsewhere in a list of their own after it"""
    builds = {cid: build_ran(v) for cid, v in results.items()}
    both = len({b for b in builds.values() if b}) > 1   # a release's record: which build each ran on
    lines = ["| 编号 | 包 | 结果 | 看到的 |", "|---|---|---|---|"] if both else ["| 编号 | 结果 | 看到的 |", "|---|---|---|"]
    away = []
    for cid in sorted(results, key=by_id):
        st, seen, *_ = results[cid]
        if st == "在别处跑":
            away.append(f"- {cid}：{seen}")
            continue
        lines.append(f"| {cid} | " + (f"{builds[cid]} | " if both else "") + f"{result_cell(results[cid])} | {seen.replace('|', '/').replace(chr(10), ' ')} |")
    if away:
        lines += ["", f"## 在别处跑（{len(away)} 条，不在这里跑，不算跳过）", ""] + away
    return lines


def write_results(run, cases, version, ports, wall, sheets, voice=True):
    p = os.path.join(UAT, "runs", f"{run.name}.md")
    try:   # the API level the run had (youmo29 is Android 10), not the main AVD's
        sdk = Device(ports[0]).sh("getprop ro.build.version.sdk").strip() or "?"
    except Exception:
        sdk = "?"
    dev = (f"- 设备：Android 模拟器（AVD {AVD}，android-{sdk} google_apis {ABI}），1080×2340，"
           f"440 dpi，简体中文；{len(ports)} 台（{', '.join('emulator-' + p for p in ports)}）；"
           f"实体键盘是 uat/tools/emu-keyboard.sh 的 uinput USB 键盘")
    ran = [build_ran(v) for v in run.results.values()]
    ran = {b: ran.count(b) for b in ("release", "debug") if b in ran}
    packages = "、".join(f"{b}（{package_of(b)}）跑 {n} 条" for b, n in ran.items()) + f"，{version}" if len(ran) > 1 else \
        f"{BUILD}（{PKG}）{version}"
    lines = [f"# {run.name}", "", dev,
             f"- 包：{ABI} {packages}，{'文字包和语音包' if voice and BUILD == 'debug' else '文字包'}"
             + ("；UAT_G12=1（每条用例开头经 RustEngineProbe 的 get 核对引擎已加载、文件已映射）" if G12 else ""),
             # the ids of a short rerun say which rows are new; a whole run is just its count
             f"- 跑法：`uat/tools/uat.py {'release' if len(ran) > 1 else 'run'}`（最近一次跑 {sum(1 for i in run.ids if i not in run.away)} 条"
             f"{'：' + ', '.join(run.ids) if len(run.ids) <= 12 else ''}，用时 {wall:.0f} s）；"
             f"共 {sum(1 for v in run.results.values() if v[0] != '在别处跑')} 条：" + counts_text(run.results),
             f"- 图：`dev/uat-out/{run.name}/`（{len(sheets)} 张拼图）；待看图的看过拼图后用 `uat.py mark` 改",
             ""] + table(run.results)
    run.save()
    write_record(p, "\n".join(lines) + "\n")
    return p


def mark(run_name, cid, state, note):
    """results.json is the record: the case's state there, then the results file drawn again from it"""
    rj = os.path.join(OUT, run_name, "results.json")
    p = os.path.join(UAT, "runs", f"{run_name}.md")
    res = read_json(rj)
    if res is None or cid not in res:
        sys.exit(f"{cid} not in {rj}")
    seen = res[cid][1]
    if note:
        seen = (seen + "；" if seen else "") + ("" if note.startswith("看图：") else "看图：") + note
    res[cid][0], res[cid][1] = state, seen
    if len(res[cid]) > 4 and res[cid][4]:   # the last attempt is this result: flakes reads it
        res[cid][4][-1]["state"], res[cid][4][-1]["seen"] = state, seen
    write_atomic(rj, json.dumps(res, ensure_ascii=False))
    with open(p, encoding="utf-8") as f:
        head = f.read().split("\n| 编号 |")[0].split("\n")
    here = sum(1 for v in res.values() if v[0] != "在别处跑")
    head = [re.sub(r"共 \d+ 条：.*", lambda m: f"共 {here} 条：" + counts_text(res), ln) if ln.startswith("- 跑法：") else ln
            for ln in head]
    write_record(p, "\n".join(head + table(res)) + "\n")
    print(f"{cid} {state}")


def flakes(names):
    """cases that failed or blocked and then passed, with what the other device ran beside each failure"""
    names = names or sorted(n for n in os.listdir(OUT) if os.path.exists(os.path.join(OUT, n, "results.json")))
    tally, devs, n = {}, {}, 0
    for name in names:
        res = read_json(os.path.join(OUT, name, "results.json"), {})
        secs = {cid: v[3] for cid, v in res.items() if len(v) > 3}
        for cid in sorted(res, key=by_id):
            att = attempts_of(res[cid])
            bad = [a for a in att if a["state"] in ("失败", "阻塞")]
            if not bad or att[-1]["state"] not in ("通过", "待看图"):
                continue
            n += 1
            print(f"{name} {cid}: {att[-1]['state']} on attempt {len(att)}")
            for a in bad:
                devs[a["dev"]] = devs.get(a["dev"], 0) + 1
                for b in a["beside"]:
                    tally[b] = tally.get(b, 0) + 1
                beside = ", ".join(f"{b} {secs.get(b, 0):.0f}s" for b in a["beside"]) or "-"
                print(f"  {a['state']} [{a['dev']} {a['secs']:.0f}s {a['at']}] {a['seen'][:100]}\n    beside: {beside}")
    print(f"{n} flaky cases; failures by device: " + (", ".join(f"{k} {v}" for k, v in sorted(devs.items())) or "-"))
    if tally:
        print("beside the failures most often: " +
              ", ".join(f"{k} ×{v}" for k, v in sorted(tally.items(), key=lambda kv: -kv[1])[:10]))


SHIM_LOCK = threading.Lock()


def run_platform(run):
    """the platform the run dir [run] was on: its platform file (Run writes one), else, a run from before that, its
    name (run_name, run_ios; a HarmonyOS run is <day>-harmony-<version>)"""
    try:
        with open(os.path.join(run, "platform"), encoding="utf-8") as f:
            return f.read().strip()
    except OSError:
        name = os.path.basename(os.path.normpath(run))
        return "ios" if "-ios-" in name else "harmony" if "-harmony-" in name else "android"


def matrix_cell(c, p, res):
    """[c] on platform [p] from that platform's results (None: no run): (state, the table's cell, what was seen);
    the cell has the attempts before the last and, when it did not pass, why"""
    if p not in c.platforms:
        return "—", "—", ""
    if res is None:
        return "没跑", f"没跑：没有{PLATFORMS[p]}的 run", ""
    if c.id not in res:
        return "没跑", "没跑：这次 run 里没有", ""
    v = res[c.id]
    if v[0] == "在别处跑":
        return "—", "—", v[1]
    cell = result_cell(v)
    return v[0], (cell + f"：{v[1]}" if v[0] in ("失败", "阻塞", "跳过") and v[1] else cell), v[1]


def matrix(cases, runs, name, told=()):
    """the cases tagged for more than Android, × platform, from one run per platform (run dirs holding results.json):
    uat/runs/<name>.md ([told], parity_lines, ahead of them), and dev/uat-out/<name>/matrix.tsv a line per case and
    platform"""
    by = {}
    for r in runs:
        p = run_platform(r)
        if p in by:
            sys.exit(f"two {PLATFORMS[p]} runs: {by[p][0]} and {r}")
        by[p] = (r, read_json(os.path.join(r, "results.json"), {}))
    rows = sorted((c for c in cases if len(c.platforms) > 1), key=lambda c: by_id(c.id))
    cells = {(c.id, p): matrix_cell(c, p, by[p][1] if p in by else None) for c in rows for p in PLATFORMS}
    head = [f"# {name}", ""]
    for p, label in PLATFORMS.items():
        if p not in by:
            head.append(f"- {label}：没有 run")
            continue
        r = by[p][0]
        tally = {}
        for c in rows:
            st = cells[(c.id, p)][0]
            if st != "—":
                tally[st] = tally.get(st, 0) + 1
        r = os.path.abspath(r)
        where = os.path.relpath(r, REPO) if r.startswith(REPO + os.sep) else r.replace(os.path.expanduser("~"), "~", 1)
        head.append(f"- {label}：`{where}/results.json`；" + ("，".join(f"{k} {v}" for k, v in sorted(tally.items())) or "无"))
    if told:
        head += ["", *told]
    head += ["", f"标了不止 Android 的用例 {len(rows)} 条；「—」是这个平台不跑（没标）。", "",
             "| 编号 | " + " | ".join(PLATFORMS.values()) + " |", "|---" * (len(PLATFORMS) + 1) + "|"]
    for c in rows:
        head.append(f"| {c.id} | " + " | ".join(cells[(c.id, p)][1].replace("|", "/").replace(chr(10), " ")
                                                for p in PLATFORMS) + " |")
    md = os.path.join(UAT, "runs", f"{name}.md")
    write_record(md, "\n".join(head) + "\n")
    out = os.path.join(OUT, name)
    os.makedirs(out, exist_ok=True)
    tsv = os.path.join(out, "matrix.tsv")
    clean = lambda t: t.replace("\t", " ").replace("\n", " ")
    write_atomic(tsv, "\n".join(["id\tplatform\tstate\tseen"] +
                                [f"{c.id}\t{p}\t{cells[(c.id, p)][0]}\t{clean(cells[(c.id, p)][2])}"
                                 for c in rows for p in PLATFORMS]) + "\n")
    return md, tsv


def latest_runs():
    """the run dirs under dev/uat-out whose results.json is newest, one per platform"""
    best = {}
    for n in os.listdir(OUT) if os.path.isdir(OUT) else []:
        rj = os.path.join(OUT, n, "results.json")
        if os.path.exists(rj):
            p, t = run_platform(os.path.join(OUT, n)), os.path.getmtime(rj)
            if p not in best or t > best[p][0]:
                best[p] = (t, os.path.join(OUT, n))
    return [d for _, d in best.values()]


def cmd_matrix(a):
    load_scripts()
    runs = [r if os.path.isdir(r) else os.path.join(OUT, r) for r in a.runs] or latest_runs()
    missing = [r for r in runs if not os.path.exists(os.path.join(r, "results.json"))]
    if missing:
        sys.exit(f"no results.json in {', '.join(missing)}")
    ver = subprocess.run(["git", "-C", REPO, "describe", "--tags"], capture_output=True, text=True).stdout.strip() or "unknown"
    priority, _ = md_index()
    par, _, _ = platforms_now()
    md, tsv = matrix(CASES.values(), runs, a.name or f"{datetime.date.today().isoformat()}-matrix-{ver}",
                     parity_lines(par, priority))
    print(f"matrix {os.path.relpath(md, REPO)}")
    print(f"tsv {os.path.relpath(tsv, REPO)}")


def emulator_env(gpu):
    """The emulator's environment: for -gpu host on a Mac, the offline-renderer shim (offline-gl.m) loaded
    into it, built once into ~/.cache/youmo (again when the source is newer)."""
    env = dict(os.environ)
    if gpu != "host" or sys.platform != "darwin":
        return env
    src = os.path.join(os.path.dirname(os.path.abspath(__file__)), "offline-gl.m")
    lib = os.path.expanduser("~/.cache/youmo/liboffline-gl.dylib")
    with SHIM_LOCK:   # devices start on threads: one builds it, the others wait
        if not os.path.exists(lib) or os.path.getmtime(lib) < os.path.getmtime(src):
            os.makedirs(os.path.dirname(lib), exist_ok=True)
            tmp = lib + f".{os.getpid()}"   # another uat.py building it too: each its own, the last one kept
            subprocess.run(["clang", "-dynamiclib", "-arch", "arm64", "-o", tmp, src,
                            "-framework", "AppKit", "-framework", "OpenGL"], check=True)
            subprocess.run(["codesign", "-s", "-", "-f", tmp], check=True, capture_output=True)
            os.replace(tmp, lib)
    env["DYLD_INSERT_LIBRARIES"] = lib
    return env


def emulator_bin():
    sdk = (os.environ.get("ANDROID_HOME") or os.environ.get("ANDROID_SDK_ROOT")
           or os.path.expanduser("~/Library/Android/sdk"))
    p = os.path.join(sdk, "emulator", "emulator")
    if not os.path.exists(p):
        sys.exit(f"no emulator at {p}: set ANDROID_HOME to the SDK")
    return p


def wait_for(ok, timeout):
    """ok() polled each second until it holds (True) or [timeout] s went by (False)"""
    end = time.time() + timeout
    while not ok():
        if time.time() > end:
            return False
        time.sleep(1)
    return True


def tail(path, n=3):
    """a log's last [n] lines, on one line"""
    try:
        with open(path, errors="replace") as f:
            return " / ".join(l.strip() for l in f.read().splitlines()[-n:])
    except OSError:
        return path


CLIP_URI = f"content://{PKG}.voiceclip"


def clips_done(state):
    """VoiceClipProvider's state: nothing queued, and nothing playing or no talk to play it (a lift
    mid-clip ends the talk, what was left of the clip with it)"""
    v = dict(re.findall(r"(\w+)=(\S*)", state))
    return v.get("queued") == "" and (v.get("playing") == "false" or v.get("talking") == "false")
    # clips still queued when the talk ends stay queued: the caller kill()s a list lifted mid-clip


class ClipPlay:
    """Device.say's queue as a player: done once its clips' time has passed and the app says none is
    left; kill() drops what is left, the clip playing too (the clip microphone stays on)"""

    def __init__(self, d, secs, start=None):
        self.d, self.end = d, (start or time.time()) + secs + 0.2

    def poll(self):
        if time.time() < self.end:
            return None
        return 0 if clips_done(self.d.clip_call("state")) else None

    def wait(self, timeout=None):
        until = time.time() + (timeout or 600)
        while self.poll() is None:
            if time.time() > until:
                self.kill()
                raise subprocess.TimeoutExpired("clip microphone", timeout)
            time.sleep(0.1)
        return 0

    def kill(self):
        """called from a case's finally too: a provider that no longer answers does not hide the
        case's own failure (the next case's clip_mic reports it)"""
        try:
            self.d.clip_call("clear")
            self.d.clip_call("on")
        except Blocked:
            pass


def need_root(d):
    """adb root, then exit unless the shell is root: open_host, the keyboard and the cases' root
    calls run through it and would fail quietly as shell (an AVD whose adbd cannot be root)"""
    if d.sh("whoami").strip() == "root":
        return
    subprocess.run(["adb", "-s", d.serial, "root"], capture_output=True)
    subprocess.run(["adb", "-s", d.serial, "wait-for-device"], capture_output=True)
    if d.sh("whoami").strip() != "root":
        sys.exit(f"{d.serial}: adb root did not make the shell root (an AVD of a google_apis image, "
                 "not google_play, does)")
    for _ in range(30):   # adbd restarted: the package manager answers again before installing
        if "package:" in d.sh("pm path android"):
            break
        time.sleep(1)


def up(port="5556"):
    """emulator-<port> of the AVD from its snapshot, read-only (-read-only: two of one AVD at once,
    nothing saved back), so a device this starts is clean; one already up is left as it is"""
    port = emu_port(port)
    d = Device(port)
    if d.sh("getprop sys.boot_completed").strip() == "1":
        ours(d)
        print(f"{d.serial} already up")
    else:
        # one still booting is waited for if it is this AVD; another's is left, as starting ours on its port would fail
        name = avd_name(d)
        if name not in ("", AVD):
            not_ours(d, name)
        emu = None
        log = os.path.join(OUT, "emu", f"emulator-{port}.log")
        if not name:
            os.makedirs(os.path.join(OUT, "emu"), exist_ok=True)
            # -audio none, not -no-audio: that drops the microphone the clip microphone's AudioRecord still opens
            gpu = os.environ.get("EMU_GPU", "host")
            with open(log, "w") as f:   # the emulator holds its own copy of the file
                emu = subprocess.Popen([emulator_bin(), "-avd", AVD, "-port", port, "-snapshot", SNAPSHOT,
                                        "-no-snapshot-save", "-read-only", "-no-window", "-no-boot-anim",
                                        "-audio", "none", "-gpu", gpu],
                                       stdout=f, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL,
                                       env=emulator_env(gpu), start_new_session=True)
        for _ in range(180):
            time.sleep(1)
            if d.sh("getprop sys.boot_completed").strip() == "1":
                break
            if emu is not None and emu.poll() is not None:   # no AVD or snapshot, a bad EMU_GPU, the port taken
                sys.exit(f"the emulator exited ({emu.returncode}) before booting: {tail(log)}")
        else:
            if emu is not None:   # ours, hung: not left running
                emu.kill()
            sys.exit(f"{d.serial} did not boot in 3 min ({log})")
        ours(d)   # the port taken by another emulator between the look and the start: that one booted
        # the log polled: from the snapshot, boot_completed can come before the emulator's output is written
        if emu is not None and gpu == "host" and not wait_for(
                lambda: "OpenGL ES Translator (Apple" in tail(log, 400), 15):
            # booted from the snapshot without the GPU: no surfaceflinger, every screencap would time out
            emu.kill()
            sys.exit(f"{d.serial}: the emulator found no GPU ({log}); the shim not loaded (an emulator update "
                     "without allow-dyld-environment-variables?): EMU_GPU=swiftshader_indirect for software")
    need_root(d)
    if d.sh("getprop persist.sys.locale").strip() != "zh-CN":   # a snapshot made without it
        d.sh("setprop persist.sys.locale zh-CN; setprop sys.boot_completed 0; stop; start")
        time.sleep(5)
        for _ in range(120):
            if d.sh("getprop sys.boot_completed").strip() == "1":
                break
            time.sleep(1)
        time.sleep(3)
    if "package:" not in d.sh("pm path org.chromium.webview_shell"):
        # the shell's minSdk is 34: an older AVD (UAT_AVD=youmo29, Android 10) has none, its page cases blocked
        sdk = d.sh("getprop ro.build.version.sdk").strip()
        if not sdk.isdigit() or int(sdk) >= 34:   # an answer not a number: the check kept
            sys.exit(f"{d.serial}: no org.chromium.webview_shell (the test page's browser): the snapshot is "
                     "not uat/tools/avd.sh's")
        print(f"{d.serial}: below API 34, no test page browser: the cases on fields.html are blocked here")
    print(f"{d.serial} up")



# a run's own copy of the APKs and packs it installs (hold_files), laid out as the checkout is; a release's two runs
# get it from the command over them
HELD = os.environ.get("UAT_HELD")


def newest_apk(build):
    """the newest installable APK of [build], None when there is none"""
    # UAT_APK_REPO: another checkout's build under this one's cases (the voice cases need a debug build)
    dp = os.path.join(HELD or os.environ.get("UAT_APK_REPO", REPO), f"app/build/outputs/apk/{build}")
    return max((os.path.join(dp, f) for f in (os.listdir(dp) if os.path.isdir(dp) else [])
                if ABI in f and f.endswith(".apk") and not f.endswith("-unsigned.apk")), key=os.path.getmtime, default=None)


def no_apk(build):
    return f"no {build} {ABI} APK: BUILD_ABI={ABI} ./gradlew :app:assemble{build.capitalize()}" + \
        (" (signed: the release key's environment set; an -unsigned.apk does not install)" if build == "release" else "")


def testbed_apk():
    dp = os.path.join(HELD or REPO, "testbed/build/outputs/apk/debug")
    return max((os.path.join(dp, f) for f in (os.listdir(dp) if os.path.isdir(dp) else []) if f.endswith(".apk")),
               key=os.path.getmtime, default=None)


def clone(src, dst):
    """[src] at [dst], its time kept (the newest is taken): on APFS a clone, neither time nor room"""
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    if sys.platform != "darwin" or subprocess.run(["/bin/cp", "-cp", src, dst], capture_output=True).returncode:
        shutil.copy2(src, dst)


@contextlib.contextmanager
def hold_files(builds, voice=False, voice_fun=False):
    """the APKs of [builds] and the packs, all looked for before anything starts, then cloned into a directory of this
    run's own: a Gradle task empties app/build/packs as it makes the packs anew, and a run under way reads them at every
    reset. Removed as the run ends"""
    global HELD
    if HELD:
        yield
        return
    lacking = [no_apk(b) for b in builds if not newest_apk(b)]
    try:
        listings = pack_listings(voice, voice_fun)
        lacking += [f"no {pack}, which its listing names: ./gradlew :app:packs"
                    for pack, _ in map(listed_pack, listings.values()) if not os.path.exists(pack)]
        if not (voice or voice_fun):
            # a novoice case may import it (ST-250): there if it was made, else that case says it is not
            with contextlib.suppress(Blocked, SystemExit):
                more = pack_listings(voice=True)
                if os.path.exists(listed_pack(more["voice"])[0]):
                    listings = more
    except (Blocked, SystemExit) as e:
        lacking.append(str(e))
    if lacking:
        sys.exit("\n".join(lacking))
    here = os.path.join(OUT, f"held-{os.getpid()}")
    for old in glob.glob(os.path.join(OUT, "held-*")):   # of a run that was killed
        if re.fullmatch(r"held-\d+", os.path.basename(old)) and not running(int(old.rsplit("-", 1)[1])):
            shutil.rmtree(old, ignore_errors=True)
    try:
        # the debug APK beside a release one where there is one: open_host's
        for b in dict.fromkeys((*builds, "debug")):
            if apk := newest_apk(b):
                clone(apk, os.path.join(here, f"app/build/outputs/apk/{b}", os.path.basename(apk)))
        if apk := testbed_apk():
            clone(apk, os.path.join(here, "testbed/build/outputs/apk/debug", os.path.basename(apk)))
        for listing in listings.values():
            for f in (listing, listed_pack(listing)[0]):
                clone(f, os.path.join(here, "app/build/packs", os.path.basename(f)))
        HELD = here
        yield
    finally:
        HELD = None
        shutil.rmtree(here, ignore_errors=True)


def running(pid):
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass
    return True


def install(d, voice=True, packs=True, voice_fun=False):
    apk = newest_apk(BUILD)
    if not apk:
        stop(d, no_apk(BUILD))
    # the same version name is rebuilt between commits: the installed file is compared, not the name
    import hashlib
    h = hashlib.sha1()
    with open(apk, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    # one 幽默输入法 on the device: with both builds there the setup wizard (SET-01) can pick the other
    other = "io.github.sraw.youmo" if BUILD == "debug" else "io.github.sraw.youmo.debug"
    if d.sh(f"pm path {other}").strip():
        d.sh(f"pm uninstall {other}")
    path = d.sh(f"pm path {PKG}").strip().split(":", 1)[-1]
    on_device = d.sh(f"sha1sum {path}").split()[:1] if path else []
    if on_device != [h.hexdigest()]:
        d.adb("install", "-r", apk, check=True, timeout=600)
    d.sh(f"ime enable {IME}; ime set {IME}")
    if packs:
        import_packs(d, voice, voice_fun)


PACKS = os.path.join(REPO, "app/build/packs")   # :app:packs (AssetPacksPlugin)
PACK_URI = f"content://{PKG}.uat.packs"
# AssetPacksPlugin.FILE_NAMES: what a listing id's files are called; a build before it named them by the id
PACK_FILE_NAMES = {"voice": "voice-basic", "voice-fun": "voice-enhanced"}


def pack_files(voice=True, voice_fun=False):
    """{slot: (the newest .youmopack the build made, its version)} of the packs a run imports; voice_fun:
    the enhanced voice pack (listing id voice-fun) fills the voice slot"""
    return {slot: listed_pack(listing) for slot, listing in pack_listings(voice, voice_fun).items()}


def listed_pack(listing):
    """(the pack a listing names, beside it, its version)"""
    with open(listing) as f:
        meta = json.load(f)
    return os.path.join(os.path.dirname(listing), meta["file"]), meta["version"]


def pack_listings(voice=True, voice_fun=False):
    """{slot: the newest listing (.json) of the pack} of the packs a run imports"""
    packs = os.path.join(HELD, "app/build/packs") if HELD else PACKS
    out = {}
    ids = ["text"] + (["voice-fun"] if voice_fun else ["voice"] if voice else [])
    for pid in ids:
        # `youmo-voice-v`, not `youmo-voice-`: that would take the voice-fun pack's listing for the voice pack's
        prefixes = (f"youmo-{PACK_FILE_NAMES.get(pid, pid)}-v", f"youmo-{pid}-v")
        listings = sorted((f for f in (os.listdir(packs) if os.path.isdir(packs) else [])
                           if f.startswith(prefixes) and f.endswith(".json")),
                          key=lambda f: os.path.getmtime(os.path.join(packs, f)))
        if not listings:
            task = "packVoiceFunPack -Pyoumo.voiceFunModelDir=<dir>" if pid == "voice-fun" else "packs"
            stop(None, f"no {pid} pack in app/build/packs: ./gradlew :app:{task}")
        out["voice" if pid == "voice-fun" else pid] = os.path.join(packs, listings[-1])
    return out


def packs_state(d):
    """{id: "v1" | "v1:fun" | "missing" | "needs-update:v1" | …} as the app has them (a debug build's PackImportProvider;
    a slot's other engine after the version: the enhanced voice pack is voice=v1:fun)"""
    out = d.sh(f"content call --uri {PACK_URI} --method state")
    return dict(re.findall(r"\b(text|voice)=([\w:-]+)", out))


def stop(d, msg):
    """inside a case (SET-01) or a device's thread: that case blocked, the run goes on (a SystemExit
    there ended the device's thread unrecorded, a reset before its first case too); outside one
    on the main thread (up, packs): the command stops"""
    if getattr(d, "case", None) or threading.current_thread() is not threading.main_thread():
        raise Blocked(msg)
    sys.exit(msg)


# what was last imported, per pack its SHA-256 and generation (<id>.sha256): a rebuilt pack keeps its version
PACK_MARKS = "/data/local/tmp/youmo-uat-packs"
# an emulator a release gate brought up (gates.py, which kills only one with it); a run that takes the device drops it
GATE_MARK = "/data/local/tmp/youmo-gate"


def pack_generation(d, pid):
    """the generation a pack is installed as (PackShelf's `<id>/current`), read as the app (a debug build)"""
    return d.sh(f"run-as {PKG} cat /data/user_de/0/{PKG}/files/packs/{pid}/current 2>/dev/null").strip()


def file_sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


@both_builds
def import_packs(d, voice=True, voice_fun=False):
    """the packs a run needs imported, once a device: those there at the build's version, of the same
    file as last imported and still the generation that import made, are kept (an import of the same
    pack again is a no-op the app tells apart, but costs a copy over adb)"""
    try:
        files = pack_files(voice, voice_fun)
    except SystemExit as e:
        stop(d, e.code)
    if BUILD == "release":
        import_packs_ui(d, files)
        return
    state = packs_state(d)
    for pid, (path, ver) in files.items():
        sha, mark = file_sha256(path), f"{PACK_MARKS}/{pid}.sha256"
        want = f"v{ver}:fun" if voice_fun and pid == "voice" else f"v{ver}"
        if state.get(pid) == want and d.sh(f"cat {mark} 2>/dev/null").strip() == f"{sha} {pack_generation(d, pid)}":
            continue
        name = os.path.basename(path)
        with open(path, "rb") as src:
            w = subprocess.run(["adb", "-s", d.serial, "shell", "content", "write", "--uri", f"{PACK_URI}/{name}"],
                               stdin=src, capture_output=True, text=True, timeout=600)
        if w.returncode != 0:
            stop(d, f"{d.serial}: {name} not written in: {(w.stderr or w.stdout).strip()[:200]}")
        out = d.sh(f"content call --uri {PACK_URI} --method import --arg {name}")
        if not re.search(r"result=(imported|already):", out):
            stop(d, f"{d.serial}: {name} not imported: {out.strip()[:200]}")
        generation = pack_generation(d, pid)
        d.sh(f"mkdir -p {PACK_MARKS} && echo {sha} {shlex.quote(generation)} > {mark}")
        print(f"{d.serial}: {name} imported", flush=True)
        if not generation:
            # the mark then never matches: the copy over adb the mark saves would come back each run unseen
            print(f"{d.serial}: {pid} pack's generation not readable (run-as {PKG}): imported again each run", flush=True)


def drop_voice(d):
    """the voice pack deleted as the app keeps it (a debug build's run-as), the way clear_keeping_packs clears: the
    input method off first so the system does not restart the app halfway, then back on"""
    d.sh(f"ime disable {IME}; am force-stop {PKG}")
    d.sh(f"run-as {PKG} rm -rf /data/user_de/0/{PKG}/files/packs/voice; rm -f {PACK_MARKS}/voice.sha256")
    ensure_ime(d)
    state = packs_state(d)
    if state.get("voice") != "missing":
        raise Blocked(f"语音包没删掉：{state}")


def without_voice(d):
    """a novoice case's start: no voice pack, one an earlier run imported on this emulator dropped; whether it was.
    A drop that fails marks the device (voice_dirty), so the next novoice cases go elsewhere rather than each retry"""
    if packs_state(d).get("voice") == "missing":
        return False
    try:
        drop_voice(d)
    except Exception:
        d.voice_dirty = True
        raise
    return True


def voice_dropped(d, failed):
    """a novoice case's finally: the pack it imported dropped; a drop that fails marks the device (voice_dirty) so the
    next novoice cases go elsewhere, and is raised only when the case itself did not fail ([failed])"""
    try:
        drop_voice(d)
    except Exception:
        d.voice_dirty = True
        if not failed:
            raise


def import_packs_ui(d, files=None):
    """a release build's packs (signed with the release key: the build's `youmo.packKey`) through the
    资源包 page and the file picker, as a user imports them; the text pack alone (a release run has no
    voice cases). Pushed to 下载 once"""
    files = files or pack_files(voice=False)
    path, ver = files["text"]
    name = os.path.basename(path)
    if not d.sh(f"ls /sdcard/Download/{name} 2>/dev/null").strip():
        d.adb("push", path, f"/sdcard/Download/{name}", check=True, timeout=600)
    # touched and scanned: adb push keeps the build's mtime, which could sort it off the picker's first screen
    d.sh(f"touch /sdcard/Download/{name}; "
         f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/Download/{name}")
    # the picker started afresh: one left open or remembering another folder by an earlier case hid the pack
    for p in re.findall(r"package:(\S*documentsui\S*)", d.sh("pm list packages documentsui")):
        d.sh(f"am force-stop {p}")
    home(d, "资源包")
    d.tap_text("导入资源包", after=0.5)
    in_picker(d)
    if "documentsui" not in d.top_activity():
        raise Blocked(f"导入资源包没出文件选择：{d.top_activity()}")
    s = d.screen()
    if s.find(text="近期的文件") or not s.find(text=name):
        to_downloads(d, s)
    d.tap_text(name, after=1.0)
    # the same pack a second time says 「…已经导入过，没有变化…导入完成」 (gate 3's rewrite and backup steps)
    s = d.wait(lambda x: x if x.find(contains="导入结果") or x.find(contains="已导入") or x.find(contains="导入完成") else None,
               timeout=180, step=1.0, what="导入结果")
    if not s.find(contains="文字包"):
        raise Blocked(f"文字包没导入：{s.texts()[:6]}")
    d.back(0.5)




def down(port="5556"):
    """emulator-<port> killed, if it is this AVD's (another project's emulator on the port is left)"""
    d = Device(emu_port(port))
    ours(d)
    subprocess.run([os.path.join(UAT, "tools", "emu-keyboard.sh"), "down"], capture_output=True,
                   env={**os.environ, "ANDROID_SERIAL": d.serial})
    d.adb("emu", "kill")
    for _ in range(30):
        if d.serial not in subprocess.run(["adb", "devices"], capture_output=True, text=True).stdout:
            break
        time.sleep(1)
    print(f"{d.serial} down")



def version(d):
    m = re.search(r"versionName=(\S+)", d.sh(f"dumpsys package {PKG} | grep -m1 versionName"))
    return m.group(1) if m else "?"


# the server ensure_fixtures started (not run's own): stopped when this process ends
_fixtures_server = None
_fixtures_checked = set()   # the HTTP ports found serving this checkout's fixtures


def ensure_fixtures(d):
    """the test page served and reversed to [d] before it is opened, whoever opens it (reset or
    open_page without run, too). A server already on this port is used only when its fields.html is
    this checkout's"""
    global HTTP_PORT, _fixtures_server
    HTTP_PORT = HTTP_PORT or http_port(d.port)
    # checked once a process and once a device: open_page comes here on every reset
    if HTTP_PORT in _fixtures_checked and getattr(d, "_fixtures_reversed", False):
        return
    s = __import__("socket").socket()
    serving = s.connect_ex(("127.0.0.1", HTTP_PORT)) == 0
    s.close()
    if not serving:
        _fixtures_server = start_server()
        __import__("atexit").register(_fixtures_server.terminate)
    elif HTTP_PORT not in _fixtures_checked and not serves_our_fixtures():
        stop(d, f"127.0.0.1:{HTTP_PORT} serves something else than {FIXTURES}/fields.html (another checkout's "
                 "fixtures, another program): stop it or set UAT_HTTP_PORT")
    _fixtures_checked.add(HTTP_PORT)
    if f"tcp:8000 tcp:{HTTP_PORT}" not in d.adb("reverse", "--list"):
        d.adb("reverse", "tcp:8000", f"tcp:{HTTP_PORT}", check=True)
    d._fixtures_reversed = True


FIXTURES = os.path.join(UAT, "fixtures")


def serves_our_fixtures():
    """the page on HTTP_PORT the same bytes as this checkout's uat/fixtures/fields.html"""
    import urllib.request
    try:
        with urllib.request.urlopen(f"http://127.0.0.1:{HTTP_PORT}/fields.html", timeout=5) as r:
            got = r.read()
    except OSError:
        return False
    with open(os.path.join(FIXTURES, "fields.html"), "rb") as f:
        return got == f.read()


def start_server():
    """the test page on 127.0.0.1 only; returns the process (stopped by its pid)"""
    s = __import__("socket").socket()
    busy = s.connect_ex(("127.0.0.1", HTTP_PORT)) == 0
    s.close()
    if busy:   # this run's port taken: its fixtures may be another checkout's
        sys.exit(f"127.0.0.1:{HTTP_PORT} is in use: stop that server or set UAT_HTTP_PORT")
    p = subprocess.Popen([sys.executable, "-m", "http.server", str(HTTP_PORT), "--bind", "127.0.0.1",
                          "-d", os.path.join(UAT, "fixtures")],
                         stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.8)
    return p


def run_name(day, ver, avd, build):
    """the run's record: each build's its own, and another AVD's (UAT_AVD=youmo29), or the same day's runs of one
    version read and wrote each other's results"""
    return f"{day.isoformat()}-emulator-{ver}-{build}" + ("" if avd == "youmo" else f"-{avd}")


def asked(a):
    """the cases --ids and --areas name, all of them for neither"""
    # every script loaded (the sheets and the results file show all cases of the run)
    load_scripts()
    areas = a.areas.split(",") if a.areas else None
    return [c for c in CASES.values() if (not a.ids or c.id in a.ids.split(","))
            and (not areas or c.area in areas)]


def with_devices(devices, run):
    """run(ports): the ports given, up already; "auto": as many as memory allows, started here and brought down after"""
    if devices != "auto":
        return run([emu_port(p) for p in devices.split(",")])
    ports = auto_ports()
    try:   # a Ctrl-C while they boot too: each in its own session, the signal does not reach them
        return run(up_many(ports))
    finally:
        down_all(ports)


STOP_S = 60   # what a run told to stop has for its finally blocks


def end_on_signals():
    """SIGTERM ends this process as Ctrl-C does, its finally blocks run; only the first of either counts, or a second
    would cut them short"""
    def end(*_):
        for s in (signal.SIGTERM, signal.SIGINT):
            signal.signal(s, signal.SIG_IGN)
        raise KeyboardInterrupt
    for s in (signal.SIGTERM, signal.SIGINT):
        signal.signal(s, end)


def run_part(args, env):
    """a `run` of its own to its end, its exit status; stopped with this process, by a signal it can clean up after
    (killed, it leaves its page server on the port)"""
    p = subprocess.Popen(args, env=env)
    try:
        return p.wait()
    finally:
        if p.poll() is None:
            p.send_signal(signal.SIGTERM)
            try:
                p.wait(STOP_S)
            except subprocess.TimeoutExpired:
                p.kill()
                p.wait()


# the file the big word list's cases are written for
FROST_SHA256 = "86473190c505691c7f1ef7b87345a16b555c75fea30527f472a151b6eb1ad41f"


def _is_frost(path):
    if not path or not os.path.isfile(path):
        return False
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest() == FROST_SHA256


# what cases take from outside the app's APK and the packs: (which, by id or by the helper their code calls; whether it is
# there; how to have it)
OUTSIDE = (
    ("frost", lambda: _is_frost(os.environ.get("UAT_FROST")), "UAT_FROST=<frost_dict_for_fcitx5.txt> (uat/README.md)"),
    ("testbed", lambda: testbed_apk() is not None, "./gradlew :testbed:assembleDebug"),
    (("ST-203", "ST-215"), lambda: shutil.which("node") is not None, "node on the PATH"),
    (("ST-215",), lambda: os.path.isfile(os.path.join(REPO, "lib/keyboard-scene/build/youmo-engine/youmo-engine.js")),
     "./gradlew :lib:keyboard-scene:youmoEngine"),
)


def takes(c, which):
    return c.fn is not None and which in _code_of(c.fn)[0] if isinstance(which, str) else c.id in which


def lacking(cases):
    """a line for each thing [cases] need that is not there"""
    lines = []
    for which, there, how in OUTSIDE:
        ids = [c.id for c in cases if takes(c, which)]
        if ids and not there():
            lines.append(f"{'、'.join(ids[:5])}{'…' if len(ids) > 5 else ''}: {how}")
    return lines


def cmd_release(a):
    """a release's device run: what the release build can do on the release APK, then the debug cases, and those of no
    voice pack, on the debug one, each a `run` of its own (a build is this module's for its whole life), into one record"""
    cases = asked(a)
    if not cases:
        sys.exit("no cases")
    lacks = lacking([c for c in cases if place(c.needs) in ("device", "release", "debug", "novoice")])
    if lacks:
        sys.exit("\n".join(["not started, these cases lack what they need:", *lacks]))
    parts = {b: [c.id for c in cases if (place(c.needs) in ("debug", "novoice")) == (b == "debug")]
             for b in ("release", "debug")}
    with hold_files(("release", "debug"), voice=any(place(c.needs) == "novoice" for c in cases)):
        versions = {b: apk_version(newest_apk(b), b) for b in parts}
        if len(set(versions.values())) > 1:
            sys.exit(f"the two APKs are not of one version, build both anew: {versions}")
        name = run_name(datetime.date.today(), versions["release"], AVD, "release")

        def both(ports):
            failed = []
            for build, ids in parts.items():
                if ids and run_part([sys.executable, os.path.abspath(__file__), "run", "--devices", ",".join(ports), "--no-voice",
                                     "--record", name, "--ids", ",".join(ids)],
                                    {**os.environ, "UAT_BUILD": build, "UAT_HELD": HELD}):
                    failed.append(build)
            return failed
        failed = with_devices(a.devices, both)
    results = read_json(os.path.join(OUT, name, "results.json"), {})
    told = [f"the {' and the '.join(failed)} build's part did not finish"] if failed else []
    told += [f"{state} {'、'.join(ids)}" for state in ("失败", "阻塞")
             if (ids := [c.id for c in cases if results.get(c.id, ("",))[0] == state])]
    if told:
        sys.exit("\n".join([*told, f"the record: uat/runs/{name}.md"]))


def apk_version(path, build):
    """the version in an APK's file name (io.github.sraw.youmo-<version>-<abi>-<build>.apk)"""
    m = re.fullmatch(rf"{re.escape(package_of('release'))}-(.+)-{ABI}-{build}\.apk", os.path.basename(path))
    return m.group(1) if m else os.path.basename(path)


def cmd_run(a):
    cases = asked(a)
    platform = getattr(a, "platform", "android")
    if platform != "android":
        cases = [c for c in cases if platform in c.platforms or a.ids]
    if not cases:
        sys.exit("no cases")
    if platform == "ios":
        return run_ios(a, cases)
    if platform == "harmony":
        return run_harmony(a, cases)
    debug = BUILD == "debug"   # the release build's cases take no voice pack
    with hold_files((BUILD,), voice=debug and not a.no_voice, voice_fun=debug and getattr(a, "voice_fun", False)):
        return with_devices(a.devices, lambda ports: run_on(a, cases, ports))


def up_many(ports):
    """emulators on [ports] booted together; if any did not boot, all are brought down and the run exits"""
    fails = {}
    def one(p):
        try:
            up(p)
        except SystemExit as e:
            fails[p] = e.code
        except Exception as e:   # the shim's build, adb timing out: not taken for a device that is up
            fails[p] = f"{type(e).__name__}: {e}"
    threads = [threading.Thread(target=one, args=(p,), daemon=True) for p in ports]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    if fails:
        down_all(ports)   # those booted, and those that failed after booting (root, the page's browser)
        sys.exit("; ".join(f"{p}: {m}" for p, m in fails.items()))
    return ports


def down_all(ports):
    """down() each of [ports]; one that will not go down does not keep the others up"""
    for p in ports:
        try:
            down(p)
        except (SystemExit, Exception) as e:
            print(f"emulator-{p}: not brought down ({e})")


def run_on(a, cases, ports):
    global HTTP_PORT
    fun = getattr(a, "voice_fun", False) and BUILD == "debug"
    if getattr(a, "voice_fun", False) and not fun:
        print(f"--voice-fun ignored: only a debug build imports the enhanced voice pack (UAT_BUILD={BUILD}); "
              "its cases are reported elsewhere", file=sys.stderr, flush=True)
    HTTP_PORT = HTTP_PORT or http_port(ports[0])
    for p in ports:
        d = Device(p)
        if d.sh("getprop sys.boot_completed").strip() != "1":
            sys.exit(f"{d.serial} is not up (uat.py up --port {p})")
        ours(d)
        # this run's now: a gate left up with --keep (gates.py) would find its mark later and kill it under the run
        d.sh(f"rm -f {GATE_MARK}")
        need_root(d)   # one started by hand
        # the voice pack only where it is used; a release run's packs come with each reset (clear_keeping_packs)
        install(d, not a.no_voice and BUILD == "debug", packs=BUILD == "debug", voice_fun=fun)
        d.adb("reverse", "tcp:8000", f"tcp:{HTTP_PORT}", check=True)
    ver = version(Device(ports[0]))
    name = getattr(a, "record", None) or run_name(datetime.date.today(), ver, AVD, BUILD)
    run = Run(name, [c.id for c in cases])
    # a case since removed from the scripts leaves the record, or its last row comes back each run
    for cid in [k for k in run.results if k not in CASES]:
        del run.results[cid]
    server = start_server()
    t0 = time.time()
    try:
        sch = Scheduler(cases, run, ports, not a.no_voice, fun)
        # daemons: a run told to stop ends with the case under way, not after all the rest
        threads = [threading.Thread(target=sch.device_loop, args=(p,), daemon=True) for p in ports]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
    finally:
        if server:
            server.terminate()
    wall = time.time() - t0
    for c in cases:
        if c.id not in run.results:
            run.record(c, "阻塞", sch.why_left(c.id), "-", 0)
    sheets = build_sheets(run, cases)
    p = write_results(run, cases, ver, ports, wall, sheets, not a.no_voice)
    counts = {}
    for cid in run.ids:
        if cid not in run.away:
            st = run.results[cid][0]
            counts[st] = counts.get(st, 0) + 1
    nshots = sum(1 for x in run.shots if x[0] in run.ids and x[0] not in run.away)
    away = len(run.away)
    print(f"{len(run.ids) - away} cases in {wall:.0f} s: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items()))
          + (f"; {away} run elsewhere (在别处跑)" if away else ""))
    print(f"results {os.path.relpath(p, REPO)}; {len(sheets)} sheets, {nshots} shots in {os.path.relpath(run.dir, REPO)}/")
    if sch.stopped:
        sys.exit("stopped before its cases were done: " + "; ".join(f"{p}: {why}" for p, why in sorted(sch.stopped.items())))


class Faults:
    """the platform's crashes and freezes, each put down to the case it happened in by the device's clock: one is logged
    seconds later, as the next case runs. A log that cannot be read is no 'none': the cases it leaves unknown are blocked"""

    def __init__(self, d, run):
        self.d, self.run, self.reads = d, run, hasattr(d, "faults")
        self.began, self.unread = [], []   # (when on the device, case), the cases run since the log was last read
        self.silent = 0   # cases in a row with neither the clock nor the log read
        if self.reads:
            d.faults()

    def begin(self, c):
        if self.reads:
            try:
                when = self.d.now()
            except Exception:   # its own faults then go to the case before; its end says the device does not answer
                when = None
            self.began.append((when, c))
            self.unread.append(c)

    def gone(self):
        """no answer over three cases in a row, nor to one more question"""
        if self.silent == 3:
            try:
                self.d.now()
                self.silent = 0
            except Exception:
                self.silent += 1
        return self.silent > 3

    def told(self):
        """those logged since, each to its case; why not, where the log cannot be read"""
        if not self.reads or not self.began:
            return None
        try:
            new = self.d.faults()
        except Exception as e:
            self.silent = 0 if self.began[-1][0] else self.silent + 1
            return str(e) or type(e).__name__
        self.unread, self.silent = [], 0
        for when, what in new:
            of = [c for at, c in self.began if when and at and at <= when]
            self.run.amend(of[-1] if of else self.began[-1][1], "失败", what)
        return None

    def end(self, wait=12):
        """a freeze is logged some seconds after it"""
        if not self.began:
            return
        time.sleep(wait)
        if why := self.told():
            # the last case's freeze may be what was logged since it was read
            for c in self.unread or [self.began[-1][1]]:
                self.run.amend(c, "阻塞", f"不知道有没有闪退：{why}")


def run_cases_on(d, cases, run):
    """[cases] one after another on another platform's driver d, each from its baseline afresh (d.reach)"""
    faults = Faults(d, run)
    for c in cases:
        if c.unmet(d):   # not run here: nothing of it on the device
            run_case(d, c, run)
            continue
        if faults.gone():   # each wait on a device that has gone takes minutes
            run.record(c, "阻塞", "没跑到（设备连着三条用例没有应答）", d.port, 0)
            continue
        faults.begin(c)
        try:
            d.reach(c.base, c.page)
        except Exception as e:   # any: the case is blocked, the run goes on
            run.record(c, "阻塞", f"基线没到：{e}", d.port, 0)
            faults.told()
            continue
        run_case(d, c, run)
        faults.told()
    faults.end()


IOS = os.path.join(REPO, "ios")
IOS_APP = os.path.join(IOS, "build/dd/Build/Products/Debug-iphonesimulator/Youmo.app")


def ios_sim(name):
    """the UDID of the simulator [name] (one of its own per worktree: `xcrun simctl clone`)"""
    out = subprocess.run(["xcrun", "simctl", "list", "devices", "available"], capture_output=True, text=True).stdout
    m = re.search(rf"^\s*{re.escape(name)} \(([0-9A-F-]+)\)", out, re.M)
    if not m:
        sys.exit(f"no simulator {name}: xcrun simctl clone <one> {name}")
    return m.group(1)


def ios_up(udid, pack, out):
    """the simulator as sim-test.sh leaves it: the app installed, our keyboard listed first with 完全访问, the text
    pack where the app imports it from; then the XCUITest loop started, its commands in [out]"""
    if not os.path.isdir(IOS_APP):
        sys.exit("build first: ios/tools/build.sh")
    sim = lambda *a, **k: subprocess.run(["xcrun", "simctl", *a], check=True, capture_output=True, **k)
    data = os.path.expanduser(f"~/Library/Developer/CoreSimulator/Devices/{udid}/data")
    subprocess.run(["xcrun", "simctl", "boot", udid], capture_output=True)
    sim("bootstatus", udid, "-b")
    sim("install", udid, IOS_APP)
    prefs = [(".GlobalPreferences", "AppleKeyboards", "-array", f"{IOS_BUNDLE}.keyboard", "en_US@sw=QWERTY;hw=Automatic"),
             (".GlobalPreferences", "AppleKeyboardsExpanded", "-int", "1"),
             (".GlobalPreferences", "AppleLanguages", "-array", "zh-Hans", "en"),
             (".GlobalPreferences", "AppleLocale", "zh_CN"),
             ("com.apple.keyboard.preferences", "KeyboardLastUsed", f"{IOS_BUNDLE}.keyboard")]
    for p in prefs:
        sim("spawn", udid, "defaults", "write", *p)
    # 完全访问 (TCC, written while the simulator is down; the keyboard list too is read at boot)
    sim("shutdown", udid)
    for c in (IOS_BUNDLE, f"{IOS_BUNDLE}.keyboard"):
        subprocess.run(["sqlite3", f"{data}/Library/TCC/TCC.db",
                        "insert or replace into access (service, client, client_type, auth_value, auth_reason, "
                        f"auth_version, flags) values ('kTCCServiceKeyboardNetwork', '{c}', 0, 2, 4, 1, 0)"], check=True)
    sim("boot", udid)
    sim("bootstatus", udid, "-b")
    # inside the simulator's own files, where the app may read it
    dest = os.path.join(data, "Media", "youmo-uat", "text.youmopack")
    os.makedirs(os.path.dirname(dest), exist_ok=True)
    if not os.path.exists(dest) or os.path.getsize(dest) != os.path.getsize(pack):
        # a clone where the file system has them (APFS): the pack is 300 MB
        if subprocess.run(["cp", "-c", pack, dest], capture_output=True).returncode != 0:
            shutil.copyfile(pack, dest)
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    env = {**os.environ, "TEST_RUNNER_UAT_DIR": out, "TEST_RUNNER_PACK_PATH": dest}
    log = open(os.path.join(os.path.dirname(out), "uitest-loop.log"), "w")
    proc = subprocess.Popen(["xcodebuild", "test-without-building", "-project", os.path.join(IOS, "Youmo.xcodeproj"),
                             "-scheme", "Youmo", "-derivedDataPath", os.path.join(IOS, "build/dd"),
                             "-destination", f"id={udid}", "-only-testing:YoumoUITests/UatLoop/testLoop"],
                            env=env, stdout=log, stderr=subprocess.STDOUT)
    # xcodebuild builds nothing but takes a while to start the runner
    return IosLoop(out, proc, timeout=90)


def ios_version():
    plist = os.path.join(IOS_APP, "Info.plist")
    return subprocess.run(["plutil", "-extract", "CFBundleShortVersionString", "raw", plist],
                          capture_output=True, text=True).stdout.strip() or "?"


def run_ios(a, cases):
    """the cases tagged for iOS (or [cases] named) on the simulator a.sim, one at a time; the simulator shut down
    after unless --keep"""
    udid = ios_sim(a.sim)
    pack = os.path.expanduser(a.pack or newest_text_pack() or "")
    if not os.path.isfile(pack):
        sys.exit(f"no text pack at {pack or 'app/build/packs'} (--pack; ./gradlew :app:packTextPack)")
    run = Run(f"{datetime.date.today().isoformat()}-ios-{ios_version()}", [c.id for c in cases], "ios")
    loop = ios_up(udid, pack, os.path.join(run.dir, "loop"))
    d = IosDriver(udid, run, loop)
    t0 = time.time()
    try:
        loop.call("ready", timeout=300)
        run_cases_on(d, cases, run)
    finally:
        try:
            loop.call("quit", timeout=10)
        except Blocked:
            pass
        loop.proc.terminate()
        if not a.keep:
            subprocess.run(["xcrun", "simctl", "shutdown", udid], capture_output=True)
    counts = {}
    for cid in run.ids:
        counts[run.results[cid][0]] = counts.get(run.results[cid][0], 0) + 1
    print(f"iOS {len(run.ids)} cases in {time.time() - t0:.0f} s: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    print(f"results {os.path.relpath(run.dir, REPO)}/results.json")


def harmony_version():
    with open(os.path.join(REPO, "harmony/AppScope/app.json5"), encoding="utf-8") as f:
        m = re.search(r'"versionName"\s*:\s*"([^"]+)"', f.read())
    return m.group(1) if m else "?"


# from the best to the worst: what a case run on both packages is recorded as
HARMONY_WORST = ("通过", "待看图", "跳过", "阻塞", "失败")


def harmony_passes(d, cases, run, haps=None):
    """[cases] on each package that has some: those in [haps] installed in turn, else the one installed"""
    if haps:
        packages = [p for p in ("main", "nopack") if any(p == "nopack" and harmony_wants(c) & {HARMONY_NOPACK, HARMONY_BOTH}
                                                         or p == "main" and HARMONY_NOPACK not in harmony_wants(c) for c in cases)]
        missing = [p for p in packages if not os.path.exists(os.path.join(haps, p, "entry-default-signed.hap"))]
        if missing:
            sys.exit(f"{haps} 里没有 {'、'.join(missing)}：先跑 uat/tools/harmony-haps.sh")
    else:
        packages = [d.package()]
    elsewhere = {}
    for p in packages:
        if haps:
            d.room()
            d.install(os.path.join(haps, p))
            if d.package() != p:
                sys.exit(f"{haps}/{p} 装上以后不是 {p} 包（自带文字包的才是 main）")
        width = d.width()
        here = []
        for c in cases:
            if c.unmet(d):   # neither package's
                if c.id not in run.results:
                    here.append(c)
            elif why := harmony_lacks(c, p, width):
                elsewhere[c.id] = why
            else:
                here.append(c)
        before = {c.id: run.results[c.id] for c in here if c.id in run.results}
        run.prev.update({cid: r[4] for cid, r in before.items()})
        run_cases_on(d, here, run)
        for c in here:
            if c.id in before:
                old, new = before[c.id], run.results[c.id]
                if HARMONY_WORST.index(old[0]) > HARMONY_WORST.index(new[0]):
                    run.results[c.id] = (old[0], f"{old[1]}（另一个包：{new[0]}）", *new[2:])
                    run.save()
    for c in cases:
        if c.id not in run.results:
            run.record(c, "在别处跑", f"鸿蒙：{elsewhere[c.id]}", d.port, 0)


def run_harmony(a, cases):
    """the cases tagged for HarmonyOS (or [cases] named) on the device a.hdc, one at a time. With --haps the run installs
    the packages of uat/tools/harmony-haps.sh itself: main for all but the cases that want nopack, then nopack for those;
    without it the app is the one installed there before, and the other package's cases are 在别处跑"""
    serial = a.hdc or (subprocess.run([HDC, "list", "targets"], capture_output=True, text=True).stdout.split() or [""])[0]
    if not serial or serial.startswith("["):
        sys.exit("no HarmonyOS device (--hdc <serial>; hdc list targets)")
    # every case clears the app's data (reach): an emulator's serial is an address on this machine
    if not serial.startswith(("127.0.0.1:", "localhost:")) and not getattr(a, "real_device", False):
        sys.exit(f"{serial} is not an emulator: each case clears the app's data there (--real-device to run anyway)")
    run = Run(f"{datetime.date.today().isoformat()}-harmony-{harmony_version()}", [c.id for c in cases], "harmony")
    d = HarmonyDriver(serial, run, HdcShell(serial))
    # left on by a run killed in AX-25, it makes every case's taps explore
    from harmony_reader import Reader
    Reader(d).off()
    try:
        d.faults()
    except Blocked as e:
        sys.exit(f"{e}：闪退了也不会知道")
    t0 = time.time()
    harmony_passes(d, cases, run, a.haps)
    counts = {}
    for cid in run.ids:
        counts[run.results[cid][0]] = counts.get(run.results[cid][0], 0) + 1
    print(f"鸿蒙 {len(run.ids)} cases in {time.time() - t0:.0f} s: " + ", ".join(f"{k} {v}" for k, v in sorted(counts.items())))
    print(f"results {os.path.relpath(run.dir, REPO)}/results.json")


# the test sources `uat.py jvm` reads @Uat from
JVM_ROOTS = [os.path.join(REPO, p) for p in ("app/src/test", "lib/ime-core/src/test", "lib/engine-binding/src/test",
                                             "lib/ime-eval/src/uatTest", "lib/keyboard-scene/src/commonTest", "lib/keyboard-scene/src/jvmTest")]
# the Rust tests it reads // @Uat from, and the `cargo test` output their results come from
CARGO_ROOTS = [os.path.join(REPO, "lib/engine-rs")]
CARGO_LOG = "lib/engine-rs/target/test.log"
_JVM_FOUND = {}


def jvm_needs(cid):
    """the needs= of a case with a **JVM** line and no script: "jvm:" and the tests carrying its @Uat"""
    if not _JVM_FOUND:
        _JVM_FOUND.update(all_uat_tests())
    tests = [f"{cls.rsplit('.', 1)[-1]}.{method}" for cls, method in _JVM_FOUND.get(cid, [])]
    return "jvm:" + "、".join(tests) if tests else NO_UAT_TEST


UAT_RE = re.compile(r'@Uat\(([^)]*)\)\s*(?:@\w+(?:\([^)]*\))?\s*)*fun\s+(?:`([^`\n]+)`|(\w+))\s*\(')


CLASS_RE = re.compile(r"^([ \t]*)(?:(?:internal|private|open|abstract|data|inner)\s+)*class\s+(\w+)", re.M)


def enclosing_class(classes, pos, indent):
    """JUnit's name of the class a method at [pos] indented [indent] is in, from [classes] [(pos, indent,
    name)] in order: a nested class is Outer$Inner, as the XML names it (formatted code: a class's members
    sit deeper than it, and a class ends where one at its depth or shallower begins)"""
    stack = []
    for at, ind, name in classes:
        if at > pos:
            break
        while stack and stack[-1][0] >= ind:
            stack.pop()
        stack.append((ind, name))
    return "$".join(name for ind, name in stack if ind < indent)


def uat_tests(roots):
    """{case id: [(test class, method)]} from @Uat("…") on test methods under [roots]"""
    found = {}
    for root in roots:
        for dirpath, _, files in os.walk(root):
            for name in files:
                if not name.endswith(".kt"):
                    continue
                text = open(os.path.join(dirpath, name), encoding="utf-8").read()
                pkg = re.search(r"^package\s+([\w.]+)", text, re.M)
                classes = [(m.start(), len(m.group(1).expandtabs()), m.group(2)) for m in CLASS_RE.finditer(text)]
                if not classes:
                    continue
                # UAT_RE falling short drops a case without a word: a method name it cannot read
                matched = len(UAT_RE.findall(text))
                if matched != text.count("@Uat("):
                    print(f"warning: {name}: {text.count('@Uat(')} @Uat, {matched} read", file=sys.stderr)
                for m in UAT_RE.finditer(text):
                    line = text.rfind("\n", 0, m.start()) + 1
                    indent = len(text[line:m.start()].expandtabs())
                    cls = enclosing_class(classes, m.start(), indent)
                    if not cls:
                        continue
                    fqcn = (pkg.group(1) + "." if pkg else "") + cls
                    for cid in re.findall(r'"([^"]+)"', m.group(1)):
                        found.setdefault(cid, []).append((fqcn, m.group(2) or m.group(3)))
    return found


CARGO_UAT_RE = re.compile(r"^[ \t]*// @Uat\(([^)]*)\)[ \t]*\n(?:[ \t]*//[^\n]*\n)*[ \t]*#\[test\][ \t]*\n[ \t]*fn[ \t]+(\w+)[ \t]*\(", re.M)


def _uat_tags(text):
    """the // @Uat comments of text, one missing its ("ID") too: the readers pass over it without a word"""
    return len(re.findall(r"^\s*//\s*@Uat\b", text, re.M))


def cargo_uat_tests(roots):
    """{case id: [("cargo", function)]} from // @Uat("…") above Rust #[test] functions under [roots]"""
    found = {}
    for root in roots:
        for dirpath, dirs, files in os.walk(root):
            dirs[:] = [d for d in dirs if d != "target"]
            for name in files:
                if not name.endswith(".rs"):
                    continue
                text = open(os.path.join(dirpath, name), encoding="utf-8").read()
                matched = CARGO_UAT_RE.findall(text)
                if len(matched) != _uat_tags(text):
                    print(f"warning: {name}: {_uat_tags(text)} @Uat, {len(matched)} read", file=sys.stderr)
                for ids, fn in matched:
                    for cid in re.findall(r'"([^"]+)"', ids):
                        found.setdefault(cid, []).append(("cargo", fn))
    return found


def cargo_results(path):
    """{("cargo", function): (state, None, "")} from `cargo test`'s output, the worse where two share a name"""
    out = {}
    if not os.path.isfile(path):
        return out
    states = {"ok": "通过", "FAILED": "失败", "ignored": "跳过"}
    for m in re.finditer(r"^test (?:\S+::)?(\w+) \.\.\. (ok|FAILED|ignored)", open(path, encoding="utf-8").read(), re.M):
        key, state = ("cargo", m.group(1)), states[m.group(2)]
        if key not in out or WORSE.index(state) < WORSE.index(out[key][0]):
            out[key] = (state, None, "")
    return out


def all_uat_tests():
    found = uat_tests(JVM_ROOTS)
    for cid, tests in cargo_uat_tests(CARGO_ROOTS).items():
        found.setdefault(cid, []).extend(tests)
    return found


# the Swift test sources `uat.py ios-unit` and counts read // @Uat from
IOS_UAT_ROOTS = [os.path.join(REPO, "ios", p) for p in ("HarnessTests", "UITests", "UnitTests", "Tests")]
# among the comment lines right above a test's func: one with code between belongs to no test
IOS_UAT_RE = re.compile(r'^[ \t]*// @Uat\(([^)]*)\)[ \t]*\n(?:[ \t]*//[^\n]*\n)*[ \t]*func[ \t]+(test\w+)[ \t]*\(', re.M)
SWIFT_CLASS_RE = re.compile(r"^(?:final\s+)?class\s+(\w+)|^extension\s+(\w+)", re.M)


def ios_uat_tests(roots):
    """{case id: [(test class, method)]} from // @Uat("…") above Swift test methods under [roots]; the class is the
    top-level class or extension the method is in, as xcresult names it"""
    found = {}
    for root in roots:
        for dirpath, _, files in os.walk(root):
            for name in sorted(files):
                if not name.endswith(".swift"):
                    continue
                text = open(os.path.join(dirpath, name), encoding="utf-8").read()
                classes = [(m.start(), m.group(1) or m.group(2)) for m in SWIFT_CLASS_RE.finditer(text)]
                matched = len(IOS_UAT_RE.findall(text))
                if matched != _uat_tags(text):
                    print(f"warning: {name}: {_uat_tags(text)} @Uat, {matched} read", file=sys.stderr)
                for m in IOS_UAT_RE.finditer(text):
                    cls = next((n for at, n in reversed(classes) if at < m.start()), None)
                    if not cls:
                        continue
                    for cid in re.findall(r'"([^"]+)"', m.group(1)):
                        found.setdefault(cid, []).append((cls, m.group(2)))
    return found


def xcresult_results(path):
    """{(class, method): (state, seconds, message)} of each test in the xcresult at [path] (xcresulttool's test-results)"""
    out = subprocess.run(["xcrun", "xcresulttool", "get", "test-results", "tests", "--path", path],
                         capture_output=True, text=True, check=True).stdout
    return xcresult_tests(json.loads(out))


def xcresult_tests(doc):
    """xcresult_results' reading of xcresulttool's JSON [doc]: a Test Case under its Test Suite"""
    states = {"Passed": "通过", "Failed": "失败", "Skipped": "跳过", "Expected Failure": "通过"}
    out = {}

    def walk(node, suite):
        kind = node.get("nodeType")
        if kind == "Test Case":
            method = re.sub(r"\(\)$", "", node.get("name", ""))
            dur = re.match(r"([\d.]+)", str(node.get("duration", "0"))) or None
            failures = [c.get("name", "") for c in node.get("children", []) if c.get("nodeType") == "Failure Message"]
            state = states.get(node.get("result"), "阻塞")
            key = (suite, method)
            if key not in out or WORSE.index(state) < WORSE.index(out[key][0]):
                out[key] = (state, float(dur.group(1)) if dur else 0.0, (failures or [""])[0][:200])
            return
        for c in node.get("children", []):
            walk(c, node.get("name") if kind == "Test Suite" else suite)

    for n in doc.get("testNodes", []):
        walk(n, None)
    return out


def named_tests(needs):
    """the "Class.method" names a needs=jvm text lists ("Class" alone names no method), separated by 、; what follows a
    name after ， is said of the other platforms"""
    names = [n.split("，", 1)[0].strip() for n in needs.split(":", 1)[1].split("、")]
    return [n for n in names if "." in n]


def needs_problems(cases, found):
    """for each needs=jvm case in [cases] {id: needs}: the tests its needs= names that do not carry its
    @Uat in [found] (uat_tests'), so their results would never reach the case"""
    have = {}
    for cid, tests in found.items():
        for cls, method in tests:
            have.setdefault(f"{cls.rsplit('.', 1)[-1]}.{method}", set()).add(cid)
    out = []
    for cid, needs in sorted(cases.items()):
        if place(needs) != "jvm":
            continue
        for n in named_tests(needs):
            if n not in have:
                out.append(f"{cid}: needs= names {n}, which has no @Uat")
            elif cid not in have[n]:
                out.append(f"{cid}: needs= names {n}, whose @Uat is {'、'.join(sorted(have[n]))}'s")
    return out


def junit_results(dirs):
    """{(class, method): (state, seconds, message)} from the JUnit XML under [dirs]"""
    import xml.etree.ElementTree as ET
    out = {}
    for d in dirs:
        if not os.path.isdir(d):
            continue
        for name in sorted(os.listdir(d)):
            if not (name.startswith("TEST-") and name.endswith(".xml")):
                continue
            for tc in ET.parse(os.path.join(d, name)).getroot().iter("testcase"):
                bad = tc.find("failure")
                if bad is None:
                    bad = tc.find("error")
                state = "跳过" if tc.find("skipped") is not None else ("失败" if bad is not None else "通过")
                msg = ((bad.get("message") or "").splitlines() or [""])[0][:200] if bad is not None else ""
                # a multiplatform module's jvmTest (keyboard-scene) names its methods "name[jvm]", a parameterized
                # class "name[enhanced false]"
                key = (tc.get("classname"), re.sub(r"\[[^\]]*\]$", "", tc.get("name") or ""))
                # the same test in two results (SDK 35's and 29's, each parameter's): the worse counts
                if key not in out or WORSE.index(state) < WORSE.index(out[key][0]):
                    out[key] = (state, float(tc.get("time") or 0), msg)
    return out


WORSE = ("失败", "阻塞", "跳过", "通过")


def jvm_record(found, results, expected=()):
    """{case id: (state, seen)}: each case's tests' results; a case with a test that did not run is 阻塞,
    and so is each of [expected] (the scripts' needs=jvm cases) with no @Uat test at all: a test renamed
    or overwritten must not drop its case from the record without a word"""
    rec = {cid: ("阻塞", "没有 @Uat 测试") for cid in expected if cid not in found}
    for cid, tests in sorted(found.items()):
        states, seen = [], []
        for cls, method in tests:
            r = results.get((cls, method))
            short = f"{cls.rsplit('.', 1)[-1]}.{method}"
            if r is None:
                states.append("阻塞")
                seen.append(f"{short} 没有结果")
            else:
                states.append(r[0])
                seen.append(short + (f" {r[1]:.1f} s" if r[1] is not None else "") + (f"：{r[2]}" if r[2] else ""))
        state = next((s for s in WORSE if s in states), "通过")
        rec[cid] = (state, "；".join(seen))
    return dict(sorted(rec.items()))


def cmd_jvm(a):
    """the cases the app's and ime-core's JVM tests and the Rust engine's assert, recorded as a run of their own"""
    dirs = [os.path.join(REPO, p) for p in a.results.split(",")]
    load_scripts()
    expected = [c.id for c in CASES.values() if place(c.needs) == "jvm"]
    found = all_uat_tests()
    rec = jvm_record(found, {**junit_results(dirs), **cargo_results(os.path.join(REPO, a.cargo_log))}, expected)
    problems = needs_problems({c.id: c.needs for c in CASES.values()}, found)
    for p in problems:
        print("problem:", p)
    ver = subprocess.run(["git", "-C", REPO, "describe", "--tags"], capture_output=True, text=True).stdout.strip() or "unknown"
    name = f"{datetime.date.today().isoformat()}-jvm-{ver}"
    counts = {}
    for st, _ in rec.values():
        counts[st] = counts.get(st, 0) + 1
    lines = [f"# {name}", "", f"- 跑法：`uat/tools/uat.py jvm`（JUnit 结果：{', '.join(os.path.relpath(d, REPO) for d in dirs)}；Rust：{a.cargo_log}）；"
             f"共 {len(rec)} 条：" + "，".join(f"{k} {v}" for k, v in counts.items()), "",
             "| 编号 | 结果 | 测试 |", "|---|---|---|"]
    lines += [f"| {cid} | {st} | {seen.replace('|', '/').replace(chr(10), ' ')} |" for cid, (st, seen) in rec.items()]
    path = os.path.join(REPO, "uat", "runs", name + ".md")
    write_record(path, "\n".join(lines) + "\n")
    print(f"{len(rec)} cases: " + ", ".join(f"{v} {k}" for k, v in counts.items()) + f"; {os.path.relpath(path, REPO)}")
    return 0 if all(st == "通过" for st, _ in rec.values()) and not problems else 1


# the .ets test sources `uat.py harmony-unit` and counts read // @Uat from
HARMONY_UAT_ROOTS = [os.path.join(REPO, "harmony", "entry", "src", "ohosTest", "ets")]
# a harness case starts it('<case>', …, harnessCase('<Class>/<case>', …) on its line or the next
HARMONY_UAT_RE = re.compile(r"^[ \t]*// @Uat\(([^)]*)\)[ \t]*\n(?:[ \t]*//[^\n]*\n)*[ \t]*it\('\w+'[^\n]*\n?[^\n]*?"
                            r"harnessCase\('(\w+)/(\w+)'", re.M)
# harness.sh's results file: where it writes each case's outcome
HARMONY_RESULTS = os.path.join(REPO, "harmony", "entry", "build", "harness-results.tsv")


def harmony_uat_tests(roots):
    """{case id: [(class, case)]} from // @Uat("…") above the harness's it(…) cases under [roots], as harnessCase
    names them"""
    found = {}
    for root in roots:
        for dirpath, _, files in os.walk(root):
            for name in sorted(files):
                if not name.endswith(".ets"):
                    continue
                text = open(os.path.join(dirpath, name), encoding="utf-8").read()
                matched = HARMONY_UAT_RE.findall(text)
                if len(matched) != _uat_tags(text):
                    print(f"warning: {name}: {_uat_tags(text)} @Uat, {len(matched)} read", file=sys.stderr)
                for ids, cls, method in matched:
                    for cid in re.findall(r'"([^"]+)"', ids):
                        found.setdefault(cid, []).append((cls, method))
    return found


def harmony_results(path):
    """({(class, case): (state, None, message)}, the commit) from harness.sh's results file: a # line with the commit
    run, then <Class>/<case>, 通过/失败/阻塞, why"""
    results, head = {}, None
    for line in open(path, encoding="utf-8"):
        if line.startswith("# "):
            head = line[2:].strip()
            continue
        parts = line.rstrip("\n").split("\t")
        if len(parts) >= 2 and "/" in parts[0]:
            cls, method = parts[0].split("/", 1)
            results[(cls, method)] = (parts[1], None, parts[2] if len(parts) > 2 else "")
    return results, head


def cmd_harmony_unit(a):
    """the cases the HarmonyOS harness asserts by // @Uat, from harness.sh's results, recorded as a run of their own"""
    load_scripts()
    expected = [c.id for c in CASES.values() if "harmonyunit" in kinds_of(c.needs)]
    if not expected:
        print("no case says needs=harmonyunit", file=sys.stderr)
        return 1
    found = harmony_uat_tests(HARMONY_UAT_ROOTS)
    if not os.path.exists(a.results):
        print(f"no {a.results}: run harmony/tools/harness.sh first", file=sys.stderr)
        return 1
    results, head = harmony_results(a.results)
    now = subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    if (head or "").endswith("-dirty"):
        print(f"{a.results} was run on uncommitted changes: commit, then run harness.sh again", file=sys.stderr)
        return 1
    if head != now:
        print(f"{a.results} is of {head or 'no commit'}, not of HEAD {now}: run harness.sh again", file=sys.stderr)
        return 1
    rec = jvm_record({c: found[c] for c in expected if c in found}, results, expected)
    ver = subprocess.run(["git", "-C", REPO, "describe", "--tags"], capture_output=True, text=True).stdout.strip() or "unknown"
    name = f"{datetime.date.today().isoformat()}-harmonyunit-{ver}"
    counts = {}
    for st, _ in rec.values():
        counts[st] = counts.get(st, 0) + 1
    lines = [f"# {name}", "", f"- 跑法：`harmony/tools/harness.sh`，`uat/tools/uat.py harmony-unit`（{a.results}）；"
             f"共 {len(rec)} 条：" + "，".join(f"{k} {v}" for k, v in counts.items()), "",
             "| 编号 | 结果 | 测试 |", "|---|---|---|"]
    lines += [f"| {cid} | {st} | {seen.replace('|', '/').replace(chr(10), ' ')} |" for cid, (st, seen) in rec.items()]
    path = os.path.join(REPO, "uat", "runs", name + ".md")
    write_record(path, "\n".join(lines) + "\n")
    print(f"{len(rec)} cases: " + ", ".join(f"{v} {k}" for k, v in counts.items()) + f"; {os.path.relpath(path, REPO)}")
    return 0 if all(st == "通过" for st, _ in rec.values()) else 1


def cmd_ios_unit(a):
    """the cases the harness and other iOS tests assert by // @Uat, from an xcresult, recorded as a run of their own;
    not part of matrix(), which reads the platforms' device runs"""
    load_scripts()
    expected = [c.id for c in CASES.values() if "iosunit" in kinds_of(c.needs)]
    if not expected:
        print("no case says needs=iosunit", file=sys.stderr)
        return 1
    found = ios_uat_tests(IOS_UAT_ROOTS)
    now = subprocess.run(["git", "-C", REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
    for path in a.xcresult:
        if not os.path.isdir(path):
            print(f"no {path}: run ios/tools/sim-test.sh <text pack> unit first", file=sys.stderr)
            return 1
        # sim-test.sh's note of the commit it built, beside the bundle; an older run without one is taken on trust
        note = re.sub(r"\.xcresult/?$", "", path) + ".commit"
        if os.path.exists(note):
            head = open(note, encoding="utf-8").read().strip()
            if head.endswith("-dirty"):
                print(f"{path} was run on uncommitted changes: commit, then run sim-test.sh again", file=sys.stderr)
                return 1
            if head != now:
                print(f"{path} is of {head}, not of HEAD {now}: run sim-test.sh again", file=sys.stderr)
                return 1
        else:
            print(f"warning: {path} says no commit; recorded under HEAD {now}", file=sys.stderr)
    results = {}
    for path in a.xcresult:
        for k, v in xcresult_results(path).items():
            if k not in results or WORSE.index(v[0]) < WORSE.index(results[k][0]):
                results[k] = v
    # each case whose needs= says iosunit, and only those: an XCUITest's @Uat alone is not this run's
    rec = jvm_record({c: found[c] for c in expected if c in found}, results, expected)
    ver = subprocess.run(["git", "-C", REPO, "describe", "--tags"], capture_output=True, text=True).stdout.strip() or "unknown"
    name = f"{datetime.date.today().isoformat()}-iosunit-{ver}"
    counts = {}
    for st, _ in rec.values():
        counts[st] = counts.get(st, 0) + 1
    lines = [f"# {name}", "", f"- 跑法：`uat/tools/uat.py ios-unit`（{', '.join(a.xcresult)}）；"
             f"共 {len(rec)} 条：" + "，".join(f"{k} {v}" for k, v in counts.items()), "",
             "| 编号 | 结果 | 测试 |", "|---|---|---|"]
    lines += [f"| {cid} | {st} | {seen.replace('|', '/').replace(chr(10), ' ')} |" for cid, (st, seen) in rec.items()]
    path = os.path.join(REPO, "uat", "runs", name + ".md")
    write_record(path, "\n".join(lines) + "\n")
    print(f"{len(rec)} cases: " + ", ".join(f"{v} {k}" for k, v in counts.items()) + f"; {os.path.relpath(path, REPO)}")
    return 0 if all(st == "通过" for st, _ in rec.values()) else 1


def kinds_of(needs):
    """the kinds of a needs=, before its first colon"""
    return needs.split(":", 1)[0].split(",") if needs else []


def place(needs):
    """where a case runs, from its needs=: device (the emulator runs), or one of ELSEWHERE's keys"""
    if not needs:
        return "device"
    kinds = needs.split(":", 1)[0].split(",")
    for k in ELSEWHERE:
        if k in kinds:
            return k
    return "device"   # skip:/block: stay in the emulator runs, as 跳过/阻塞


def not_neutral(c):
    """why case c cannot run on another platform as written ([] when it can): a needs= (it runs elsewhere), a baseline
    that is not an input method or keyboard chosen, a step beyond DRIVER_STEPS or called with arguments Driver's
    does not take, or the driver handed to anything (a helper may do what DRIVER_STEPS cannot)"""
    why = []
    if c.needs and kinds_of(c.needs) != ["debug"]:   # Android's build alone
        why.append(f"needs {c.needs}")
    if c.base != "B0" and c.base not in IM_BASES and c.base not in PINYIN_KEYBOARDS:
        why.append(f"base {c.base}")
    try:
        fn = ast.parse(textwrap.dedent(inspect.getsource(c.fn))).body[0]
    except (OSError, TypeError, SyntaxError, IndexError):
        return why + ["its source unreadable"]
    if not isinstance(fn, ast.FunctionDef) or not fn.args.args:
        return why + ["not a def taking the driver"]
    d = fn.args.args[0].arg
    parent = {child: n for n in ast.walk(fn) for child in ast.iter_child_nodes(n)}
    for n in ast.walk(fn):
        if isinstance(n, ast.Name) and n.id == d:
            p = parent[n]
            if isinstance(p, ast.Attribute) and p.value is n:
                if p.attr not in DRIVER_STEPS:
                    why.append(f"{d}.{p.attr}")
                    continue
                # the arguments Driver takes: Android's Device takes more (pick's s=), meaning something else there
                call = parent.get(p)
                if isinstance(call, ast.Call) and call.func is p and \
                        not any(isinstance(x, ast.Starred) for x in call.args) and all(k.arg for k in call.keywords):
                    try:
                        inspect.signature(getattr(Driver, p.attr)).bind(None, *call.args,
                                                                         **{k.arg: k.value for k in call.keywords})
                    except TypeError:
                        why.append(f"{d}.{p.attr}'s arguments")
            else:
                func = p.func if isinstance(p, ast.Call) and n in p.args else None
                if (getattr(func, "id", None) or getattr(func, "attr", None)) in NEUTRAL_HELPERS:
                    continue
                why.append(f"{d} handed on")
    return list(dict.fromkeys(why))


# helpers that take the driver and go by d.platform themselves, each platform's steps in its own branch
NEUTRAL_HELPERS = {"t9", "latin_mix", "block_candidate", "keys_at", "quick", "bar_label", "words_ready", "stroke_keys",
                   "swipe_settings", "swipe_key"}


def platform_problems(cases):
    """each case tagged for a platform beyond Android that is not platform-neutral as written; one platform's own case
    may use its driver's own steps, HarmonyOS's (needs=harmony) with iOS's tests told there too, and a manual one has no
    script to be neutral: its platforms= list it on each"""
    return [f"{c.id}: tagged platforms={','.join(c.platforms)} but not platform-neutral: {', '.join(why)}"
            for c in sorted(cases, key=lambda c: c.id)
            if len(c.platforms) > 1 and not {"manual", "harmony"} & set((c.needs or ":").split(":", 1)[0].split(","))
            and (why := not_neutral(c))]


def neutral_candidates(cases, priority):
    """(priority, id) of each case on Android alone that could be tagged for every platform as written, P0 first"""
    return sorted((priority.get(c.id, "P?"), c.id) for c in cases if c.platforms == ("android",) and not not_neutral(c))


def tally(cases, priority, jvm_line, everywhere=(), ios_found=None, harmony_found=None):
    """(counts, problems) for the README: cases {id: needs}, priority {id: "P0"…}, jvm_line {ids with a
    **JVM** line in their .md}. smoke = still on the device but asserted on the JVM too. A needs=jvm case
    without the .md line, a case missing from the .md, one in the .md with no script (NO_SCRIPT) or one
    whose **JVM** line no @Uat test backs (NO_UAT_TEST) is a problem: the two would tell different stories. So is one
    with iosunit among its kinds that no Swift test's // @Uat in [ios_found] backs (NO_IOS_TEST), wherever it is placed;
    the same for harmonyunit and [harmony_found] (NO_HARMONY_TEST)"""
    n = {k: 0 for k in ("device", *ELSEWHERE, "smoke", "everywhere")}
    prios, problems = {}, []
    for cid, needs in sorted(cases.items()):
        where = place(needs)
        n[where] += 1
        if where == "device" and cid in jvm_line:
            n["smoke"] += 1
        if where in ("device", "debug") and cid in everywhere:
            n["everywhere"] += 1
        if where == "jvm" and cid not in jvm_line:
            problems.append(f"{cid}: needs=jvm but no **JVM** line in its .md")
        if needs == NO_SCRIPT:
            problems.append(f"{cid}: in the .md but no script (register it, needs= where it runs)")
        if needs == NO_UAT_TEST:
            problems.append(f"{cid}: a **JVM** line but no test carries its @Uat (tag one, or a script)")
        if ios_found is not None and "iosunit" in kinds_of(needs) and cid not in ios_found:
            problems.append(f"{cid}: {NO_IOS_TEST} (tag one with // @Uat(\"{cid}\"))")
        if harmony_found is not None and "harmonyunit" in kinds_of(needs) and cid not in harmony_found:
            problems.append(f"{cid}: {NO_HARMONY_TEST} (tag one with // @Uat(\"{cid}\"))")
        if cid not in priority:
            problems.append(f"{cid}: has a script but no case in the .md")
        else:
            prios[priority[cid]] = prios.get(priority[cid], 0) + 1
    n["total"] = len(cases)
    n["prios"] = dict(sorted(prios.items()))
    return n, problems


JVM_NAME_RE = re.compile(r"`(?:[A-Z]\w*\.)*[A-Z]\w*Test\.([^`]+)`")


def test_functions(repo):
    """the names of the functions in every test source set under [repo] (test, androidTest, jvmTest, uatTest …)"""
    out = set()
    for dp, dirs, files in os.walk(repo):
        dirs[:] = [d for d in dirs if d not in ("build", "node_modules", ".git", ".gradle")]
        if not re.search(r"/src/\w*[Tt]est\w*(/|$)", dp):
            continue
        for f in files:
            if f.endswith(".kt"):
                text = open(os.path.join(dp, f), encoding="utf-8").read()
                out.update(m.group(1) or m.group(2) for m in re.finditer(r"fun\s+(?:`([^`\n]+)`|(\w+))\s*\(", text))
    return out


def test_classes(repo):
    """the test classes under [repo], Kotlin's and the other platforms': a file's own name too, as a top-level test's class"""
    out = set()
    for dp, dirs, files in os.walk(repo):
        dirs[:] = [d for d in dirs if d not in ("build", "node_modules", ".git", ".gradle", "target")]
        for f in files:
            if f.endswith((".kt", ".swift", ".ets", ".cpp", ".cc")):
                found = re.findall(r"\b(?:class|TEST|TEST_F)\b[ (]+(\w+)", open(os.path.join(dp, f), encoding="utf-8").read())
                out.update(c for c in [f.rsplit(".", 1)[0], *found] if TEST_CLASS_RE.fullmatch(c))
    return out


RUST_TEST_RE = re.compile(r"#\[test\]\s*(?:(?:#\[[^\]]*\]|//[^\n]*)\s*)*(?:pub(?:\([^)]*\))?\s+)?fn\s+(\w+)")


def rust_tests(repo):
    """the names of every Rust test under [repo], and of the files of tests"""
    out = set()
    for dp, dirs, files in os.walk(os.path.join(repo, "lib")):
        dirs[:] = [d for d in dirs if d not in ("build", "target")]
        for f in files:
            if not f.endswith(".rs"):
                continue
            tests = RUST_TEST_RE.findall(open(os.path.join(dp, f), encoding="utf-8").read())
            out.update(tests)
            if tests:
                out.add(os.path.basename(dp) if f in ("tests.rs", "mod.rs") else f[:-3])
    return out


TEST_CLASS_RE = re.compile(r"[A-Z]\w*Tests?")
# a test named without its class (its dot kept or not), or in Rust: shorter names are the code's own
CAMEL_TEST_RE = re.compile(r"\.?([a-z]+(?:[A-Z][a-z0-9_]*){4,}…?)")
SNAKE_TEST_RE = re.compile(r"(?:\w+::)*([a-z0-9]+(?:_[a-z0-9]+){3,}…?)")
# said to be a Rust test: a name of any length
TOLD_TEST_RE = re.compile(r"(?:\w+::)*([a-z0-9]+(?:_[a-z0-9]+)+…?)")


def jvm_name_problems(lines, functions, rust=frozenset()):
    """the names on the **JVM** lines [lines] {id: line} that are no test: `Class.method` and a long camelCase name
    in [functions], a long snake_case one in [rust]; the line is the only list of a case's tests that is not its @Uat,
    so a test renamed or deleted must show; a name ending in … is a prefix"""
    out = []
    for cid, line in sorted(lines.items()):
        told = set(re.findall(r"Rust `([^`]+)`", line))
        for quoted in re.findall(r"`([^`]+)`", line):
            kotlin = JVM_NAME_RE.fullmatch(f"`{quoted}`")
            camel = CAMEL_TEST_RE.fullmatch(quoted)
            snake = (TOLD_TEST_RE if quoted in told else SNAKE_TEST_RE).fullmatch(quoted)
            if kotlin:
                name, known = kotlin.group(1), functions
                if "." in name and re.match(r"[A-Z]\w*\.", name):
                    name = name.rsplit(".", 1)[-1]   # Outer.Inner.method
            elif camel:
                name, known = camel.group(1), functions
            elif snake:
                name, known = snake.group(1), rust
            else:
                continue
            found = any(f.startswith(name[:-1]) for f in known) if name.endswith("…") else name in known
            if not found:
                out.append(f"{cid}: its **JVM** line names {name}, which is no test")
    return out


def untagged_rust_tests(cases, lines, found, rust):
    """{case id: names} of the tests in [rust] a needs=jvm case's **JVM** line names that carry no @Uat of the case in
    [found]: they pass or fail without the case's record showing it"""
    out = {}
    for cid, line in sorted(lines.items()):
        if place(cases.get(cid)) != "jvm":
            continue
        tagged = {method for cls, method in found.get(cid, []) if cls == "cargo"}
        # told with its module or not
        named = {m.group(1) for m in map(TOLD_TEST_RE.fullmatch, re.findall(r"`([^`]+)`", line)) if m} & set(rust)
        if named - tagged:
            out[cid] = sorted(named - tagged)
    return out


def class_name_problems(texts, classes):
    """the test classes a case's text {file: text} names that are not in [classes]"""
    return [f"{f}:{n}: names {name}, which is no test class"
            for f, text in sorted(texts.items())
            for n, line in enumerate(text.splitlines(), 1)
            for quoted in re.findall(r"`([^`]+)`", line)
            for name in re.findall(rf"\b{TEST_CLASS_RE.pattern}\b", quoted) if name not in classes]


def counts_line(n):
    """the README's sentence of counts"""
    elsewhere = n["total"] - n["device"]
    return (f"现在共 {n['total']} 条（" + "、".join(f"{k} {v}" for k, v in n["prios"].items()) + "）："
            f"模拟器上跑 {n['device']} 条（其中 {n['smoke']} 条在 JVM 上也断言，设备上留作冒烟或照跑；"
            f"算上 debug 包的，{n['everywhere']} 条标了三个平台都跑），"
            f"在别处跑 {elsewhere} 条（" + "、".join(f"{v} {n[k]}" for k, v in ELSEWHERE.items()) + "）。")


# the crates of lib/engine-rs every platform runs (voice: every one with voice typing), dict, which compiles the data all
# of them read, and replay, which feeds recorded keys and touches to the board
SHARED_CRATES = ("backup", "board", "core", "dict", "host", "kernel", "pack", "replay", "scene", "settings", "skin-zip", "voice", "zip")
# the others, the doors to the shared code and what only HarmonyOS and iPhone put over it, and the platforms they are
# under: a test in them never reaches the platform's own code, so it is told apart and shows no platform's part
DOOR_CRATES = {"ffi": ("android",), "ffi-ohos": ("harmony",), "voice-ohos": ("harmony",), "ffi-ios": ("ios",),
              "typist": ("harmony", "ios"), "themes": ("harmony", "ios"), "kept": ("harmony", "ios")}
REPLAY_ROOT = os.path.join(REPO, "lib/ime-eval/src/uatTest")
PLATFORM_NAMES = {"android": "安卓", "harmony": "鸿蒙", "ios": "iPhone"}
ABSENT_FILE = os.path.join(UAT, "platforms.tsv")
# each platform's cases it has the feature for and nothing asserts: only ever fewer, so a new case is tested on all three
UNSHOWN = {"android": 219, "harmony": 1011, "ios": 633}


def crate_problems(root):
    """the crates under [root] with an @Uat test that neither SHARED_CRATES nor DOOR_CRATES places"""
    return [f"lib/engine-rs/{c}: has @Uat tests but is in neither SHARED_CRATES nor DOOR_CRATES (uat.py)"
            for c in sorted(os.listdir(root)) if c not in SHARED_CRATES and c not in DOOR_CRATES and c != "target"
            and os.path.isdir(os.path.join(root, c)) and cargo_uat_tests([os.path.join(root, c)])]


def tests_by_side():
    """{"shared", or a platform: {the ids its tests' @Uat carry}}: shared are the tests of SHARED_CRATES and the engine
    replay (the Rust engine and host on the app's data), a platform's those of its own code, "door" {platform: those of the
    DOOR_CRATES under it}"""
    crates = CARGO_ROOTS[0]
    side = {"shared": set(uat_tests([REPLAY_ROOT])), "android": set(uat_tests([r for r in JVM_ROOTS if r != REPLAY_ROOT])),
            "harmony": set(harmony_uat_tests(HARMONY_UAT_ROOTS)), "ios": set(ios_uat_tests(IOS_UAT_ROOTS))}
    side["shared"] |= set(cargo_uat_tests([os.path.join(crates, c) for c in SHARED_CRATES]))
    side["door"] = {p: set(cargo_uat_tests([os.path.join(crates, c) for c, on in DOOR_CRATES.items() if p in on]))
                    for p in PLATFORMS}
    return side


def read_absent(path, ids):
    """({platform: {id: why}}, problems) from uat/platforms.tsv: a line's platforms, its cases (ids, or a * pattern) and
    why those platforms have no such feature; the first line to name a case gives the why"""
    absent, problems = {p: {} for p in PLATFORMS}, []
    for n, line in enumerate(open(path, encoding="utf-8"), 1):
        line = line.rstrip("\n")
        if not line or line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) != 3 or not parts[2]:
            problems.append(f"platforms.tsv:{n}: not platforms, cases and why, a tab between")
            continue
        platforms, cases, why = parts
        unknown = [p for p in platforms.split(",") if p not in PLATFORMS]
        if unknown:
            problems.append(f"platforms.tsv:{n}: no platform {'、'.join(unknown)}")
            continue
        for pattern in cases.split():
            found = fnmatch.filter(ids, pattern)
            if not found:
                problems.append(f"platforms.tsv:{n}: {pattern} is no case")
            for cid in found:
                for p in platforms.split(","):
                    absent[p].setdefault(cid, why)
    return absent, problems


def scripted_on(c, p):
    """whether case [c]'s script runs on platform [p] and checks it there: not one by hand, nor one its tests assert"""
    kinds = kinds_of(c.needs)
    if p not in c.platforms or {"skip", "block", "manual"} & set(kinds):
        return False
    where = place(c.needs)
    if where == "release":
        return "scripted" in kinds
    return where in {"android": ("device", "voice", "voicefun", "novoice", "debug"), "harmony": ("device", "debug", "harmony"),
                     "ios": ("device", "debug", "ios")}[p]


def parity(cases, priority, marked, absent, side):
    """(what counts tells of the platforms, problems). A case [marked] 共用 is the shared code's whole and must have a test
    there; any other leaves each platform its own part to show: every platform where it says none (platforms= is android
    alone), else those it names, but for the ones in [absent], which lack the feature. Shown: a test of the platform's own
    code carries its @Uat, or its script runs there, or another that covers it; "door": not shown, but a test of the doors to the shared code carries it. "rule": the ones not marked whose rule the shared code's tests assert, the
    platforms' own parts still to show. {"shared": ids, "rule": ids, platform: {"own": ids, "shown": ids, "door": ids,
    "absent": ids}}"""
    out = {"shared": set(), "rule": set(), **{p: {k: set() for k in ("own", "shown", "door", "absent")} for p in PLATFORMS}}
    problems = []
    cases = list(cases)
    ids = {c.id for c in cases}
    covered = {p: {i for c in cases if scripted_on(c, p) for i in getattr(c, "covers", ())} for p in PLATFORMS}
    for c in cases:
        problems += [f"{c.id}: covers {i}, which is no case" for i in getattr(c, "covers", ()) if i not in ids]
        if c.id in marked:
            out["shared"].add(c.id)
            if c.id not in side["shared"]:
                problems.append(f"{c.id}: {SHARED_MARK} but no test of the shared Rust carries its @Uat (SHARED_CRATES, "
                                "or the replay :lib:ime-eval:uatTest)")
            lacking = [p for p in PLATFORMS if c.id in absent[p]]
            if len(lacking) > 1:
                problems.append(f"{c.id}: {SHARED_MARK} but platforms.tsv says {'、'.join(lacking)} have no such feature: "
                                "one platform's alone")
            continue
        if c.id in side["shared"]:
            out["rule"].add(c.id)
        for p in PLATFORMS if c.platforms == ("android",) else c.platforms:
            if c.id in absent[p]:
                out[p]["absent"].add(c.id)
                if len(c.platforms) > 1:
                    problems.append(f"{c.id}: platforms= has {p}, which platforms.tsv says has no such feature")
                continue
            out[p]["own"].add(c.id)
            if c.id in side[p] or c.id in covered[p] or scripted_on(c, p):
                out[p]["shown"].add(c.id)
            elif c.id in side["door"][p]:
                out[p]["door"].add(c.id)
    return out, problems


def unshown_problems(par, most):
    """where more of a platform's own cases go unasserted than [most] ({platform: number}) or, the number out of date, fewer"""
    out = []
    for p in PLATFORMS:
        n = len(par[p]["own"] - par[p]["shown"])
        if n > most[p]:
            out.append(f"{p}: {n} cases have the feature and no test or script of its own that asserts them, {most[p]} at most "
                       f"(UNSHOWN in uat.py). Give each new case a test with its @Uat there, a script with platforms=, or a line "
                       f"in uat/platforms.tsv saying why {p} has no such feature; `uat.py counts --gaps {p}` lists them")
        elif n < most[p]:
            out.append(f"{p}: {n} cases go unasserted now, fewer than the {most[p]} of UNSHOWN in uat.py: write {n} there")
    return out


def parity_lines(par, priority):
    """the README's lines of the platforms' counts, P0 apart"""
    def n(ids):
        return f"{len(ids)}（P0 {sum(priority.get(i) == "P0" for i in ids)}）"
    lines = [f"共用 {n(par["shared"])}：预期全由三个平台都跑的 Rust 代码定，那里有测试断言，每个平台不用再各验一遍。"
             f"规则共用、平台各有一段 {n(par["rule"])}：规则也在那里断言，平台只差自己那一段（点按、输入框、页面），算在下表里。", "",
             "| 平台自己的那部分 | 该有的 | 已断言 | 还缺 | 还缺里只测了接口的 | 没有这个功能 |", "|---|---|---|---|---|---|"]
    for p, name in PLATFORM_NAMES.items():
        own, shown = par[p]["own"], par[p]["shown"]
        lines.append(f"| {name} | {n(own)} | {n(shown)} | {n(own - shown)} | {n(par[p]['door'])} | {n(par[p]['absent'])} |")
    lines += ["", "| 安卓和它都该有的 | 条数 | 安卓已断言 | 它已断言 |", "|---|---|---|---|"]
    for p, name in PLATFORM_NAMES.items():
        if p != "android":
            both = par["android"]["own"] & par[p]["own"]
            lines.append(f"| {name} | {n(both)} | {n(both & par['android']['shown'])} | {n(both & par[p]['shown'])} |")
    return lines


CASES_RE = re.compile(r"\d\d-.*\.md$")
# the line a debug case has in its .md
DEBUG_NOTE = "- **注**：脚本在 debug 包上跑"


def debug_noted():
    """the ids of the cases whose .md has DEBUG_NOTE"""
    out, cur = set(), None
    for f in sorted(os.listdir(UAT)):
        if CASES_RE.match(f):
            for line in open(os.path.join(UAT, f), encoding="utf-8"):
                if m := HEAD_RE.match(line):
                    cur = m.group(1)
                elif line.startswith(DEBUG_NOTE):
                    out.add(cur)
    return out


def debug_problems(cases, noted):
    """where a script and its page tell the build otherwise, and a case for the release build that needs the debug one"""
    marked = {c.id for c in cases if place(c.needs) == "debug"}
    return [f"{i}: needs=debug but its .md has no line 「{DEBUG_NOTE}…」" for i in sorted(marked - noted, key=by_id)] + \
        [f"{i}: its .md has the line 「{DEBUG_NOTE}…」 but its script runs on a release build too" for i in sorted(noted - marked, key=by_id)] + \
        [f"{c.id}: needs={c.needs.split(':', 1)[0]} runs on the release build, which cannot do what it does: {'，'.join(found)}"
         for c in cases if {"release", "scripted"} <= set(kinds_of(c.needs)) and (found := debug_door(c.fn))]


def shared_marked():
    """the ids whose heading in a uat/*.md carries SHARED_MARK"""
    out = set()
    for f in sorted(os.listdir(UAT)):
        if CASES_RE.match(f):
            for line in open(os.path.join(UAT, f), encoding="utf-8"):
                m = HEAD_RE.match(line)
                if m and m.group(3):
                    out.add(m.group(1))
                elif line.startswith("### ") and SHARED_MARK in line:
                    raise ValueError(f"{f}: {SHARED_MARK} goes right after the priority: {line.strip()}")
    return out


def platforms_now():
    """(parity's counts, the absent, the problems) of the scripts, uat/*.md and tests as they stand"""
    priority, _ = md_index()
    absent, problems = read_absent(ABSENT_FILE, list(CASES))
    par, more = parity(CASES.values(), priority, shared_marked(), absent, tests_by_side())
    return par, absent, problems + more + crate_problems(CARGO_ROOTS[0])


def md_index():
    """({id: "P0"…}, {id: its **JVM** lines}) of every uat/*.md"""
    priority, lines = {}, {}
    for f in sorted(os.listdir(UAT)):
        if not CASES_RE.match(f):
            continue
        cur = None
        for line in open(os.path.join(UAT, f), encoding="utf-8"):
            m = re.match(r"### (\S+) \[(P\d)\]", line)
            if m:
                cur = m.group(1)
                priority[cur] = m.group(2)
            elif cur and jvm_line(line):
                lines[cur] = lines.get(cur, "") + line
    return priority, lines


def cmd_counts(a):
    """the README's counts from the scripts' needs= and platforms= and the .md files' **JVM** lines; 1 when the README
    says otherwise"""
    load_scripts()
    priority, lines = md_index()
    everywhere = {c.id for c in CASES.values() if set(c.platforms) == set(PLATFORMS)}
    n, problems = tally({c.id: c.needs for c in CASES.values()}, priority, set(lines), everywhere,
                        ios_uat_tests(IOS_UAT_ROOTS), harmony_uat_tests(HARMONY_UAT_ROOTS))
    cases, found, rust = {c.id: c.needs for c in CASES.values()}, all_uat_tests(), rust_tests(REPO)
    problems += jvm_name_problems(lines, test_functions(REPO), rust)
    problems += needs_problems(cases, found)
    texts = {f: open(os.path.join(UAT, f), encoding="utf-8").read() for f in os.listdir(UAT) if CASES_RE.match(f)}
    problems += class_name_problems(texts, test_classes(REPO))
    problems += platform_problems(CASES.values())
    problems += debug_problems(CASES.values(), debug_noted())
    par, _, more = platforms_now()
    problems += more + unshown_problems(par, UNSHOWN)
    if a.gaps:
        for cid in sorted(par[a.gaps]["own"] - par[a.gaps]["shown"], key=lambda i: (priority.get(i, ""), by_id(i))):
            print(priority.get(cid), cid, CASES[cid].title + ("（只测了接口）" if cid in par[a.gaps]["door"] else ""))
        return 0
    line = counts_line(n)
    told = parity_lines(par, priority)
    print("\n".join([line, "", *told]))
    untagged = untagged_rust_tests(cases, lines, found, rust)
    print(f"note: {sum(map(len, untagged.values()))} Rust tests named by jvm cases without the case's // @Uat, so uat.py jvm "
          f"does not read them: {'、'.join(untagged)}")
    for p in problems:
        print("problem:", p)
    readme = open(os.path.join(UAT, "README.md"), encoding="utf-8").read()
    if "\n".join([line, "", *told]) not in readme:
        print("README.md says otherwise: put the lines above in place of its 现在共 … line and the two tables under it")
        return 1
    return 1 if problems else 0


def cmd_platforms(a):
    """the cases on Android alone that could be tagged platforms=android,ios,harmony as written"""
    load_scripts()
    found = neutral_candidates(CASES.values(), md_index()[0])
    for prio, cid in found:
        print(prio, cid)
    print(f"{len(found)} more could run on every platform")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    rel = sub.add_parser("release", help="a release's device run: the release APK's cases, then the debug APK's, in one record")
    rel.add_argument("--areas")
    rel.add_argument("--ids")
    rel.add_argument("--devices", default="auto")
    r = sub.add_parser("run")
    r.add_argument("--record", help=argparse.SUPPRESS)   # the record's name, for cmd_release
    r.add_argument("--areas")
    r.add_argument("--ids")
    r.add_argument("--devices", default=",".join(PORTS))
    r.add_argument("--platform", choices=("android", "ios", "harmony"), default="android",
                   help="ios: the cases tagged for it on the simulator --sim (ios/tools/build.sh first); harmony: "
                        "on the device --hdc (the app installed first: harmony/tools/build-hap.sh)")
    r.add_argument("--hdc", help="HarmonyOS: the device's serial (default hdc's first)")
    r.add_argument("--haps", nargs="?", const=HARMONY_HAPS,
                   help="HarmonyOS: install the packages of uat/tools/harmony-haps.sh and run each case on the one it wants "
                        "(default directory dev/uat-out/harmony-haps)")
    r.add_argument("--real-device", action="store_true",
                   help="HarmonyOS: run on a device that is not an emulator (each case clears the app's data)")
    r.add_argument("--sim", default="youmo-ios-uat", help="the iOS simulator's name (a clone of its own)")
    r.add_argument("--pack", help="the text pack the iOS app imports (default: app/build/packs' newest)")
    r.add_argument("--keep", action="store_true", help="iOS: the simulator left booted")
    r_voice = r.add_mutually_exclusive_group()
    r_voice.add_argument("--no-voice", action="store_true", help="the voice pack not imported: the voice cases elsewhere")
    r_voice.add_argument("--voice-fun", action="store_true",
                         help="the enhanced voice pack imported instead: the voicefun: cases and the voice,either: ones run, "
                              "the other voice: cases elsewhere")
    pk = sub.add_parser("packs")
    pk.add_argument("--port", default=PORTS[1])
    pk_voice = pk.add_mutually_exclusive_group()
    pk_voice.add_argument("--no-voice", action="store_true")
    pk_voice.add_argument("--voice-fun", action="store_true", help="the enhanced voice pack in place of the basic one")
    l = sub.add_parser("list")
    l.add_argument("--areas")
    for n in ("up", "down"):
        sub.add_parser(n).add_argument("--port", default=PORTS[1])
    sub.choices["up"].add_argument("--count", help="N or auto: that many on free ports (auto: as many as memory allows)")
    sub.add_parser("emu-up")
    sub.add_parser("emu-down")
    m = sub.add_parser("mark")
    m.add_argument("run")
    m.add_argument("id")
    m.add_argument("state", choices=["通过", "失败", "阻塞", "跳过"])
    m.add_argument("note", nargs="?", default="")
    f = sub.add_parser("flakes")
    f.add_argument("runs", nargs="*")
    j = sub.add_parser("jvm")
    j.add_argument("--results", default="app/build/test-results/testDebugUnitTest,app/build/test-results/testDebugUnitTestAt29,"
                                         "lib/ime-core/build/test-results/test,lib/engine-binding/build/test-results/test,"
                                         "lib/ime-eval/build/test-results/uatTest,lib/keyboard-scene/build/test-results/jvmTest")
    j.add_argument("--cargo-log", default=CARGO_LOG, help="the output of lib/engine-rs's cargo test, kept there")
    hu = sub.add_parser("harmony-unit", help="the cases the HarmonyOS harness asserts by // @Uat, from harness.sh's results")
    hu.add_argument("results", nargs="?", default=HARMONY_RESULTS)
    iu = sub.add_parser("ios-unit", help="the cases iOS's tests assert by // @Uat, from sim-test.sh's xcresult")
    iu.add_argument("xcresult", nargs="+")
    ct = sub.add_parser("counts")
    ct.add_argument("--gaps", choices=tuple(PLATFORMS), help="list the cases whose own part on that platform nothing asserts")
    sub.add_parser("platforms")
    mx = sub.add_parser("matrix", help="case × platform from each platform's run (uat/runs/<name>.md)")
    mx.add_argument("runs", nargs="*", help="run names under dev/uat-out or run dirs; none: the newest of each platform")
    mx.add_argument("--name", help="the record's name (default <day>-matrix-<git describe>)")
    a = ap.parse_args()
    if a.cmd in ("run", "release"):
        end_on_signals()
    if a.cmd == "run":
        cmd_run(a)
    elif a.cmd == "release":
        cmd_release(a)
    elif a.cmd == "list":
        load_scripts()   # all: mark_debug's
        areas = a.areas.split(",") if a.areas else None
        for c in sorted((c for c in CASES.values() if not areas or c.area in areas), key=lambda c: (c.group, c.order(), c.id)):
            print(c.group, c.id, {0: "read", 1: "learn-clean", 2: "learn", 3: "mutate"}[c.order()],
                  "visual" if c.visual else "", c.needs or "")
    elif a.cmd == "packs":
        d = Device(emu_port(a.port))
        install(d, not a.no_voice, voice_fun=a.voice_fun)
        print(packs_state(d))
    elif a.cmd == "up" and a.count:
        print("up: " + ",".join(up_many(auto_ports(a.count))))
    elif a.cmd == "up":
        up(a.port)
    elif a.cmd == "down":
        down(a.port)
    elif a.cmd == "emu-up":
        up(PORTS[0])
    elif a.cmd == "emu-down":
        down(PORTS[0])
    elif a.cmd == "mark":
        mark(a.run, a.id, a.state, a.note)
    elif a.cmd == "flakes":
        flakes(a.runs)
    elif a.cmd == "jvm":
        sys.exit(cmd_jvm(a))
    elif a.cmd == "harmony-unit":
        sys.exit(cmd_harmony_unit(a))
    elif a.cmd == "ios-unit":
        sys.exit(cmd_ios_unit(a))
    elif a.cmd == "counts":
        sys.exit(cmd_counts(a))
    elif a.cmd == "platforms":
        cmd_platforms(a)
    elif a.cmd == "matrix":
        cmd_matrix(a)


sys.modules.setdefault("uat", sys.modules[__name__])

if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        sys.exit("stopped")

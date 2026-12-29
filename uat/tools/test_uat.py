"""uat.py's record keeping, without a device: python3 -m unittest test_uat (in uat/tools)"""
import contextlib
import importlib.util
import inspect
import io
import json
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from types import SimpleNamespace
from unittest import mock

import uat


class AttemptsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.old_out = uat.OUT
        uat.OUT = self.tmp.name

    def tearDown(self):
        uat.OUT = self.old_out
        self.tmp.cleanup()

    def case(self, cid):
        return SimpleNamespace(id=cid, group="G")

    def test_rerun_keeps_first_failure(self):
        run = uat.Run("r", ["T9-02", "TBL-12c"])
        with contextlib.redirect_stdout(io.StringIO()):
            run.started("5556", "TBL-12c")
            run.started("5557", "T9-02")
            run.record(self.case("T9-02"), "失败", "第一个是「你」", "5557", 3)
            run.record(self.case("TBL-12c"), "通过", "", "5556", 130)
        self.assertEqual(run.results["T9-02"][4][0]["beside"], ["TBL-12c"])
        run = uat.Run("r", ["T9-02"])   # the rerun
        self.assertNotIn("T9-02", run.results)
        with contextlib.redirect_stdout(io.StringIO()):
            run.started("5557", "T9-02")
            run.record(self.case("T9-02"), "通过", "", "5557", 2)
        saved = uat.read_json(os.path.join(uat.OUT, "r", "results.json"))
        att = saved["T9-02"][4]
        self.assertEqual([a["state"] for a in att], ["失败", "通过"])
        self.assertEqual(saved["T9-02"][0], "通过")   # the gate still reads the latest
        self.assertEqual(uat.result_cell(saved["T9-02"]), "通过（第 2 次；第 1 次 失败：第一个是「你」）")
        self.assertEqual(uat.result_cell(saved["TBL-12c"]), "通过")
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            uat.flakes([])
        self.assertIn("r T9-02: 通过 on attempt 2", out.getvalue())
        self.assertIn("TBL-12c 130s", out.getvalue())

    def test_old_results_without_attempts(self):
        os.makedirs(os.path.join(uat.OUT, "o"))
        with open(os.path.join(uat.OUT, "o", "results.json"), "w", encoding="utf-8") as f:
            json.dump({"EN-04": ["阻塞", "超时", "5557", 9.0]}, f)
        self.assertEqual(uat.table(uat.read_json(os.path.join(uat.OUT, "o", "results.json")))[2],
                         "| EN-04 | 阻塞 | 超时 |")
        run = uat.Run("o", ["EN-04"])
        with contextlib.redirect_stdout(io.StringIO()):
            run.record(self.case("EN-04"), "通过", "", "5557", 1)
        self.assertEqual([a["state"] for a in run.results["EN-04"][4]], ["阻塞", "通过"])

    def test_beside_one_started_in_the_same_clock_tick(self):
        # time.time() the same for both calls (its resolution): the one still running there is beside
        run = uat.Run("t", ["T9-02", "TBL-12c"])
        with mock.patch.object(uat.time, "time", lambda: 1000.0), contextlib.redirect_stdout(io.StringIO()):
            run.started("5556", "TBL-12c")
            run.record(self.case("T9-02"), "失败", "x", "5557", 3)
        self.assertEqual(run.results["T9-02"][4][0]["beside"], ["TBL-12c"])

    def test_no_overlap_not_beside(self):
        run = uat.Run("n", ["A-1", "B-1"])
        with contextlib.redirect_stdout(io.StringIO()):
            run.record(self.case("B-1"), "通过", "", "5556", 1)
            time.sleep(0.05)
            run.started("5557", "A-1")
            run.record(self.case("A-1"), "通过", "", "5557", 0.01)
        self.assertEqual(run.results["A-1"][4][0]["beside"], [])

    def test_a_rerun_stopped_half_way_keeps_the_old_results_it_did_not_reach(self):
        run = uat.Run("h", ["A-1", "B-1"])
        with contextlib.redirect_stdout(io.StringIO()):
            run.record(self.case("A-1"), "失败", "x", "5556", 1)
            run.record(self.case("B-1"), "失败", "y", "5556", 1)
        run = uat.Run("h", ["A-1", "B-1"])   # the rerun, stopped after A-1
        with contextlib.redirect_stdout(io.StringIO()):
            run.record(self.case("A-1"), "通过", "", "5556", 1)
        saved = uat.read_json(os.path.join(uat.OUT, "h", "results.json"))
        self.assertEqual([a["state"] for a in saved["A-1"][4]], ["失败", "通过"])
        self.assertEqual(saved["B-1"][0], "失败")
        self.assertEqual([a["state"] for a in saved["B-1"][4]], ["失败"])

    def test_mark_changes_the_last_attempt_too(self):
        run = uat.Run("m", ["A-1"])
        with contextlib.redirect_stdout(io.StringIO()):
            run.record(self.case("A-1"), "待看图", "", "5556", 1)
        os.makedirs(os.path.join(self.tmp.name, "runs"))
        old_uat = uat.UAT
        uat.UAT = self.tmp.name
        try:
            with open(os.path.join(self.tmp.name, "runs", "m.md"), "w", encoding="utf-8") as f:
                f.write("# m\n\n- 跑法：x 共 1 条：待看图 1\n\n| 编号 | 结果 | 看到的 |\n")
            with contextlib.redirect_stdout(io.StringIO()):
                uat.mark("m", "A-1", "失败", "错位")
        finally:
            uat.UAT = old_uat
        saved = uat.read_json(os.path.join(uat.OUT, "m", "results.json"))
        self.assertEqual(("失败", "看图：错位"), (saved["A-1"][4][-1]["state"], saved["A-1"][4][-1]["seen"]))

    def test_mark_prefixes_a_note_once(self):
        os.makedirs(os.path.join(self.tmp.name, "runs"))
        old_uat = uat.UAT
        uat.UAT = self.tmp.name
        try:
            # a plain note gets the prefix; one that has it (a note copied from the picture check) not twice
            for i, (note, seen) in enumerate((("错位", "x；看图：错位"), ("看图：错位", "x；看图：错位"))):
                with self.subTest(note):
                    name = f"m{i}"
                    run = uat.Run(name, ["A-1"])
                    with contextlib.redirect_stdout(io.StringIO()):
                        run.record(self.case("A-1"), "待看图", "x", "5556", 1)
                    with open(os.path.join(self.tmp.name, "runs", f"{name}.md"), "w", encoding="utf-8") as f:
                        f.write(f"# {name}\n\n- 跑法：x 共 1 条：待看图 1\n\n| 编号 | 结果 | 看到的 |\n")
                    with contextlib.redirect_stdout(io.StringIO()):
                        uat.mark(name, "A-1", "通过", note)
                    saved = uat.read_json(os.path.join(uat.OUT, name, "results.json"))
                    self.assertEqual(seen, saved["A-1"][1])
        finally:
            uat.UAT = old_uat

    def test_a_short_old_result_keeps_its_fields_in_place(self):
        self.assertEqual({"at": "", "dev": "5557", "state": "阻塞", "seen": "超时", "secs": 0, "beside": []},
                         uat.attempts_of(["阻塞", "超时", "5557"])[0])


class ScreenTest(unittest.TestCase):
    def test_keyboard_found_in_both_dumps(self):
        for t in ("2", "TYPE_INPUT_METHOD"):   # Dumper's, uiautomator dump --windows'
            x = (f'<hierarchy><window type="1"><node text="app" bounds="[0,0][1,1]"/></window>'
                 f'<window type="{t}"><node text="键" package="{uat.PKG}" bounds="[0,0][1,1]"/></window></hierarchy>')
            s = uat.Screen(x)
            self.assertEqual([n.text for n in s.ime() if n.text], ["键"], t)

    def test_the_keys_found_alike_on_the_views_and_the_canvas(self):
        # the old drawing: a view a key; the canvas: a node a key, its corner and id Dumper's alt and key
        def keys(nodes):
            x = (f'<hierarchy><window type="2"><node resource-id="{uat.PKG}:id/keyboard_view" package="{uat.PKG}" '
                 f'bounds="[0,0][300,100]">{nodes}</node></window></hierarchy>')
            d = uat.Device("5556")
            d._keys = None
            d.need_keyboard = lambda: uat.Screen(x).find(rid="keyboard_view", where="ime")
            return d.keys()
        views = ('<node clickable="true" bounds="[0,0][100,50]"><node text="1" bounds="[60,0][100,20]"/>'
                 '<node text="q" bounds="[30,10][70,40]"/></node>'
                 '<node clickable="true" resource-id="x:id/button_space" content-desc="空格，拼音" bounds="[0,50][200,100]">'
                 '<node text="拼音" bounds="[80,60][120,90]"/></node>'
                 '<node clickable="true" resource-id="x:id/button_backspace" content-desc="退格" bounds="[200,50][300,100]"/>')
        canvas = ('<node class="android.widget.FrameLayout" bounds="[0,0][300,100]">'
                  '<node clickable="true" text="q" key="q" alt="1" bounds="[0,0][100,50]"/>'
                  '<node clickable="true" text="拼音" key="space" resource-id="x:id/button_space" content-desc="空格，拼音" bounds="[0,50][200,100]"/>'
                  '<node clickable="true" key="backspace" resource-id="x:id/button_backspace" content-desc="退格" bounds="[200,50][300,100]"/></node>')
        old, new = keys(views), keys(canvas)
        for k in ("q", "1", "space", "bksp"):
            self.assertEqual(old[k], new[k], k)
        # and by the scene's id
        self.assertEqual(new["bksp"], new["backspace"])
        # an id is an alias only where no label or corner took it, whichever node came first
        first = '<node clickable="true" text="①" key="1" bounds="[0,0][10,10]"/>'
        clash = keys(canvas.replace('<node clickable="true" text="q"', first + '<node clickable="true" text="q"'))
        self.assertEqual(new["1"], clash["1"])
        self.assertEqual(new["q"], clash["q"])

    def test_the_way_back_is_tapped_by_its_id_until_the_letters_are_up(self):
        # what a case leaves up, as Dumper writes the canvas
        def screen(*keys):
            nodes = "".join(f'<node clickable="true" package="{uat.PKG}" text="{t}" key="{k}" resource-id="{r}" '
                            f'bounds="[{i * 10},0][{i * 10 + 10},10]"/>' for i, (t, k, r) in enumerate(keys))
            return uat.Screen(f'<hierarchy><window type="2">{nodes}</window></hierarchy>')
        letters = screen(("ABC", "2", ""), ("", "language", f"{uat.PKG}:id/button_lang"))
        pad = screen(("符", "symbols", ""), ("返回", "back", ""))
        panel = screen(("返回", "back", ""), ("123", "numbers", ""))
        # four reads of the same screen, each its own object: the one returned is the one read after the third tap
        stuck = [screen(("返回", "back", "")) for _ in range(4)]
        for name, shown, taps in (("the letters: nothing tapped, not their ABC", [letters], 0),
                                  ("a number pad", [pad, letters], 1),
                                  ("the symbol panel over a number pad", [panel, pad, letters], 2),
                                  ("a way back that does not go: three taps, then left", stuck, 3)):
            with self.subTest(name):
                d = uat.Device("5556")
                tapped, screens = [], iter(shown[1:])
                d.tap = lambda xy, after=None: tapped.append(xy)
                d.screen = lambda: next(screens)
                last = d.to_letters(shown[0])
                self.assertEqual(taps, len(tapped))
                self.assertIs(shown[taps], last)

    def test_the_pickers_roots_drawer_is_found_by_its_name_or_blocks(self):
        # the ☰ tapped where it is, again where the picker sliding in has brought it, 下载 as it is; neither on
        # screen blocks, no blind tap
        def screen(desc, text="", x=10):
            node = f'<node package="com.android.documentsui" content-desc="{desc}" bounds="[{x},300][{x + 100},400]"/>' if desc else ""
            if text:
                node += f'<node package="com.google.android.documentsui" text="{text}" bounds="[0,500][400,600]"/>'
            return uat.Screen(f'<hierarchy><window type="1">{node}</window></hierarchy>')
        d = uat.Device("5556")
        tapped, texts = [], []
        d.tap = lambda xy, after=None: tapped.append(xy)
        d.tap_text = lambda t, **kw: texts.append(t)
        after = iter([screen("显示根目录"), screen("显示根目录", "下载")])
        d.screen = lambda: next(after)
        uat.to_downloads(d, screen("显示根目录", x=500))
        self.assertEqual([(550, 350), (60, 350)], tapped)
        self.assertEqual(["下载"], texts)
        tapped.clear()
        texts.clear()
        uat.to_downloads(d, screen(None, "下载"))
        self.assertEqual([(200, 550)], tapped)
        self.assertEqual([], texts)
        tapped.clear()
        with self.assertRaises(uat.Blocked):
            uat.to_downloads(d, screen(None))
        self.assertEqual([], tapped)

    def test_choose_taps_its_row_once_the_undo_bar_is_gone(self):
        def screen(rid, text):
            return uat.Screen(f'<hierarchy><window type="1"><node package="{uat.PKG}" resource-id="{uat.PKG}:id/{rid}" '
                              f'text="{text}" bounds="[0,0][10,10]"/></window></hierarchy>')
        bar, page, dialog = screen("snackbar_text", "已修改"), screen("title", "上滑"), screen("alertTitle", "左下")
        d = uat.Device("5556")
        shown, tapped_on = [bar, bar, page], []
        d.screen = lambda: shown.pop(0) if len(shown) > 1 else shown[0]
        d.tap = lambda xy, after=None: shown.__setitem__(slice(None), [page])

        def tap_text(title, **kw):
            tapped_on.append(list(shown))
            shown[:] = [dialog]
        d.tap_text = tap_text
        uat.choose(d, "上滑图标位置", "左下")
        self.assertEqual([[page]], tapped_on)

    def test_the_prefs_file_keeps_the_other_settings_and_escapes_what_it_writes(self):
        old = ("<?xml version='1.0' encoding='utf-8' standalone='yes' ?>\n<map>\n"
               '    <string name="note">a &amp; b\n\nc &lt;d&gt;</string>\n'
               '    <boolean name="guide_pending" value="true" />\n'
               '    <set name="kept"><string>x</string></set>\n</map>\n')
        root = uat.ET.fromstring(uat.prefs_xml(old, {"guide_pending": False, "intro_seen": 'a&b<"c>'}))
        self.assertEqual("a & b\n\nc <d>", root.find("string[@name='note']").text)
        self.assertEqual(["x"], [e.text for e in root.find("set[@name='kept']")])
        self.assertEqual(["false"], [e.get("value") for e in root.findall("boolean[@name='guide_pending']")])
        self.assertEqual('a&b<"c>', root.find("string[@name='intro_seen']").text)
        self.assertEqual("1", uat.ET.fromstring(uat.prefs_xml("", {"k": "1"})).find("string[@name='k']").text)
        # an int setting (putInt's) as an <int>, which getInt reads; a string there would throw in the app
        counted = uat.ET.fromstring(uat.prefs_xml('<map><int name="n" value="3" /></map>', {"n": 0}))
        self.assertEqual(["0"], [e.get("value") for e in counted.findall("int[@name='n']")])
        with self.assertRaises(uat.Blocked):
            uat.prefs_xml("<map><string name=", {"k": "1"})

    def test_a_cleared_release_build_skips_the_guide_from_its_first_page_or_finds_the_home(self):
        welcome = uat.Screen(f'<hierarchy><window type="1"><node package="{uat.PKG}" text="跳过引导" '
                             f'bounds="[0,900][200,1000]"/></window></hierarchy>')
        home = uat.Screen(f'<hierarchy><window type="1"><node package="{uat.PKG}" resource-id="{uat.PKG}:id/toolbar" '
                          f'bounds="[0,0][1080,150]"><node package="{uat.PKG}" text="幽默输入法" bounds="[0,0][300,150]"/></node>'
                          f'<node package="{uat.PKG}" content-desc="搜索设置" bounds="[900,0][1000,150]"/></window></hierarchy>')
        for name, shown, taps in (("the guide's welcome", welcome, [(100, 950)]), ("the settings home", home, [])):
            with self.subTest(name):
                d = uat.Device("5556")
                tapped = []
                d.sh = lambda cmd, **kw: ""
                d.screen = lambda: shown
                d.tap = lambda xy, after=None: tapped.append(xy)
                uat.skip_guide(d)
                self.assertEqual(taps, tapped)

    def test_the_input_methods_touchable_region_is_read_from_dumpsys_input(self):
        # InputDispatcher's window line as redroid 14 printed it
        d = uat.Device("5556")
        for dump, want in (
                ("  3: name='Window{1 u0 InputMethod}', frame=[0,1203][1080,2340], touchableRegion="
                 "[0,1370][100,1436]|[0,1436][1080,2340], ownerPid=1, ownerUid=2\n",
                 [(0, 1370, 100, 1436), (0, 1436, 1080, 2340)]),
                ("  3: name='Window{1 u0 InputMethod}', touchableRegion=<empty>, ownerPid=1\n", []),
                # InputMethodManager's own lines never count, nor a window without the input method
                ("  InputMethodManager touchableRegion=[0,0][1,1]\n  1: name='Window{2 u0 com.app}', "
                 "touchableRegion=[0,0][1080,2340], ownerPid=3\n", [])):
            d.sh = lambda cmd, dump=dump: dump
            self.assertEqual(want, d.ime_touchable_region(), dump)

    def test_the_usb_keyboard_is_asked_of_the_device_once_then_known_from_plugging_it(self):
        d = uat.Device("5556")
        asked = []
        d.sh = lambda cmd: asked.append(cmd) or ""
        with mock.patch.object(uat.subprocess, "run", lambda *a, **k: SimpleNamespace(returncode=0, stdout="")):
            self.assertFalse(d.kb_plugged())
            self.assertFalse(d.kb_plugged())
            d.kb("up")
            self.assertTrue(d.kb_plugged())
            d.kb("type", "a")
            self.assertTrue(d.kb_plugged())
            d.kb("down")
            self.assertFalse(d.kb_plugged())
        self.assertEqual(1, len(asked), asked)


class TestbedStateTest(unittest.TestCase):
    @staticmethod
    def row(batch):
        return "Row: 0 json=" + json.dumps([{"name": "a", "text": "你好", "batch": batch}]) + "\n"

    def adb(self, outputs):
        """a stand-in adb answering the queries with outputs in turn: (stdout, stderr)"""
        calls = []

        def run(cmd, **kw):
            calls.append(cmd)
            out, err = outputs[min(len(calls), len(outputs)) - 1]
            return SimpleNamespace(returncode=0, stdout=out, stderr=err)
        return calls, mock.patch.object(uat.subprocess, "run", run)

    def test_read_again_while_a_field_is_mid_batch_edit(self):
        calls, patch = self.adb([(self.row(1), ""), (self.row(2), ""), (self.row(0), "")])
        with patch, mock.patch.object(uat.time, "sleep", lambda s: None):
            state = uat.Device("5556").testbed_state()
        self.assertEqual(3, len(calls))
        self.assertEqual("你好", state["a"]["text"])

    def test_blocked_when_the_batch_never_ends(self):
        calls, patch = self.adb([(self.row(1), "")])
        with patch, mock.patch.object(uat.time, "sleep", lambda s: None), self.assertRaises(uat.Blocked):
            uat.Device("5556").testbed_state()
        self.assertEqual(uat.TESTBED_READS, len(calls))

    def test_blocked_names_adbs_error(self):
        _, patch = self.adb([("", "Error: no provider org.fcitx.fcitx5.android.testbed.state")])
        with patch, self.assertRaises(uat.Blocked) as e:
            uat.Device("5556").testbed_state()
        self.assertIn("no provider", str(e.exception))


def case(cid, needs=None, heavy=False):
    return uat.Case(fn=None, id=cid, base="B0", page="text", mutates=False, clean=False, visual=False,
                    needs=needs, heavy=heavy)


class DevicesTest(unittest.TestCase):
    def test_ports_are_even_and_skip_taken_pairs(self):
        self.assertEqual(uat.free_ports(set(), 3), ["5554", "5556", "5558"])
        self.assertEqual(uat.free_ports({5558}, 3), ["5554", "5556", "5560"])
        self.assertEqual(uat.free_ports({5555}, 1), ["5556"])   # adb's half of 5554 taken
        self.assertEqual(len(uat.free_ports(set(), 99)), 16)    # 5554-5584

    def test_each_port_has_its_own_page_server(self):
        got = [uat.http_port(p) for p in uat.free_ports(set(), 16)]
        self.assertEqual(got, list(range(8800, 8816)))

    def test_count_from_memory(self):
        G = uat.GB
        self.assertEqual(uat.device_count(20 * G, 0, budget=3 * G), 6)      # (20-2)/3
        self.assertEqual(uat.device_count(20 * G, 1, budget=3 * G), 3)      # (20-2-7)/3
        self.assertEqual(uat.device_count(20 * G, 0, budget=3 * G, cap=3), 3)
        self.assertEqual(uat.device_count(4 * G, 2, budget=3 * G), 1)       # never under 1
        self.assertEqual(uat.device_count(99 * G, 0, budget=3 * G, ports=2), 2)


class FixturesTest(unittest.TestCase):
    """reset and open_page outside run (up, packs, by hand): the page's server and reverse made then"""

    class Dev:
        def __init__(self, reversed_=""):
            self.port, self.calls, self.reversed = "5556", [], reversed_

        def adb(self, *args, check=False):
            self.calls.append(args)
            return self.reversed if args == ("reverse", "--list") else ""

    def setUp(self):
        self._port, self._server, self._running = uat.HTTP_PORT, uat.start_server, uat._fixtures_server
        uat.HTTP_PORT = None
        uat._fixtures_checked.clear()
        self.started = []
        uat.start_server = lambda: self.started.append(uat.HTTP_PORT) or mock.Mock()
        self._atexit = mock.patch("atexit.register")
        self._atexit.start()

    def tearDown(self):
        self._atexit.stop()
        uat.HTTP_PORT, uat.start_server, uat._fixtures_server = self._port, self._server, self._running
        uat._fixtures_checked.clear()

    def test_nothing_serving_starts_the_server_and_reverses_the_port(self):
        d = self.Dev()
        with mock.patch("socket.socket") as sock:
            sock.return_value.connect_ex.return_value = 1   # refused
            uat.ensure_fixtures(d)
        self.assertEqual(self.started, [8801])
        self.assertIn(("reverse", "tcp:8000", "tcp:8801"), d.calls)

    def test_already_served_and_reversed_nothing_again(self):
        d = self.Dev("emulator-5556 tcp:8000 tcp:8801\n")
        with mock.patch("socket.socket") as sock, \
                mock.patch.object(uat, "serves_our_fixtures", return_value=True):
            sock.return_value.connect_ex.return_value = 0
            uat.ensure_fixtures(d)
        self.assertEqual(self.started, [])
        self.assertEqual(d.calls, [("reverse", "--list")])

    def test_checked_once_a_device_then_nothing_again(self):
        """open_page comes here on every reset: the server and the reverse are asked once"""
        d = self.Dev("emulator-5556 tcp:8000 tcp:8801\n")
        with mock.patch("socket.socket") as sock, \
                mock.patch.object(uat, "serves_our_fixtures", return_value=True) as ours:
            sock.return_value.connect_ex.return_value = 0
            uat.ensure_fixtures(d)
            uat.ensure_fixtures(d)
        self.assertEqual(1, ours.call_count)
        self.assertEqual(d.calls, [("reverse", "--list")])

    def test_someone_elses_server_inside_a_case_blocks_it(self):
        """a SystemExit in a device's thread ended it unrecorded: inside a case it is Blocked"""
        d = self.Dev()
        d.case = object()
        with mock.patch("socket.socket") as sock, \
                mock.patch.object(uat, "serves_our_fixtures", return_value=False):
            sock.return_value.connect_ex.return_value = 0
            with self.assertRaises(uat.Blocked):
                uat.ensure_fixtures(d)

    def test_someone_elses_server_on_the_port_stops_with_why(self):
        d = self.Dev()
        with mock.patch("socket.socket") as sock, \
                mock.patch.object(uat, "serves_our_fixtures", return_value=False):
            sock.return_value.connect_ex.return_value = 0
            with self.assertRaises(SystemExit) as e:
                uat.ensure_fixtures(d)
        self.assertIn("8801", str(e.exception.code))
        self.assertEqual(self.started, [])
        self.assertEqual(d.calls, [])

    def test_our_page_is_told_from_another(self):
        import http.server
        import threading
        served = {"body": b""}

        class H(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                self.send_response(200)
                self.end_headers()
                self.wfile.write(served["body"])

            def log_message(self, *a):
                pass

        srv = http.server.HTTPServer(("127.0.0.1", 0), H)
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            uat.HTTP_PORT = srv.server_address[1]
            served["body"] = b"<html>another</html>"
            self.assertFalse(uat.serves_our_fixtures())
            with open(os.path.join(uat.FIXTURES, "fields.html"), "rb") as f:
                served["body"] = f.read()
            self.assertTrue(uat.serves_our_fixtures())
        finally:
            srv.shutdown()
            srv.server_close()


class HeavyTest(unittest.TestCase):
    def case(self, cid, heavy=False):
        return case(cid, heavy=heavy)

    def test_heavy_cases_run_last_and_alone(self):
        sch = uat.Scheduler([self.case("A-1"), self.case("H-1", True), self.case("H-2", True)], None, ["a", "b"])
        g, _ = sch.next_group("a")
        self.assertEqual([c.id for c in g], ["A-1"])
        sch.take(g)
        got = []
        # b asks while a still runs A-1: it must wait for a, then take a heavy case on its own
        t = threading.Thread(target=lambda: got.append(sch.next_group("b")[0]))
        t.start()
        time.sleep(0.2)
        self.assertEqual(got, [])
        h, _ = sch.next_group("a")   # a done with A-1: the first heavy case is a's, b still waits
        self.assertEqual([c.id for c in h], ["H-1"])
        time.sleep(0.2)
        self.assertEqual(got, [])
        sch.done("a")   # a stops (device_loop's finally): b may go
        t.join(5)
        self.assertFalse(t.is_alive(), "b still waiting after a stopped")
        self.assertEqual([c.id for c in got[0]], ["H-2"])

    def test_a_heavy_case_out_of_this_run_waits_for_no_one(self):
        # a release-only heavy case in an everyday run: with its group, not in the queue that waits for every device
        r = case("R-1", "release,scripted:x", heavy=True)
        def queued(sch):
            return [[c.id for c in g] for g in sch.heavy], sorted(c.id for g in sch.pending for c in g)
        sch = uat.Scheduler([self.case("A-1"), r, self.case("H-1", True)], None, ["a"])
        self.assertEqual(([["H-1"]], ["A-1", "R-1"]), queued(sch))
        was = uat.BUILD
        try:
            uat.BUILD = "release"
            self.assertEqual(([["R-1"]], ["A-1"]), queued(uat.Scheduler([self.case("A-1"), r], None, ["a"])))
        finally:
            uat.BUILD = was


class JvmTest(unittest.TestCase):
    """uat.py jvm: the @Uat ids in the test sources, and their JUnit results"""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()

    def tearDown(self):
        self.tmp.cleanup()

    def write(self, rel, text):
        path = os.path.join(self.tmp.name, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        return path

    def test_ids_are_found_on_their_methods(self):
        self.write("src/a/KeysTest.kt", 'package org.x\n\nclass KeysTest {\n    @Test\n    @Uat("KB-22")\n    fun address() {}\n\n'
                   '    @Uat("TB-01", "KB-01")\n    @Config(qualifiers = "land")\n    fun bar() = Unit\n}\n')
        found = uat.uat_tests([os.path.join(self.tmp.name, "src")])
        self.assertEqual({"KB-22": [("org.x.KeysTest", "address")], "TB-01": [("org.x.KeysTest", "bar")],
                          "KB-01": [("org.x.KeysTest", "bar")]}, found)

    def test_a_backtick_name_with_a_quote_a_comma_or_a_paren_is_read_whole(self):
        # such names were read as no test at all, and their cases dropped without a word
        self.write("src/c/HostTest.kt", 'package org.x\n\nclass HostTest {\n'
                   "    @Uat(\"PY-01\")\n    fun `the nine keys' bar shows it`() {}\n\n"
                   '    @Uat("PY-02")\n    fun `as it is under traditional, a built-in one converted`() {}\n\n'
                   '    @Uat("PY-03")\n    fun `a b`() {}\n\n'
                   '    @Uat("PY-04")\n    fun `a key (held) types it`() {}\n}\n')
        found = uat.uat_tests([os.path.join(self.tmp.name, "src")])
        self.assertEqual({"PY-01": [("org.x.HostTest", "the nine keys' bar shows it")],
                          "PY-02": [("org.x.HostTest", "as it is under traditional, a built-in one converted")],
                          "PY-03": [("org.x.HostTest", "a b")],
                          "PY-04": [("org.x.HostTest", "a key (held) types it")]}, found)

    def test_a_nested_class_is_outer_dollar_inner_and_the_outer_resumes_after_it(self):
        self.write("src/b/PopupTest.kt", 'package org.x\n\nclass PopupTest {\n'
                   '    @Uat("ST-01")\n    fun before() {}\n\n'
                   '    class Dialog {\n        @Uat("ST-22")\n        fun inner() {}\n    }\n\n'
                   '    @Uat("ST-02")\n    fun after() {}\n}\n\n'
                   'class SecondTest {\n    @Uat("ST-03")\n    fun other() {}\n}\n')
        found = uat.uat_tests([os.path.join(self.tmp.name, "src")])
        self.assertEqual({"ST-01": [("org.x.PopupTest", "before")], "ST-22": [("org.x.PopupTest$Dialog", "inner")],
                          "ST-02": [("org.x.PopupTest", "after")], "ST-03": [("org.x.SecondTest", "other")]}, found)

    def test_rust_tests_count_by_the_uat_above_them_their_results_from_cargos_output(self):
        self.write("rs/board/src/pairs.rs", '#[cfg(test)]\nmod tests {\n    // @Uat("KB-26", "KB-27")\n    // why\n    #[test]\n'
                   '    fn a_bracket() {\n    }\n\n    #[test]\n    fn untagged() {}\n}\n')
        self.write("rs/target/x.rs", '// @Uat("KB-28")\n#[test]\nfn built() {}\n')
        found = uat.cargo_uat_tests([os.path.join(self.tmp.name, "rs")])
        self.assertEqual({"KB-26": [("cargo", "a_bracket")], "KB-27": [("cargo", "a_bracket")]}, found)
        log = self.write("test.log", "running 2 tests\ntest pairs::tests::a_bracket ... ok\ntest untagged ... FAILED\n")
        self.assertEqual({("cargo", "a_bracket"): ("通过", None, ""), ("cargo", "untagged"): ("失败", None, "")},
                         uat.cargo_results(log))
        self.assertEqual(("通过", "cargo.a_bracket"), uat.jvm_record(found, uat.cargo_results(log))["KB-26"])
        self.assertEqual({}, uat.cargo_results(log + ".none"))

    def test_a_uat_comment_without_its_ids_is_told(self):
        self.write("rs/a.rs", "// @Uat KB-450\n#[test]\nfn a() {}\n")
        with contextlib.redirect_stderr(io.StringIO()) as err:
            self.assertEqual({}, uat.cargo_uat_tests([os.path.join(self.tmp.name, "rs")]))
        self.assertIn("a.rs: 1 @Uat, 0 read", err.getvalue())

    def test_needs_names_each_test_by_its_own_uat(self):
        found = {"WD-19": [("org.x.LexiconUatTest", "aPhrase")], "WD-35": [("org.x.LexiconUatTest", "clear")]}
        cases = {"WD-35": "jvm:LexiconUatTest.clear、LexiconUatTest.aPhrase、LexiconUatTest.gone、LexiconUatTest",
                 "WD-36": "release:LexiconUatTest.gone"}   # not jvm: not checked
        self.assertEqual(["WD-35: needs= names LexiconUatTest.aPhrase, whose @Uat is WD-19's",
                          "WD-35: needs= names LexiconUatTest.gone, which has no @Uat"],
                         uat.needs_problems(cases, found))

    def test_what_follows_a_needs_name_after_a_comma_is_the_other_platforms(self):
        self.assertEqual(["HostCasesUatTest.aPick", "BarTest.b"],
                         uat.named_tests("jvm,iosunit:HostCasesUatTest.aPick，iOS harness 的 TypingTests.testTap、BarTest.b"))

    def test_every_module_with_a_uat_kotlin_test_is_read(self):
        # a module left out drops its tests' results from the record without a word
        read = [os.path.relpath(r, uat.REPO) for r in uat.JVM_ROOTS]
        missed = []
        for top in ("app", "lib"):
            for dirpath, dirs, files in os.walk(os.path.join(uat.REPO, top)):
                dirs[:] = [d for d in dirs if d not in ("build", "target")]
                rel = os.path.relpath(dirpath, uat.REPO)
                if not any(rel == r or rel.startswith(r + "/") for r in read):
                    missed += [f"{rel}/{f}" for f in files
                               if f.endswith(".kt") and '@Uat("' in open(os.path.join(dirpath, f), encoding="utf-8").read()]
        self.assertEqual([], missed)

    def test_a_rust_test_named_without_the_cases_uat_is_told(self):
        lines = {"TM-05": "- **JVM**：Rust `half_width_marks`、`the_toggle`、`no_such_test`\n", "TM-06": "- **JVM**：Rust `half_width_marks`\n",
                 "TM-07": "- **JVM**：Rust `field::tests::half_width_marks`、`field::tests::no_such_test`\n"}
        found = {"TM-05": [("cargo", "the_toggle"), ("org.x.FlagsTest", "half_width_marks")]}
        cases = {"TM-05": "jvm:FlagsTest.half_width_marks", "TM-06": "manual:x", "TM-07": "jvm:x"}
        self.assertEqual({"TM-05": ["half_width_marks"], "TM-07": ["half_width_marks"]},
                         uat.untagged_rust_tests(cases, lines, found, {"half_width_marks", "the_toggle"}))

    def test_a_multiplatform_jvm_tests_name_is_its_method(self):
        # keyboard-scene's jvmTest names a method "name[jvm]": read as is, its case would have no result
        self.write("k/TEST-org.x.PopupsTest.xml", '<testsuite name="org.x.PopupsTest">'
                   '<testcase name="menu[jvm]" classname="org.x.PopupsTest" time="0.1"/></testsuite>')
        results = uat.junit_results([os.path.join(self.tmp.name, "k")])
        self.assertEqual("通过", uat.jvm_record({"KB-105": [("org.x.PopupsTest", "menu")]}, results)["KB-105"][0])

    def test_a_testcase_with_no_name_is_read_not_raised(self):
        # JUnit XML always names a testcase; one without is read under "" rather than raising TypeError
        self.write("n/TEST-org.x.KeysTest.xml", '<testsuite name="org.x.KeysTest">'
                   '<testcase classname="org.x.KeysTest" time="0.1"/></testsuite>')
        results = uat.junit_results([os.path.join(self.tmp.name, "n")])
        self.assertEqual("通过", results[("org.x.KeysTest", "")][0])

    def test_a_case_fails_with_any_of_its_tests_and_is_blocked_without_a_result(self):
        self.write("r/TEST-org.x.KeysTest.xml", '<testsuite name="org.x.KeysTest">'
                   '<testcase name="address" classname="org.x.KeysTest" time="0.5"/>'
                   '<testcase name="bar" classname="org.x.KeysTest" time="1.0"><failure message="no .com&#10;at">x</failure></testcase>'
                   '</testsuite>')
        results = uat.junit_results([os.path.join(self.tmp.name, "r")])
        rec = uat.jvm_record({"KB-22": [("org.x.KeysTest", "address")], "TB-01": [("org.x.KeysTest", "bar")],
                              "PY-01": [("org.x.Gone", "typed")]}, results)
        self.assertEqual("通过", rec["KB-22"][0])
        self.assertEqual(("失败", "KeysTest.bar 1.0 s：no .com"), rec["TB-01"])
        self.assertEqual("阻塞", rec["PY-01"][0])

    def test_a_parameterized_test_is_read_as_its_method_and_the_worst_parameter_counts(self):
        with tempfile.TemporaryDirectory() as d:
            with open(os.path.join(d, "TEST-LoadingTest.xml"), "w") as f:
                f.write('<testsuite><testcase name="tapped[enhanced false]" classname="org.x.LoadingTest" time="0.1"/>'
                        '<testcase name="tapped[enhanced true]" classname="org.x.LoadingTest" time="0.1">'
                        '<failure message="late"/></testcase></testsuite>')
            results = uat.junit_results([d])
        self.assertEqual(["org.x.LoadingTest", "tapped"], list(*results))
        self.assertEqual("失败", uat.jvm_record({"VO-95": [("org.x.LoadingTest", "tapped")]}, results)["VO-95"][0])

    def test_a_jvm_case_without_an_uat_test_is_blocked_not_dropped(self):
        rec = uat.jvm_record({"KB-22": [("org.x.KeysTest", "address")]}, {}, expected=["KB-22", "HW-09"])
        self.assertEqual(("阻塞", "没有 @Uat 测试"), rec["HW-09"])
        self.assertEqual(["HW-09", "KB-22"], list(rec))

    def test_a_test_failing_at_one_sdk_fails_whichever_is_read_last(self):
        # the failing run (SDK 35's or 29's) read first, then last: the worse result counts either way
        for failing in ("text", "voice"):
            for flavor in ("text", "voice"):
                failure = f'<failure message="{failing} only">x</failure>' if flavor == failing else ""
                self.write(f"{failing}-first/{flavor}/TEST-org.x.KeysTest.xml", '<testsuite name="org.x.KeysTest">'
                           f'<testcase name="bar" classname="org.x.KeysTest" time="1.0">{failure}</testcase></testsuite>')
            for order in (("text", "voice"), ("voice", "text")):
                results = uat.junit_results([os.path.join(self.tmp.name, f"{failing}-first", f) for f in order])
                self.assertEqual(("失败", 1.0, f"{failing} only"), results[("org.x.KeysTest", "bar")], (failing, order))

    def test_the_packs_state_is_read_off_the_providers_bundle(self):
        d = mock.MagicMock()
        d.sh.return_value = "Result: Bundle[{result=imported:text:v1, voice=missing, text=v1}]\n"
        self.assertEqual({"text": "v1", "voice": "missing"}, uat.packs_state(d))
        d.sh.return_value = "Result: Bundle[{text=needs-update:v1, voice=v2}]\n"
        self.assertEqual({"text": "needs-update:v1", "voice": "v2"}, uat.packs_state(d))
        d.sh.return_value = "Result: Bundle[{text=v1, voice=v1:fun}]\n"
        self.assertEqual({"text": "v1", "voice": "v1:fun"}, uat.packs_state(d))

    def test_the_packs_a_run_imports_are_the_newest_the_build_listed(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp):
            for pid, v, t in (("text", 1, 1), ("text", 2, 2), ("voice", 1, 1)):
                with open(os.path.join(tmp, f"youmo-{pid}-v{v}.json"), "w") as f:
                    json.dump({"pack": pid, "version": v, "file": f"youmo-{pid}-v{v}.youmopack"}, f)
                os.utime(os.path.join(tmp, f"youmo-{pid}-v{v}.json"), (t, t))
            files = uat.pack_files()
            self.assertEqual(2, files["text"][1])
            self.assertTrue(files["text"][0].endswith("youmo-text-v2.youmopack"))
            self.assertEqual(["text"], list(uat.pack_files(voice=False)))
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp), self.assertRaises(SystemExit):
            uat.pack_files()

    # the two voice packs share app/build/packs: the newer enhanced one is not taken for the basic one
    def test_the_enhanced_voice_pack_fills_the_voice_slot_only_when_asked(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp):
            for name, pid, v, t in (("text", "text", 1, 1), ("voice-basic", "voice", 2, 1), ("voice-enhanced", "voice-fun", 1, 2)):
                with open(os.path.join(tmp, f"youmo-{name}-v{v}.json"), "w") as f:
                    json.dump({"pack": pid, "version": v, "file": f"youmo-{name}-v{v}.youmopack"}, f)
                os.utime(os.path.join(tmp, f"youmo-{name}-v{v}.json"), (t, t))
            self.assertTrue(uat.pack_files()["voice"][0].endswith("youmo-voice-basic-v2.youmopack"))
            files = uat.pack_files(voice_fun=True)
            self.assertEqual(["text", "voice"], list(files))
            self.assertEqual(1, files["voice"][1])
            self.assertTrue(files["voice"][0].endswith("youmo-voice-enhanced-v1.youmopack"))
            os.remove(os.path.join(tmp, "youmo-voice-enhanced-v1.json"))
            with self.assertRaises(SystemExit) as e:
                uat.pack_files(voice_fun=True)
            self.assertIn("packVoiceFunPack", str(e.exception.code))

    # an app/build/packs that the build before the basic/enhanced names filled
    def test_packs_under_their_old_names_are_still_found(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp):
            for pid, v in (("text", 1), ("voice", 4), ("voice-fun", 1)):
                with open(os.path.join(tmp, f"youmo-{pid}-v{v}.json"), "w") as f:
                    json.dump({"pack": pid, "version": v, "file": f"youmo-{pid}-v{v}.youmopack"}, f)
            self.assertTrue(uat.pack_files()["voice"][0].endswith("youmo-voice-v4.youmopack"))
            self.assertTrue(uat.pack_files(voice_fun=True)["voice"][0].endswith("youmo-voice-fun-v1.youmopack"))

    def test_an_empty_failure_message_is_no_message(self):
        self.write("e/TEST-org.x.A.xml", '<testsuite><testcase name="a" classname="org.x.A"><failure message=""/></testcase></testsuite>')
        self.assertEqual(("失败", 0.0, ""), uat.junit_results([os.path.join(self.tmp.name, "e")])[("org.x.A", "a")])

    def test_counts_place_each_case_once_and_flag_disagreements(self):
        cases = {"KB-01": None, "KB-02": "jvm:KeyboardUatTest", "KB-03": "jvm:KeyboardUatTest", "HK-01": None,
                 "VO-01": "voice:x", "PR-13": "release:x", "MN-13": "manual:x", "TB-36": "skip:x", "XX-01": None}
        priority = {c: "P0" for c in cases if c != "XX-01"} | {"KB-01": "P1"}
        n, problems = uat.tally(cases, priority, {"KB-01", "KB-02"})
        self.assertEqual((9, 4, 2, 1, 1, 1, 1), (n["total"], n["device"], n["jvm"], n["voice"],
                                                  n["release"], n["manual"], n["smoke"]))
        self.assertEqual({"P0": 7, "P1": 1}, n["prios"])
        self.assertEqual(["KB-03: needs=jvm but no **JVM** line in its .md", "XX-01: has a script but no case in the .md"],
                         problems)
        self.assertIn("模拟器上跑 4 条（其中 1 条", uat.counts_line(n))

    def test_a_case_registered_as_what_it_lacks_is_a_problem(self):
        for why, needs, jvm_lines, problem, jvm in (
            ("in the .md without a script", uat.NO_SCRIPT, set(),
             "HK-36: in the .md but no script (register it, needs= where it runs)", 0),
            # counted as on the JVM without a word, it passed CI with no test at all
            ("a **JVM** line no @Uat test backs", uat.NO_UAT_TEST, {"HK-36"},
             "HK-36: a **JVM** line but no test carries its @Uat (tag one, or a script)", 1),
        ):
            with self.subTest(why):
                n, problems = uat.tally({"HK-36": needs}, {"HK-36": "P1"}, jvm_lines)
                self.assertEqual([problem], problems)
                self.assertEqual(jvm, n["jvm"])

    def test_swift_ids_are_found_on_the_test_right_below_them(self):
        self.write("ios/HarnessTests/BoardsHarnessTests.swift", 'import XCTest\n\nfinal class BoardsHarnessTests: HarnessCase {\n'
                   '    // @From("testGrouped14")\n    // @Uat("KB-176")\n    func testGrouped14() throws {}\n\n'
                   '    // @Uat("TB-131", "TB-132")\n    func testHabitsButtons() {}\n\n'
                   '    // @Uat("XX-01")\n    private func helper() {}\n}\n\nextension TypingUITests {\n'
                   '    // @Uat("SET-25")\n    func test1Import() {}\n}\n')
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            found = uat.ios_uat_tests([os.path.join(self.tmp.name, "ios")])
        self.assertEqual({"KB-176": [("BoardsHarnessTests", "testGrouped14")],
                          "TB-131": [("BoardsHarnessTests", "testHabitsButtons")],
                          "TB-132": [("BoardsHarnessTests", "testHabitsButtons")],
                          "SET-25": [("TypingUITests", "test1Import")]}, found)
        # one on no test is said, not dropped without a word
        self.assertIn("4 @Uat, 3 read", err.getvalue())

    def test_iosunit_runs_elsewhere_and_with_ios_is_placed_as_ios_and_still_needs_its_test(self):
        self.assertEqual("iosunit", uat.place("iosunit:BoardsHarnessTests 的 testGrouped14"))
        self.assertEqual("ios", uat.place("ios,iosunit:sim-test.sh 的 test1Import；harness 的 test2Nihao"))
        self.assertIs(uat.Elsewhere, case("KB-176", "iosunit:x").unmet(SimpleNamespace(voice=False))[0])
        cases = {"KB-176": "iosunit:x", "SET-25": "ios,iosunit:y", "SET-24": "ios:z"}
        priority = {c: "P1" for c in cases}
        n, problems = uat.tally(cases, priority, set(), ios_found={"KB-176": [("BoardsHarnessTests", "testGrouped14")]})
        self.assertEqual((1, 2), (n["iosunit"], n["ios"]))
        self.assertEqual([f"SET-25: {uat.NO_IOS_TEST} (tag one with // @Uat(\"SET-25\"))"], problems)

    def test_ets_ids_are_found_on_the_harness_case_right_below_them(self):
        self.write("harmony/entry/src/ohosTest/ets/harness/Swipes.test.ets",
                   "    // @Uat(\"KB-150\")\n    // @From uat/scripts/02-keyboard.py kb150\n"
                   "    it('backspaceUp', 0, async () => harnessCase('SwipesHarness/backspaceUp',\n      async () => {\n"
                   "    // @Uat(\"KB-151\", \"KB-152\")\n    it('space', 0, async () => harnessCase('SwipesHarness/space', async () => {\n"
                   "    // @Uat(\"XX-01\")\n    function helper() {}\n")
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            found = uat.harmony_uat_tests([os.path.join(self.tmp.name, "harmony")])
        self.assertEqual({"KB-150": [("SwipesHarness", "backspaceUp")], "KB-151": [("SwipesHarness", "space")],
                          "KB-152": [("SwipesHarness", "space")]}, found)
        self.assertIn("3 @Uat, 2 read", err.getvalue())

    def test_harmonyunit_runs_elsewhere_still_needs_its_test_and_reads_harness_results(self):
        self.assertEqual("harmonyunit", uat.place("harmonyunit:SwipesHarness 的 space"))
        self.assertIs(uat.Elsewhere, case("KB-150", "harmonyunit:x").unmet(SimpleNamespace(voice=False))[0])
        cases = {"KB-150": "harmonyunit:x", "KB-151": "harmonyunit:y"}
        n, problems = uat.tally(cases, {c: "P1" for c in cases}, set(),
                                harmony_found={"KB-150": [("SwipesHarness", "backspaceUp")]})
        self.assertEqual(2, n["harmonyunit"])
        self.assertEqual([f"KB-151: {uat.NO_HARMONY_TEST} (tag one with // @Uat(\"KB-151\"))"], problems)
        path = os.path.join(self.tmp.name, "harness-results.tsv")
        with open(path, "w", encoding="utf-8") as f:
            f.write("# abc123\nSwipesHarness/backspaceUp\t通过\t\nSwipesHarness/space\t失败\tError in space, expect 1\n")
        results, head = uat.harmony_results(path)
        self.assertEqual("abc123", head)
        rec = uat.jvm_record({"KB-150": [("SwipesHarness", "backspaceUp")], "KB-151": [("SwipesHarness", "space")]},
                             results, ["KB-150", "KB-151", "KB-152"])
        self.assertEqual({"KB-150": ("通过", "SwipesHarness.backspaceUp"),
                          "KB-151": ("失败", "SwipesHarness.space：Error in space, expect 1"),
                          "KB-152": ("阻塞", "没有 @Uat 测试")}, rec)

    # what records a run as passed: a missing, dirty or stale result is refused with a word, never a traceback
    def test_unit_runs_refuse_results_missing_dirty_or_of_another_commit(self):
        now = uat.subprocess.run(["git", "-C", uat.REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        harmony = {"KB-150": SimpleNamespace(id="KB-150", needs="harmonyunit:x", platforms=("harmony",))}
        ios = {"KB-176": SimpleNamespace(id="KB-176", needs="iosunit:x", platforms=("ios",))}
        results = os.path.join(self.tmp.name, "harness-results.tsv")
        bundle = os.path.join(self.tmp.name, "unit.xcresult")
        for why, head, said in (("missing", None, "run harmony/tools/harness.sh first"),
                                ("no commit line", "", "is of no commit"),
                                ("dirty", f"{now}-dirty", "uncommitted changes"),
                                ("stale", "abc123", "not of HEAD")):
            with self.subTest(f"harmony {why}"):
                if os.path.exists(results):
                    os.remove(results)
                if head is not None:
                    self.write("harness-results.tsv", (f"# {head}\n" if head else "") + "SwipesHarness/space\t通过\t\n")
                err = io.StringIO()
                with mock.patch.object(uat, "load_scripts", lambda *a, **k: None), mock.patch.dict(uat.CASES, harmony, clear=True), \
                        mock.patch.object(uat, "harmony_uat_tests", lambda roots: {}), contextlib.redirect_stderr(err):
                    self.assertEqual(1, uat.cmd_harmony_unit(SimpleNamespace(results=results)))
                self.assertIn(said, err.getvalue())
        for why, note, said in (("missing", None, "run ios/tools/sim-test.sh"),
                                ("dirty", f"{now}-dirty", "uncommitted changes"),
                                ("stale", "abc123", "not of HEAD")):
            with self.subTest(f"ios {why}"):
                if note is not None:
                    os.makedirs(bundle, exist_ok=True)
                    self.write("unit.commit", note + "\n")
                err = io.StringIO()
                with mock.patch.object(uat, "load_scripts", lambda *a, **k: None), mock.patch.dict(uat.CASES, ios, clear=True), \
                        mock.patch.object(uat, "ios_uat_tests", lambda roots: {}), contextlib.redirect_stderr(err):
                    self.assertEqual(1, uat.cmd_ios_unit(SimpleNamespace(xcresult=[bundle])))
                self.assertIn(said, err.getvalue())

    # a run's file is committed: whose machine it was and where its checkout lies are not for everyone
    def test_a_record_names_no_path_of_this_machine(self):
        for said, kept in ((f"（{uat.HARMONY_RESULTS}）；", "（harmony/entry/build/harness-results.tsv）；"),
                           ("没有 /Users/me/workspace/youmo-ime-rel/dev/uat-out/voice-clips/yao.wav：先跑",
                            "没有 dev/uat-out/voice-clips/yao.wav：先跑"),
                           ("`~/workspace/youmo-ime-x/dev/uat-out/r/results.json`", "`dev/uat-out/r/results.json`"),
                           ("/home/me/workspace/youmo-050/merge/dev/a", "dev/a"),
                           ("/home/me/other/a.txt", "~/other/a.txt"),
                           ("/private/tmp/claude-1/-Users-me/ab-12/scratchpad/q/。", "<tmp>/q/。"),
                           ("拷到 /sdcard/Download/a.txt、files/home/cap", "拷到 /sdcard/Download/a.txt、files/home/cap"),
                           ("files/home/cap/x、/data/user/0/a/files/home/cap/y", "files/home/cap/x、/data/user/0/a/files/home/cap/y"),
                           ("/private/tmp/claude-501/-Users-me/0a1b2c3d-0000-1111-2222-333344445555/tasks/b.output", "<tmp>/tasks/b.output"),
                           ("/tmp/claude-501/-Users-me-workspace-x/a.txt", "<tmp>/a.txt"),
                           ("在 /private/tmp/claude-501，/tmp/claude-501/s/12/scratchpad。", "在 <tmp>，<tmp>。"),
                           ("/var/folders/ab/c_d0/T/tmpx1/a.png 和 /private/var/folders/ab/c_d0/T", "<tmp>/tmpx1/a.png 和 <tmp>"),
                           ("家是 /Users/me，`/Users/me` 和 /home/me", "家是 ~，`~` 和 ~"),
                           ("File \"/Users/me/a.py\"", "File \"~/a.py\"")):
            self.assertEqual(kept, uat.no_local_paths(said))
        path = os.path.join(self.tmp.name, "run.md")
        uat.write_record(path, "/Users/me/x/y\n")
        with open(path, encoding="utf-8") as f:
            self.assertEqual("~/x/y\n", f.read())

    # each command that writes under uat/runs goes through write_record
    def test_harmony_units_record_says_where_the_results_were_from_the_repos_root(self):
        now = uat.subprocess.run(["git", "-C", uat.REPO, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()
        repo = os.path.join(self.tmp.name, "home", "me", "youmo")
        results = os.path.join(repo, "harmony", "harness-results.tsv")
        for d in (os.path.dirname(results), os.path.join(repo, "uat", "runs")):
            os.makedirs(d)
        with open(results, "w", encoding="utf-8") as f:
            f.write(f"# {now}\nSwipesHarness/space\t通过\t\n")
        cases = {"KB-150": SimpleNamespace(id="KB-150", needs="harmonyunit:x", platforms=("harmony",))}
        ran = SimpleNamespace(stdout=now)
        with mock.patch.object(uat, "load_scripts", lambda *a, **k: None), mock.patch.dict(uat.CASES, cases, clear=True), \
                mock.patch.object(uat, "harmony_uat_tests", lambda roots: {"KB-150": [("SwipesHarness", "space")]}), \
                mock.patch.object(uat, "REPO", repo), mock.patch.object(uat.subprocess, "run", lambda *a, **k: ran), \
                contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(0, uat.cmd_harmony_unit(SimpleNamespace(results=results)))
        runs = os.listdir(os.path.join(repo, "uat", "runs"))
        self.assertEqual(1, len(runs))
        with open(os.path.join(repo, "uat", "runs", runs[0]), encoding="utf-8") as f:
            text = f.read()
        self.assertIn("（harmony/harness-results.tsv）", text)
        self.assertNotIn(self.tmp.name, text)

    def test_xcresults_tests_are_read_by_suite_and_method(self):
        doc = {"testNodes": [{"nodeType": "Test Plan", "name": "Youmo", "children": [
            {"nodeType": "Unit test bundle", "name": "YoumoHarnessTests", "children": [
                {"nodeType": "Test Suite", "name": "BoardsHarnessTests", "children": [
                    {"nodeType": "Test Case", "name": "testGrouped14()", "result": "Passed", "duration": "0.42s"},
                    {"nodeType": "Test Case", "name": "testZhuyin()", "result": "Failed", "duration": "1,2s",
                     "children": [{"nodeType": "Failure Message", "name": "BoardsHarnessTests.swift:40: XCTAssertEqual failed"}]},
                    {"nodeType": "Test Case", "name": "testToggles()", "result": "Skipped"}]}]}]}]}
        self.assertEqual({("BoardsHarnessTests", "testGrouped14"): ("通过", 0.42, ""),
                          ("BoardsHarnessTests", "testZhuyin"): ("失败", 1.0, "BoardsHarnessTests.swift:40: XCTAssertEqual failed"),
                          ("BoardsHarnessTests", "testToggles"): ("跳过", 0.0, "")}, uat.xcresult_tests(doc))

    def test_a_jvm_line_is_one_whose_none_word_is_a_word_of_its_own(self):
        for rest, names in (("暂无（要设备）", False), ("没有；设备上跑", False), ("无。", False), ("无", False),
                            ("无障碍读的文字由 `XTest.y` 查", True), ("没有发出的键由 `XTest.y` 查", True),
                            ("`XTest.y`", True)):
            with self.subTest(rest):
                self.assertEqual(names, uat.jvm_line(f"- **JVM**：{rest}\n"))

    def test_counts_checks_the_names_of_each_jvm_line_of_a_case(self):
        self.write("uat/99-x.md", "### XX-01 [P1] a\n- **JVM**：`KeysTest.gone`\n- **JVM**：`KeysTest.address`\n")
        self.write("uat/README.md", "")
        self.write("app/src/test/java/KeysTest.kt", "class KeysTest {\n    fun address() {}\n}\n")
        out = io.StringIO()
        with mock.patch.object(uat, "UAT", os.path.join(self.tmp.name, "uat")), mock.patch.object(uat, "REPO", self.tmp.name), \
                mock.patch.object(uat, "load_scripts", lambda *a, **k: None), \
                mock.patch.object(uat, "all_uat_tests", lambda: {}), \
                mock.patch.dict(uat.CASES, {"XX-01": SimpleNamespace(id="XX-01", needs="jvm:KeysTest.address",
                                                                     platforms=("android",))}, clear=True), \
                contextlib.redirect_stdout(out):
            uat.cmd_counts(SimpleNamespace(gaps=None))
        self.assertIn("problem: XX-01: its **JVM** line names gone, which is no test", out.getvalue())
        self.assertIn("problem: XX-01: needs= names KeysTest.address, which has no @Uat", out.getvalue())

    def test_a_jvm_line_naming_no_test_is_a_problem(self):
        self.write("app/src/test/java/KeysTest.kt", "class KeysTest {\n    fun address() {}\n"
                   "    fun `a long name, read whole`() {}\n    class Inner {\n        fun bar() = Unit\n    }\n}\n")
        self.write("app/src/main/java/Keys.kt", "fun gone() {}\n")   # not a test
        functions = uat.test_functions(self.tmp.name)
        lines = {"KB-01": "- **JVM**：`KeysTest.address`、`KeysTest.a long name…`（图）、`KeysTest.Inner.bar`、`Keys.gone`",
                 "KB-02": "- **JVM**：`KeysTest.gone`、ime-core `KeysTest`、`KeysTest.a short…`"}
        self.assertEqual(["KB-02: its **JVM** line names gone, which is no test",
                          "KB-02: its **JVM** line names a short…, which is no test"],
                         uat.jvm_name_problems(lines, functions))

    def test_a_jvm_line_names_a_test_without_its_class_and_a_rust_one(self):
        self.write("app/src/test/java/KeysTest.kt", "class KeysTest {\n    fun theKeysAreReadAsTyped() {}\n}\n")
        self.write("lib/engine-rs/core/src/keys.rs", "#[test]\n// @Uat(\"KB-01\")\n#[cfg(unix)]\n"
                   "fn the_keys_are_read_as_typed() {}\nfn the_keys_are_read_by_this() {}\n#[test]\nfn read_back() {}\n")
        kotlin, rust = uat.test_functions(self.tmp.name), uat.rust_tests(self.tmp.name)
        lines = {"KB-01": "- **JVM**：`theKeysAreReadAsTyped`、`.theKeysAreRead…`、Rust `the_keys_are_read_as_typed`、"
                          "`keys::the_keys_are_read_as_typed`，`side_marks`、`getRecommendedTimeoutMillis`、Rust `read_back`",
                 "KB-02": "- **JVM**：`.theKeysAreReadAsTapped`、Rust `the_keys_are_read_as_tapped`、`keys::gone_is_the_test`、"
                          "`the_keys_are_read_by_this`、Rust `read_on`"}
        self.assertEqual([f"KB-02: its **JVM** line names {name}, which is no test"
                          for name in ("theKeysAreReadAsTapped", "the_keys_are_read_as_tapped", "gone_is_the_test",
                                       "the_keys_are_read_by_this", "read_on")],
                         uat.jvm_name_problems(lines, kotlin, rust))

    def test_a_case_naming_no_test_class_is_a_problem_on_any_line(self):
        self.write("app/src/test/java/KeysTest.kt", "class KeysTest {\n    class InnerTest\n}\n")
        self.write("ios/Tests/BoardTests.swift", "final class BoardTests: XCTestCase {}\n")
        texts = {"02-x.md": "`KeysTest.address` `KeysTest$InnerTest`\n`BoardTests`\n- 见 `GoneTest`，`GoneTest.a`\n"}
        self.assertEqual(["02-x.md:3: names GoneTest, which is no test class"] * 2,
                         uat.class_name_problems(texts, uat.test_classes(self.tmp.name)))

    def test_a_case_with_a_jvm_line_and_no_script_runs_on_the_jvm_by_its_uat_tests(self):
        self.write("uat/scripts/99-x.py", 'from uat import case\n\n\ncase("XX-03", needs="manual:x")(lambda d: None)\n')
        self.write("uat/99-x.md", "### XX-01 [P1] a\n- **JVM**：`KeysTest.address`\n\n### XX-02 [P1] b\n- **JVM**：暂无\n\n"
                   "### XX-03 [P1] c\n\n### XX-04 [P2] d\n- **JVM**：`KeysTest.gone`\n\n"
                   "### XX-05 [P2] e\n- **JVM**：没有（要真设备）\n\n### XX-06 [P2] f\n- **JVM**：无。\n")
        self.write("src/KeysTest.kt", 'package org.x\n\nclass KeysTest {\n    @Uat("XX-01")\n    fun address() {}\n\n'
                   '    @Uat("XX-01")\n    fun bar() {}\n}\n')
        with mock.patch.object(uat, "UAT", os.path.join(self.tmp.name, "uat")), \
                mock.patch.object(uat, "JVM_ROOTS", [os.path.join(self.tmp.name, "src")]), \
                mock.patch.dict(uat._JVM_FOUND, clear=True), mock.patch.dict(uat.CASES, clear=True):
            try:
                uat.load_scripts(files=["99-x.py"])
                needs = {cid: c.needs for cid, c in uat.CASES.items()}
            finally:
                sys.modules.pop("uat_99_x", None)
        # 「没有」「无」 say there is no JVM test, as 「暂无」 does
        self.assertEqual({"XX-01": "jvm:KeysTest.address、KeysTest.bar", "XX-02": uat.NO_SCRIPT, "XX-03": "manual:x",
                          "XX-04": uat.NO_UAT_TEST, "XX-05": uat.NO_SCRIPT, "XX-06": uat.NO_SCRIPT}, needs)

    def test_devices_are_emulator_console_ports_each_with_its_own_page_server(self):
        self.assertEqual(["5554", "5556", "5584"], [uat.emu_port(p) for p in ("5554", "5556", "5584")])
        for bad in ("5555", "5557", "5552", "5586", "127.0.0.1:5556", ""):
            with self.assertRaises(SystemExit, msg=bad):
                uat.emu_port(bad)
        # 8800-8815: past 8780, a port forwarded to this Mac
        self.assertEqual([8800, 8801, 8815], [uat.http_port(p) for p in ("5554", "5556", "5584")])

    def test_a_jvm_case_runs_elsewhere_on_a_device(self):
        c = case("KB-22", "jvm:KeyboardUatTest")
        state, why = c.unmet(SimpleNamespace(voice=False))
        self.assertIs(uat.Elsewhere, state)
        self.assertTrue(why.startswith("JVM"))

    def test_a_scripted_release_case_runs_only_in_a_release_run(self):
        # the big-lexicon cases (WD-14d, 14h, TBL-12c): out of the everyday run, in the release's
        c = case("WD-14d", "release,scripted:x")
        device = SimpleNamespace(voice=False)
        self.assertEqual("release", uat.place(c.needs))
        self.assertIs(uat.Elsewhere, c.unmet(device)[0])
        was = uat.BUILD
        try:
            uat.BUILD = "release"
            self.assertIsNone(c.unmet(device))
            # one run by hand stays by hand
            self.assertIs(uat.Elsewhere, case("WD-14v", "release:x").unmet(device)[0])
            # and the reasons say which is by hand
            self.assertTrue(case("WD-14v", "release:x").unmet(device)[1].startswith("发版时手动"))
        finally:
            uat.BUILD = was

    def test_a_voice_case_without_the_voice_pack_is_reported_as_voice_where_place_puts_it(self):
        # the voice reason, as place() files it under voice; a run with the voice pack runs it
        c = case("VO-01", "voice:x")
        state, why = c.unmet(SimpleNamespace(voice=False))
        self.assertEqual((uat.Elsewhere, "voice"), (state, uat.place(c.needs)))
        self.assertTrue(why.startswith(uat.ELSEWHERE["voice"]), why)
        self.assertIsNone(c.unmet(SimpleNamespace(voice=True)))

    def test_a_case_wanting_no_voice_pack_runs_only_in_a_debug_run_without_one(self):
        c = case("ST-250", "novoice:x")
        self.assertEqual("novoice", uat.place(c.needs))
        self.assertIsNone(c.unmet(SimpleNamespace(voice=False, voice_fun=False)))
        for d in (SimpleNamespace(voice=True, voice_fun=False), SimpleNamespace(voice=False, voice_fun=True)):
            state, why = c.unmet(d)
            self.assertEqual(uat.Elsewhere, state)
            self.assertIn("--no-voice", why)
        was = uat.BUILD
        try:
            uat.BUILD = "release"
            self.assertEqual(uat.Elsewhere, c.unmet(SimpleNamespace(voice=False, voice_fun=False))[0])
        finally:
            uat.BUILD = was

    def test_a_device_a_voice_pack_was_left_on_runs_no_more_novoice_cases(self):
        c = case("ST-250", "novoice:x")
        state, why = c.unmet(SimpleNamespace(voice=False, voice_fun=False, voice_dirty=True))
        self.assertEqual(uat.Elsewhere, state)
        self.assertIn("没删掉", why)

    def test_dropping_the_voice_pack_turns_the_keyboard_off_and_on_around_it_and_checks_it_gone(self):
        calls = []
        d = SimpleNamespace(sh=lambda cmd: calls.append(cmd) or "")
        with mock.patch.object(uat, "ensure_ime", lambda d: calls.append("ensure_ime")), \
                mock.patch.object(uat, "packs_state", lambda d: calls.append("state") or {"voice": "missing"}):
            uat.drop_voice(d)
        self.assertTrue(calls[0].startswith("ime disable") and "force-stop" in calls[0], calls)
        self.assertIn("files/packs/voice", calls[1])
        self.assertEqual(["ensure_ime", "state"], calls[2:])
        with mock.patch.object(uat, "ensure_ime", lambda d: None), \
                mock.patch.object(uat, "packs_state", lambda d: {"voice": "v4"}):
            self.assertRaises(uat.Blocked, uat.drop_voice, d)

    def test_a_novoice_case_starts_without_the_pack_and_a_failed_drop_after_it_marks_the_device(self):
        dropped = []
        d = SimpleNamespace()
        with mock.patch.object(uat, "drop_voice", lambda d: dropped.append(1)), \
                mock.patch.object(uat, "packs_state", lambda d: {"voice": "missing"}):
            self.assertFalse(uat.without_voice(d))
        with mock.patch.object(uat, "drop_voice", lambda d: dropped.append(1)), \
                mock.patch.object(uat, "packs_state", lambda d: {"voice": "v4"}):
            self.assertTrue(uat.without_voice(d))
        self.assertEqual([1], dropped)

        def fails(d):
            raise uat.Blocked("not dropped")
        with mock.patch.object(uat, "drop_voice", fails):
            uat.voice_dropped(d, failed=True)   # the case's own failure is the one raised
            self.assertTrue(d.voice_dirty)
            self.assertRaises(uat.Blocked, uat.voice_dropped, SimpleNamespace(), failed=False)

    def test_a_novoice_case_that_cannot_drop_the_pack_it_finds_marks_the_device(self):
        def fails(d):
            raise uat.Blocked("not dropped")
        d = SimpleNamespace()
        with mock.patch.object(uat, "drop_voice", fails), \
                mock.patch.object(uat, "packs_state", lambda d: {"voice": "v4"}):
            self.assertRaises(uat.Blocked, uat.without_voice, d)
        self.assertTrue(d.voice_dirty)

    def test_the_enhanced_packs_cases_run_only_with_it_and_the_basic_packs_not_with_it(self):
        fun, basic = case("VO-60", "voicefun:x"), case("VO-02", "voice:x")
        with_fun, with_basic = SimpleNamespace(voice=False, voice_fun=True), SimpleNamespace(voice=True, voice_fun=False)
        self.assertEqual("voicefun", uat.place(fun.needs))
        self.assertIsNone(fun.unmet(with_fun))
        state, why = fun.unmet(with_basic)
        self.assertEqual(uat.Elsewhere, state)
        self.assertIn("--voice-fun", why)
        state, why = basic.unmet(with_fun)
        self.assertEqual(uat.Elsewhere, state)
        self.assertIn("增强语音包", why)
        self.assertIsNone(basic.unmet(with_basic))

    def test_a_basic_voice_case_marked_either_runs_with_either_pack_and_with_none_elsewhere(self):
        either = case("VO-71", "voice,either:x")
        self.assertIsNone(either.unmet(SimpleNamespace(voice=False, voice_fun=True)))
        self.assertIsNone(either.unmet(SimpleNamespace(voice=True, voice_fun=False)))
        state, _ = either.unmet(SimpleNamespace(voice=False, voice_fun=False))
        self.assertEqual(uat.Elsewhere, state)

    def test_set01_puts_back_the_enhanced_pack_on_a_device_that_runs_with_it(self):
        # SET-01 uninstalls the app; the device's packs must come back, the enhanced voice pack too
        def called(fn, recorded):
            # by name, so a call written with keywords or positions is the same call
            recorded.assert_called_once()
            bound = inspect.signature(fn).bind(*recorded.call_args.args, **recorded.call_args.kwargs)
            bound.apply_defaults()
            return bound.arguments
        with mock.patch.dict(uat.CASES, clear=True):
            try:
                uat.load_scripts(files=["01-setup.py"])
                mod = sys.modules["uat_01_setup"]
                d = SimpleNamespace(voice=False, voice_fun=True,
                                    sh=lambda cmd: "package:/data/app/base.apk\n" if cmd.startswith("pm path")
                                    else "same\n" if cmd.startswith("cp ") else "Failure [x]\n" if "install" in cmd else "")
                with mock.patch.object(mod, "install") as put_back, self.assertRaises(uat.Blocked):
                    uat.CASES["SET-01"].fn(d)
                args = called(uat.install, put_back)
                self.assertEqual((d, False, True, True), (args["d"], args["voice"], args["packs"], args["voice_fun"]))

                # reinstalled: the guide's steps pass on a screen that has whatever is looked for, then the packs
                class Imported(Exception):
                    pass

                def node(text="", cls="", **kw):
                    return SimpleNamespace(text=text, cls=cls, rid="", clickable=True, c=(1, 1), b=(0, 0, 2, 2), **kw)
                nodes = [node("幽默输入法"), node(cls="Switch"), node("去启用", "Button"), node("下一步", "Button"),
                         node("跳过", "Button"), node("跳过介绍", "Button")]
                screen = SimpleNamespace(texts=lambda where=None: ["欢迎使用幽默输入法", "启用输入法", "选为默认输入法"],
                                         find=lambda text=None, contains=None, where=None, **kw: node(text or contains),
                                         nodes=nodes, app=lambda: nodes)
                d = SimpleNamespace(voice=False, voice_fun=True, screen=lambda: screen, tap=lambda *a: None,
                                    back=lambda *a: None, step=lambda name: None, open_page=lambda page: None,
                                    top_activity=lambda: "com.android.documentsui/.picker", at_home=lambda s: True,
                                    wait=lambda fn, *a, **kw: fn(screen),
                                    sh=lambda cmd: "package:/data/app/base.apk\n" if cmd.startswith("pm path")
                                    else "same\n" if cmd.startswith("cp ") else "Success\n" if "install -r" in cmd
                                    else uat.IME + "\n" if cmd.startswith("settings get") else "")
                with mock.patch.object(mod, "in_picker"), mock.patch("time.sleep"), \
                        mock.patch.object(mod, "import_packs", side_effect=Imported) as imported, self.assertRaises(Imported):
                    uat.CASES["SET-01"].fn(d)
                args = called(uat.import_packs, imported)
                self.assertEqual((d, False, True), (args["d"], args["voice"], args["voice_fun"]))
            finally:
                sys.modules.pop("uat_01_setup", None)

    def test_without_dumper_a_case_reading_the_keys_by_id_says_so_and_without_the_keyboard_that(self):
        with mock.patch.dict(uat.CASES, clear=True):
            try:
                uat.load_scripts(files=["02-keyboard.py"])
                def said(ime):
                    d = SimpleNamespace(screen=lambda: SimpleNamespace(ime=lambda: ime))
                    with self.assertRaises(uat.Blocked) as e:
                        uat.CASES["KB-137"].fn(d)
                    return str(e.exception)
                self.assertIn("没有 Dumper", said([SimpleNamespace(key="", b=(0, 0, 1, 1), text="a", desc="")]))
                # no input method window at all: the keyboard is down, Dumper may well be there
                self.assertIn("键盘没有弹出", said([]))
            finally:
                sys.modules.pop("uat_02_keyboard", None)

    def test_a_device_with_the_enhanced_pack_is_not_one_with_the_basic(self):
        was = uat.BUILD
        uat.BUILD = "debug"
        try:
            d = uat.Device("5556", voice=True, voice_fun=True)
            self.assertEqual((False, True), (d.voice, d.voice_fun))
            self.assertEqual((True, False), (uat.Device("5556").voice, uat.Device("5556").voice_fun))
        finally:
            uat.BUILD = was

    def test_sdk_versions_sort_as_numbers_a_pre_release_before_its_release(self):
        self.assertEqual("36.1.0", max(["9.0.0", "36.1.0", "36.0.0"], key=uat.version_key))
        self.assertEqual("android-36", max(["android-9", "android-36"], key=uat.version_key))
        self.assertEqual("36.0.0", max(["36.0.0-rc1", "36.0.0"], key=uat.version_key))

    def test_tap_text_by_default_sleeps_its_pause_and_owes_the_old_ones_rest(self):
        d = uat.Device.__new__(uat.Device)
        d._quiet_at, slept = 0, []
        d.sh = lambda cmd: ""
        node = SimpleNamespace(c=(1, 2))
        d.screen = lambda: SimpleNamespace(texts=lambda: [])
        d.visible = lambda *a: node
        real = time.sleep
        time.sleep = slept.append
        try:
            t0 = time.time()
            d.tap_text("x")
        finally:
            time.sleep = real
        self.assertEqual([uat.PAUSE["tap_text"]], slept)
        self.assertGreaterEqual(d._quiet_at, t0 + uat.OLD["tap_text"] - uat.PAUSE["tap_text"])

    def test_tap_text_finds_a_row_that_fades_in_on_a_page_that_does_not_scroll(self):
        # SP-89: 键盘 put in anew by the scheme chosen above it
        d = uat.Device.__new__(uat.Device)
        d._scrolled, d._at_top, node, tapped = False, True, SimpleNamespace(c=(1, 2)), []
        d.screen = lambda: SimpleNamespace(texts=lambda: [])
        found = [None, None, None, node]
        d.visible = lambda *a: found.pop(0) if len(found) > 1 else found[0]
        d.scroll = lambda s: False
        d.tap = lambda at, *a, **k: tapped.append(at)
        with mock.patch.object(uat.time, "sleep"):
            d.tap_text("键盘")
        self.assertEqual([(1, 2)], tapped)


# adb for UpTest: answers from files in $FAKE_DIR (avd, hang, boot_after, whoami, sdk) and logs each call
FAKE_ADB = r"""#!/bin/sh
D=$FAKE_DIR
[ "$1" = -s ] && shift 2
echo "$*" >> "$D/log"
case "$*" in
  "emu avd name")
    [ -f "$D/hang" ] && exec sleep 30
    A=$(cat "$D/avd" 2>/dev/null)
    if [ -n "$A" ]; then printf '%s\r\nOK\r\n' "$A"; else echo "error: no emulator detected" >&2; exit 1; fi ;;
  "shell whoami")
    cat "$D/whoami" 2>/dev/null || echo root ;;
  "shell getprop ro.build.version.sdk")
    cat "$D/sdk" 2>/dev/null || echo 36 ;;
  "shell getprop sys.boot_completed")
    n=$(($(cat "$D/boots" 2>/dev/null || echo 0) + 1)); echo $n > "$D/boots"
    if [ $n -gt "$(cat "$D/boot_after" 2>/dev/null || echo 0)" ]; then echo 1; else echo; fi ;;
esac
"""


class UpTest(unittest.TestCase):
    """up() on a port another project's emulator holds: it exits before touching the device"""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = self.tmp.name
        adb = os.path.join(self.dir, "adb")
        with open(adb, "w") as f:
            f.write(FAKE_ADB)
        os.chmod(adb, 0o755)
        self.popen = mock.MagicMock()   # the emulator's start; adb's (subprocess.run's) go through
        real = uat.subprocess.Popen
        popen = lambda args, *a, **k: self.popen(args, *a, **k) if args[0] == "EMULATOR" else real(args, *a, **k)  # noqa: E731
        for p in (mock.patch.dict(os.environ, {"PATH": self.dir + os.pathsep + os.environ["PATH"],
                                               "FAKE_DIR": self.dir}),
                  mock.patch.object(uat, "OUT", self.dir), mock.patch.object(uat, "AVD_NAME_TIMEOUT", 1),
                  mock.patch.object(uat.time, "sleep", lambda s: None),
                  mock.patch.object(uat, "emulator_bin", lambda: "EMULATOR"),
                  mock.patch.object(uat.subprocess, "Popen", popen)):
            p.start()
            self.addCleanup(p.stop)
        self.addCleanup(self.tmp.cleanup)

    def put(self, name, text=""):
        with open(os.path.join(self.dir, name), "w") as f:
            f.write(text)

    def calls(self):
        with open(os.path.join(self.dir, "log")) as f:
            return f.read().splitlines()

    def up(self, port="5556"):
        with self.assertRaises(SystemExit) as e, contextlib.redirect_stdout(io.StringIO()):
            uat.up(port)
        return str(e.exception.code)

    def test_another_avd_still_booting_is_not_started_over_nor_waited_for(self):
        self.put("avd", "dsapp")
        self.put("boot_after", "1000")
        self.assertIn("AVD dsapp", self.up())
        self.popen.assert_not_called()
        self.assertEqual(["shell getprop sys.boot_completed", "emu avd name"], self.calls())

    def test_an_emulator_that_does_not_answer_its_console_is_left(self):
        self.put("hang")
        self.put("boot_after", "1000")
        self.assertIn("not answering", self.up())
        self.popen.assert_not_called()
        self.assertEqual(["shell getprop sys.boot_completed", "emu avd name"], self.calls())
        with self.assertRaises(SystemExit):   # ours alone: an exit, not TimeoutExpired
            uat.ours(uat.Device("5556"))

    def test_another_avd_that_took_the_port_after_the_look_is_refused_before_root(self):
        self.put("boot_after", "2")
        self.popen.side_effect = lambda *a, **k: self.put("avd", "dsapp")
        self.assertIn("AVD dsapp", self.up("05556"))
        args = self.popen.call_args[0][0]
        self.assertEqual("5556", args[args.index("-port") + 1])   # the normalised port, in the log name too
        self.assertTrue(os.path.exists(os.path.join(self.dir, "emu", "emulator-5556.log")))
        self.assertEqual("emu avd name", self.calls()[-1])
        self.assertFalse([c for c in self.calls() if c == "root" or "setprop" in c], self.calls())

    def test_this_avd_still_booting_is_waited_for_not_started_again(self):
        self.put("avd", "youmo")
        self.put("boot_after", "3")
        self.assertIn("webview_shell", self.up())   # the fake has no packages: past the checks
        self.popen.assert_not_called()
        self.assertIn("shell whoami", self.calls())

    def test_below_api_34_no_test_page_browser_is_said_not_an_exit(self):
        self.put("avd", "youmo29")
        self.put("sdk", "29")
        out = io.StringIO()
        with mock.patch.object(uat, "AVD", "youmo29"), contextlib.redirect_stdout(out):
            uat.up("5556")   # the shell's minSdk is 34: youmo29 comes up without it
        self.assertIn("below API 34", out.getvalue())
        self.assertIn("emulator-5556 up", out.getvalue())

    def test_adb_root_that_leaves_the_shell_not_root_stops_before_the_cases_run_as_shell(self):
        self.put("avd", "youmo")
        self.put("whoami", "shell")
        self.assertIn("did not make the shell root", self.up())
        self.assertIn("root", self.calls())
        self.assertFalse([c for c in self.calls() if "setprop" in c or "pm path" in c], self.calls())

    def test_an_emulator_that_exits_before_booting_fails_at_once_with_its_log(self):
        self.put("boot_after", "1000")
        self.popen.return_value = mock.MagicMock(**{"poll.return_value": 1, "returncode": 1})
        self.assertIn("exited (1)", self.up())
        self.assertLess(self.calls().count("shell getprop sys.boot_completed"), 5)

    def test_an_emulator_this_started_that_never_boots_is_killed(self):
        self.put("boot_after", "1000")
        emu = mock.MagicMock(**{"poll.return_value": None})
        self.popen.return_value = emu
        self.assertIn("did not boot", self.up())
        emu.kill.assert_called_once()

    def test_down_leaves_another_avds_emulator_and_kills_its_own(self):
        os.makedirs(os.path.join(self.dir, "tools"))
        self.put("tools/emu-keyboard.sh", "#!/bin/sh\n")
        os.chmod(os.path.join(self.dir, "tools", "emu-keyboard.sh"), 0o755)
        with mock.patch.object(uat, "UAT", self.dir), contextlib.redirect_stdout(io.StringIO()):
            self.put("avd", "dsapp")
            with self.assertRaises(SystemExit) as e:
                uat.down("5556")
            self.assertIn("AVD dsapp", str(e.exception.code))
            self.assertNotIn("emu kill", self.calls())
            self.put("avd", "youmo")
            uat.down("5556")
            self.assertIn("emu kill", self.calls())

    def test_run_refuses_another_avds_emulator_before_installing(self):
        self.put("avd", "dsapp")
        a = SimpleNamespace(areas=None, ids="ST-48", devices="5556", no_voice=False)
        with mock.patch.object(uat, "install", mock.MagicMock()) as install, \
                mock.patch.object(uat, "hold_files", lambda *b, **k: contextlib.nullcontext()), \
                self.assertRaises(SystemExit) as e:
            uat.cmd_run(a)
        self.assertIn("AVD dsapp", str(e.exception.code))
        install.assert_not_called()
        self.assertFalse([c for c in self.calls() if c in ("root", "shell whoami") or c.startswith("reverse")])


class RunNameTest(unittest.TestCase):
    def test_another_avd_has_its_own_record(self):
        import datetime
        day = datetime.date(2026, 11, 8)
        self.assertEqual(uat.run_name(day, "0.5.2-1-gabc", "youmo", "debug"), "2026-11-08-emulator-0.5.2-1-gabc-debug")
        self.assertEqual(uat.run_name(day, "0.5.2-1-gabc", "youmo29", "debug"), "2026-11-08-emulator-0.5.2-1-gabc-debug-youmo29")

    def test_the_release_and_the_debug_run_of_one_day_and_commit_are_two_records(self):
        # the second wrote over the first
        import datetime
        day = datetime.date(2026, 12, 28)
        self.assertEqual("2026-12-28-emulator-0.8.0-1167-g71bab45f7a-release",
                         uat.run_name(day, "0.8.0-1167-g71bab45f7a", "youmo", "release"))
        self.assertNotEqual(uat.run_name(day, "v", "youmo", "release"), uat.run_name(day, "v", "youmo", "debug"))


class HoldFilesTest(unittest.TestCase):
    """the APKs and packs of a run: all there before anything starts, and its own while a Gradle task remakes them"""

    def setUp(self):
        self.repo, self.out = tempfile.mkdtemp(), tempfile.mkdtemp()
        env = {k: v for k, v in os.environ.items() if k != "UAT_APK_REPO"}
        for p in (mock.patch.object(uat, "REPO", self.repo), mock.patch.object(uat, "OUT", self.out),
                  mock.patch.object(uat, "PACKS", os.path.join(self.repo, "app/build/packs")),
                  mock.patch.object(uat, "HELD", None), mock.patch.dict(os.environ, env, clear=True)):
            p.start()
            self.addCleanup(p.stop)
        for d in (self.repo, self.out):
            self.addCleanup(shutil.rmtree, d, True)

    def put(self, path, text="x"):
        p = os.path.join(self.repo, path)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as f:
            f.write(text)
        return p

    def apk(self, build, version="0.8.1-1-gabc"):
        return self.put(f"app/build/outputs/apk/{build}/io.github.sraw.youmo-{version}-{uat.ABI}-{build}.apk", build)

    def text_pack(self):
        self.put("app/build/packs/youmo-text-v5.json", '{"file": "youmo-text-v5.youmopack", "version": 5}')
        return self.put("app/build/packs/youmo-text-v5.youmopack", "words")

    def test_a_pack_removed_as_the_run_goes_is_still_the_runs(self):
        self.apk("release")
        pack = self.text_pack()
        with uat.hold_files(("release",)):
            os.remove(pack)
            os.remove(os.path.join(os.path.dirname(pack), "youmo-text-v5.json"))
            path, version = uat.pack_files(voice=False)["text"]
            with open(path) as f:
                self.assertEqual(("words", 5), (f.read(), version))
            self.assertTrue(uat.newest_apk("release").startswith(self.out))
        self.assertEqual([], os.listdir(self.out))

    def test_all_that_lacks_is_told_before_anything_starts(self):
        self.apk("debug")
        with self.assertRaises(SystemExit) as e, uat.hold_files(("release", "debug")):
            self.fail("started")
        self.assertIn("no release", e.exception.code)
        self.assertIn("no text pack", e.exception.code)
        self.assertNotIn("no debug", e.exception.code)
        os.remove(self.text_pack())   # listed, not there
        with self.assertRaises(SystemExit) as e, uat.hold_files(("debug",)):
            self.fail("started")
        self.assertIn("youmo-text-v5.youmopack", e.exception.code)

    def test_a_run_that_fails_leaves_no_copy_and_a_killed_ones_goes(self):
        self.apk("debug")
        self.text_pack()
        os.makedirs(os.path.join(self.out, "held-99999999"))   # no such process
        mine = os.path.join(self.out, f"held-{os.getppid()}")   # another run's, going on
        os.makedirs(mine)
        os.makedirs(os.path.join(self.out, "held-by-hand"))   # no run's
        with self.assertRaises(ValueError), uat.hold_files(("debug",)):
            raise ValueError
        self.assertEqual({os.path.basename(mine), "held-by-hand"}, set(os.listdir(self.out)))

    def voice_pack(self):
        self.put("app/build/packs/youmo-voice-basic-v4.json", '{"file": "youmo-voice-basic-v4.youmopack", "version": 4}')
        return self.put("app/build/packs/youmo-voice-basic-v4.youmopack", "sounds")

    def release(self, ids=None, code=0, cases=None, results=None):
        """cmd_release's runs: [(UAT_BUILD, the arguments, the held copy there)], and what it exited with; [results]:
        what they leave in the record"""
        cases = cases or {i: case(i, n) for i, n in (("A-1", None), ("A-2", "debug:x"), ("A-3", "jvm:y"))}
        runs = []

        def part(args, env):
            runs.append((env["UAT_BUILD"], args, os.path.isdir(env["UAT_HELD"])))
            if results:
                d = os.path.join(self.out, args[args.index("--record") + 1])
                os.makedirs(d, exist_ok=True)
                with open(os.path.join(d, "results.json"), "w") as f:
                    json.dump(results, f)
            return code
        with mock.patch.object(uat, "load_scripts"), mock.patch.dict(uat.CASES, cases, clear=True), \
                mock.patch.object(uat, "run_part", part):
            try:
                uat.cmd_release(SimpleNamespace(areas=None, ids=ids, devices="5562,5564"))
                return runs, None
            except SystemExit as e:
                return runs, e.code

    def test_a_case_for_no_voice_pack_runs_with_the_debug_ones_and_the_pack_it_imports_is_there(self):
        self.apk("release")
        self.apk("debug")
        self.text_pack()
        cases = {i: case(i, n) for i, n in (("A-1", None), ("A-2", "novoice:x"))}
        runs, code = self.release(cases=cases)
        self.assertEqual([], runs)
        self.assertIn("no voice pack", code)
        self.voice_pack()
        runs, code = self.release(cases=cases)
        self.assertIsNone(code)
        self.assertEqual([("release", "A-1"), ("debug", "A-2")], [(b, a[a.index("--ids") + 1]) for b, a, _ in runs])

    def test_a_voice_pack_there_is_held_for_a_run_that_imports_none(self):
        self.apk("debug")
        self.text_pack()
        with uat.hold_files(("debug",)):
            self.assertEqual({"text"}, set(uat.pack_files(voice=False)))
        os.remove(self.voice_pack())   # listed, not there: the run goes on without
        with uat.hold_files(("debug",)):
            pass
        self.voice_pack()
        with uat.hold_files(("debug",)):
            self.assertTrue(uat.pack_files()["voice"][0].startswith(self.out))

    def test_a_release_that_lacks_what_a_case_needs_starts_nothing(self):
        self.apk("release")
        self.apk("debug")
        self.text_pack()
        cases = {"ST-215": case("ST-215", None), "A-1": case("A-1", None)}
        with mock.patch.object(uat.shutil, "which", lambda name: None):
            runs, code = self.release(cases=cases)
            self.assertEqual([], runs)
            self.assertIn("ST-215: node", code)
            self.assertIsNone(self.release(cases=cases, ids="A-1")[1])

    def test_another_word_list_than_the_cases_own_is_not_it(self):
        path = os.path.join(self.out, "frost.txt")
        with open(path, "w") as f:
            f.write("x")
        self.assertFalse(uat._is_frost(path))
        self.assertFalse(uat._is_frost(None))

    def test_a_release_with_a_case_failed_or_blocked_says_which_and_exits_so(self):
        self.apk("release")
        self.apk("debug")
        self.text_pack()
        _, code = self.release(results={"A-1": ["失败", ""], "A-2": ["阻塞", ""], "A-3": ["在别处跑", ""], "B-1": ["失败", ""]})
        self.assertEqual(["失败 A-1", "阻塞 A-2"], code.split("\n")[:2])
        self.assertNotIn("B-1", code)

    def test_a_release_runs_the_debug_cases_after_the_others_into_one_record(self):
        self.apk("release")
        self.apk("debug")
        self.text_pack()
        runs, code = self.release()
        self.assertIsNone(code)
        self.assertEqual(["release", "debug"], [b for b, _, _ in runs])
        self.assertEqual(["A-1,A-3", "A-2"], [a[a.index("--ids") + 1] for _, a, _ in runs])
        names = {a[a.index("--record") + 1] for _, a, _ in runs}
        self.assertEqual(1, len(names))
        self.assertTrue(names.pop().endswith("-emulator-0.8.1-1-gabc-release"))
        self.assertTrue(all(held for _, _, held in runs))
        self.assertEqual(["debug"], [b for b, _, _ in self.release(ids="A-2")[0]])

    def test_a_part_that_did_not_finish_does_not_stop_the_other_and_is_told(self):
        self.apk("release")
        self.apk("debug")
        self.text_pack()
        runs, code = self.release(code=1)
        self.assertEqual(2, len(runs))
        self.assertIn("release and the debug", code)

    def test_two_apks_of_two_versions_are_not_one_release(self):
        self.apk("release")
        self.apk("debug", "0.8.1-2-gdef")
        self.text_pack()
        runs, code = self.release()
        self.assertEqual([], runs)
        self.assertIn("not of one version", code)


class StoppedTest(unittest.TestCase):
    """a release told to stop: its run under way is told too, and has its finally"""

    def stop(self, sig, deaf=False):
        """a process waiting in run_part on a run that serves a page: (that run's marks, the page server's pid)"""
        d = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, d, True)
        child = """
import os, subprocess, sys, time, signal
sys.path.insert(0, %r)
import uat
uat.end_on_signals()
server = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
if %r:
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
open(%r, "w").write(f"{os.getpid()} {server.pid}")
os.rename(%r, %r)
try:
    time.sleep(60)
finally:
    server.terminate()
    server.wait()
    open(%r, "w").close()
""" % (os.path.dirname(uat.__file__), deaf, d + "/w", d + "/w", d + "/up", d + "/cleaned")
        parent = f"""
import sys
sys.path.insert(0, {os.path.dirname(uat.__file__)!r})
import uat
uat.STOP_S = {1 if deaf else 20}
uat.end_on_signals()
uat.run_part([sys.executable, "-c", {child!r}], None)
"""
        p = subprocess.Popen([sys.executable, "-c", parent], stderr=subprocess.DEVNULL)
        self.addCleanup(p.kill)
        end = time.time() + 20
        while not os.path.exists(d + "/up"):
            self.assertLess(time.time(), end, "the run did not start")
            time.sleep(0.05)
        with open(d + "/up") as f:
            run, server = map(int, f.read().split())
        self.addCleanup(self.kill, server)
        p.send_signal(sig)
        self.assertNotEqual(0, p.wait(30))
        self.assertFalse(uat.running(run))
        return os.path.exists(d + "/cleaned"), server

    @staticmethod
    def kill(pid):
        with contextlib.suppress(ProcessLookupError):
            os.kill(pid, 9)

    def test_the_run_under_it_cleans_up_and_leaves_no_server(self):
        for sig in (signal.SIGTERM, signal.SIGINT):
            cleaned, server = self.stop(sig)
            self.assertTrue(cleaned, sig)
            self.assertFalse(uat.running(server), sig)

    def test_a_run_that_does_not_end_is_killed(self):
        self.assertFalse(self.stop(signal.SIGTERM, deaf=True)[0])


class DeviceEndsTest(unittest.TestCase):
    """a device's thread that ends before its cases do says why, on the screen and in the cases it left"""

    def loop(self, reset, ports=("5554",)):
        out = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, out, True)
        cases = [case("A-1", None), case("A-2", None)]
        device = lambda port, *_: mock.Mock(platform="android", port=port, voice=False, voice_fun=False)  # noqa: E731
        with mock.patch.object(uat, "OUT", out), mock.patch.object(uat, "Device", device), \
                mock.patch.object(uat, "reset", reset), contextlib.redirect_stdout(io.StringIO()) as said:
            run = uat.Run("r", [c.id for c in cases])
            sch = uat.Scheduler(cases, run, ports)
            for p in ports:
                sch.device_loop(p)
        return run, sch, said.getvalue()

    def test_an_exit_in_a_reset_blocks_its_case_and_the_device_goes_on(self):
        run, sch, _ = self.loop(mock.Mock(side_effect=SystemExit("no text pack in app/build/packs")))
        self.assertEqual({"A-1", "A-2"}, set(run.results))
        self.assertIn("no text pack", run.results["A-2"][1])
        self.assertEqual({}, sch.stopped)

    def test_an_end_is_said_and_carried_by_the_cases_left(self):
        with mock.patch.object(uat, "run_case", mock.Mock(side_effect=SystemExit("emulator gone"))):
            run, sch, said = self.loop(mock.Mock())
        self.assertIn("5554 stopped: emulator gone", said)
        self.assertEqual("没跑到（设备停了；5554：emulator gone）", sch.why_left("A-2"))

    def test_cases_of_no_device_carry_every_devices_end(self):
        sch = uat.Scheduler([], None, ("5554", "5556"))
        sch.stopped, sch.left = {"5554": "a", "5556": "b"}, {"A-1": "5556"}
        self.assertEqual("没跑到（设备停了；5556：b）", sch.why_left("A-1"))
        self.assertEqual("没跑到（设备停了；5554：a；5556：b）", sch.why_left("A-2"))


class PushTest(unittest.TestCase):
    def test_a_file_pushed_to_downloads_is_the_newest_there(self):
        d, ran = uat.Device(5554), []
        with mock.patch.object(uat.subprocess, "run", lambda c, **k: ran.append(c[3:]) or SimpleNamespace(returncode=0, stdout="", stderr="")):
            d.adb("push", "/x/a b.txt", "/sdcard/Download/a b.txt")
            d.adb("push", "/x/c", "/data/local/tmp/c")
        failed = []
        with mock.patch.object(uat.subprocess, "run", lambda c, **k: failed.append(c[3]) or SimpleNamespace(returncode=1, stdout="", stderr="")):
            d.adb("push", "/x/d", "/sdcard/Download/d")
        self.assertEqual(["push"], failed)
        self.assertEqual([["push", "/x/a b.txt", "/sdcard/Download/a b.txt"], ["shell", "touch '/sdcard/Download/a b.txt'"],
                          ["push", "/x/c", "/data/local/tmp/c"]], ran)

    def test_the_activity_on_top_is_read_on_android_10_too(self):
        d = uat.Device(5554)
        for line in ("    mResumedActivity: ActivityRecord{32136bb u0 com.a/.B t5}", "  topResumedActivity=ActivityRecord{32136bb u0 com.a/.B t5}"):
            with mock.patch.object(d, "sh", lambda cmd: line if line.split("=")[0].split(":")[0].strip() in cmd else ""):
                self.assertEqual("com.a/.B", d.top_activity())


class LearnMarkTest(unittest.TestCase):
    # committed where nothing is learned
    NOT_LEARNED = {"PR-106": "a password field", "PR-109": "a password field", "ST-165": "the app's own search box"}

    def test_a_case_putting_words_in_a_field_is_marked_as_learning(self):
        """the cases that read only run first, with no reset after them: what one of them leaves learned moves the
        candidates of all that follow"""
        was, loaded = dict(uat.CASES), set(sys.modules)
        try:
            uat.load_scripts()
            commits = {c.id for c in uat.CASES.values() if "android" in c.platforms and not c.mutates
                       and uat.place(c.needs) in ("device", "debug") and uat._code_of(c.fn)[0] & {"pick", "space"}}
        finally:
            uat.CASES.clear()
            uat.CASES.update(was)
            for m in [m for m in sys.modules if re.match(r"uat_\d\d_", m) and m not in loaded]:
                sys.modules.pop(m)
        self.assertEqual(set(self.NOT_LEARNED), commits)

    def test_the_cases_that_need_something_from_outside_are_the_ones_known_to(self):
        was, loaded = dict(uat.CASES), set(sys.modules)
        try:
            uat.load_scripts()
            for which, _, how in uat.OUTSIDE:
                ids = {i for i, c in uat.CASES.items() if uat.takes(c, which)}
                self.assertTrue(ids, how)
                if not isinstance(which, str):
                    self.assertEqual(ids, set(which))
        finally:
            uat.CASES.clear()
            uat.CASES.update(was)
            for m in [m for m in sys.modules if re.match(r"uat_\d\d_", m) and m not in loaded]:
                sys.modules.pop(m)


class DebugCasesTest(unittest.TestCase):
    """what a release build refuses is read off the scripts: the case is marked, or this fails"""

    def test_a_debug_case_runs_on_the_debug_build_and_on_another_platform(self):
        c = case("ST-164", "debug:正式包不能 run-as")
        self.assertEqual("debug", uat.place(c.needs))
        d = SimpleNamespace(voice=False)
        with mock.patch.object(uat, "BUILD", "debug"):
            self.assertIsNone(c.unmet(d))
            self.assertTrue(c.heavy_here())
        with mock.patch.object(uat, "BUILD", "release"):
            self.assertEqual((uat.Elsewhere, "debug 包：正式包不能 run-as"), c.unmet(d))
            self.assertFalse(c.heavy_here())
            c.platforms = ("android", "harmony")
            self.assertIsNone(c.unmet(SimpleNamespace(platform="harmony")))

    def test_the_door_is_found_through_helpers_and_not_past_one_for_both_builds(self):
        def direct(d):
            d.sh(f"am force-stop x; run-as {uat.PKG} rm a")

        def through(d):
            uat.swipe_settings(d, a=True)

        def nested(d):
            for f in (lambda: uat.engine_probe(d),):
                f()

        def recorded(d):
            uat.board_record(d, "start")

        def told(d):
            """run-as is only spoken of"""
            raise uat.Blocked("正式包不能 run-as（x）")

        def baseline(d):
            uat.reset(d, "B0", "text")
            d.cands()
            d.clear()

        @uat.both_builds
        def either(d):
            direct(d)
        self.assertEqual(("正式包不能 run-as", "direct"), uat.debug_door(direct))
        self.assertEqual(("正式包不能 run-as", "app_prefs"), uat.debug_door(through))
        self.assertEqual(("正式包里没有 RustEngineProbe", "engine_probe"), uat.debug_door(nested))
        self.assertEqual("board_record", uat.debug_door(recorded)[1])
        self.assertIsNotNone(uat.DEBUG_DOOR.search(".board --method "))
        for fn in (told, baseline, either):
            self.assertIsNone(uat.debug_door(fn), fn.__name__)

    def test_every_script_that_calls_a_run_as_helper_is_marked(self):
        # read as text, beside the marking, which follows the code
        was = dict(uat.CASES)
        try:
            uat.load_scripts()
            noted, unmarked, n = uat.debug_noted(), [], 0
            for c in uat.CASES.values():
                if "android" not in c.platforms or getattr(c.fn, "both_builds", False) or c.fn.__name__ == "<lambda>":
                    continue
                lines = inspect.getsource(c.fn).split('"""')[-1]
                if re.search(r"run-as \{|\b(app_prefs|swipe_settings|engine_probe|packs_state|pack_generation)\(", lines):
                    n += 1
                    if uat.place(c.needs) not in ("debug", "voice", "voicefun", "novoice", "manual"):
                        unmarked.append(c.id)
            self.assertGreater(n, 10)
            self.assertEqual([], unmarked)
            self.assertEqual([], uat.debug_problems(uat.CASES.values(), noted))
            # blocked on 0.8.1's release build
            for i in ("AX-26", "GD-01", "KB-351", "LC-38", "PR-76", "QU-31", "ST-143", "ST-530", "TB-352"):
                self.assertEqual("debug", uat.place(uat.CASES[i].needs), i)
        finally:
            uat.CASES.clear()
            uat.CASES.update(was)
            for m in [m for m in sys.modules if re.match(r"uat_\d\d_", m)]:
                sys.modules.pop(m)

    def test_a_page_and_its_script_that_differ_are_told(self):
        a, b, w = case("A-1", "debug:x"), case("A-2", None), case("A-3", "release,scripted:x")
        w.fn = uat.app_prefs
        told = uat.debug_problems([a, b, w], {"A-2"})
        self.assertEqual(["A-1", "A-2", "A-3"], [t.split(":")[0] for t in told])
        self.assertEqual([], uat.debug_problems([a, b], {"A-1"}))


class SettledKeyboardTest(unittest.TestCase):
    def test_a_key_read_off_the_screen_as_the_keyboard_slides_is_read_again(self):
        # KB-72: g at y 2466 of 2340 among keys in place, so its tap went nowhere
        def shown(y):
            key = lambda t, x, y: f'<node class="View" clickable="true" text="{t}" bounds="[{x},{y}][{x + 100},{y + 170}]"/>'  # noqa: E731
            return uat.Screen('<hierarchy><node class="V" package="%s" resource-id="x/inputArea" bounds="[0,1400][1080,2340]">'
                              '<node class="V" package="%s" resource-id="x/keyboard_view" bounds="[0,1494][1080,2196]">%s%s</node></node></hierarchy>'
                              % (uat.PKG, uat.PKG, key("f", 390, 1672), key("g", 490, y)))
        d = uat.Device.__new__(uat.Device)
        d._kb_at, d._keys = None, None
        screens = [shown(1672), shown(1672), shown(2381), shown(1672)]
        d.screen = lambda: screens.pop(0) if len(screens) > 1 else screens[0]
        with mock.patch.object(uat.time, "sleep"):
            self.assertEqual((540, 1757), d.keys(refresh=True)["g"])
            self.assertEqual((540, 1757), d.keys(refresh=True)["g"])


class ElsewhereTest(unittest.TestCase):
    @unittest.skipUnless(importlib.util.find_spec("PIL"), "needs Pillow")
    def test_elsewhere_does_not_replace_what_a_build_ran_nor_its_shots(self):
        out = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, out, True)
        from PIL import Image
        a, b = case("A-1", "debug:x"), case("A-2", "jvm:x")
        with mock.patch.object(uat, "OUT", out), mock.patch("builtins.print"):
            with mock.patch.object(uat, "BUILD", "debug"):
                run = uat.Run("r", ["A-1", "A-2"])
                run.add_shot(a, Image.new("RGB", (1, 1)), "")
                run.record(a, "通过", "seen", "5554", 1)
                run.record(b, "在别处跑", "JVM", "5554", 0)
            with mock.patch.object(uat, "BUILD", "release"):
                run = uat.Run("r", ["A-1", "A-2"])
                run.record(a, "在别处跑", "debug 包", "5554", 0)
                run.record(b, "在别处跑", "JVM", "5554", 0)
            again = uat.Run("r", [])
            self.assertEqual(("通过", "seen", "debug"), (*again.results["A-1"][:2], uat.build_ran(again.results["A-1"])))
            self.assertEqual("在别处跑", again.results["A-2"][0])
            self.assertEqual({"A-1", "A-2"}, run.away)
            self.assertEqual(["A-1"], [x[0] for x in again.shots])
            self.assertTrue(os.path.exists(os.path.join(out, "r", "A-1-1.png")))
            run = uat.Run("r", ["A-1"])   # run again: the old shot goes
            run.record(a, "失败", "x", "5554", 1)
            self.assertEqual(([], False), (run.shots, os.path.exists(os.path.join(out, "r", "A-1-1.png"))))
            self.assertEqual(["通过", "失败"], [x["state"] for x in run.results["A-1"][4]])


class ResultsFileTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.dir, "runs"))
        dev = mock.MagicMock()
        dev.return_value.sh.return_value = "29\n"
        for p in (mock.patch.object(uat, "OUT", self.dir), mock.patch.object(uat, "UAT", self.dir),
                  mock.patch.object(uat, "Device", dev)):
            p.start()
            self.addCleanup(p.stop)

    def test_the_device_line_names_the_api_level_the_run_had(self):
        # youmo29 (Android 10) was recorded as android-36
        p = uat.write_results(uat.Run("r", []), {}, "v", ["5554"], 1, [])
        with open(p, encoding="utf-8") as f:
            self.assertIn("android-29 google_apis", f.read().splitlines()[2])

    def test_a_record_of_two_builds_says_which_each_case_ran_on(self):
        for build, cid in (("release", "A-1"), ("debug", "A-2")):
            with mock.patch.object(uat, "BUILD", build), contextlib.redirect_stdout(io.StringIO()):
                run = uat.Run("r", [cid])
                run.record(SimpleNamespace(id=cid), "通过", "", "5554", 1)
                p = uat.write_results(run, {}, "v", ["5554"], 1, [], voice=False)
                with open(p, encoding="utf-8") as f:
                    text = f.read()
                if build == "release":
                    self.assertNotIn("| 包 |", text)
        self.assertIn("release（io.github.sraw.youmo）跑 1 条、debug（io.github.sraw.youmo.debug）跑 1 条，v，文字包", text)
        self.assertIn("| A-1 | release | 通过 |", text)
        self.assertIn("| A-2 | debug | 通过 |", text)

    def test_the_device_line_closes_its_bracket_then_goes_on(self):
        # dropping a clause left "{ABI}，）1080×2340": a comma before the bracket, none after it
        p = uat.write_results(uat.Run("r", []), {}, "v", ["5554"], 1, [])
        with open(p, encoding="utf-8") as f:
            dev = f.read().splitlines()[2]
        self.assertIn(f"google_apis {uat.ABI}），1080×2340，", dev)
        self.assertNotIn("，）", dev)

    @unittest.skipUnless(importlib.util.find_spec("PIL"), "needs Pillow")
    def test_sheets_are_made_with_neither_font_on_the_host(self):
        # a host without the fonts crashed here and the whole run's results were lost
        with mock.patch.object(uat, "FONT", None), mock.patch.object(uat, "FONT_LATIN", None):
            self.assertEqual([], uat.build_sheets(uat.Run("r", []), {}))


class ClipMicTest(unittest.TestCase):
    def device(self, states, idle="on=true talking=false playing=false queued="):
        d = uat.Device.__new__(uat.Device)
        d.calls = []

        def sh(cmd):
            d.calls.append(cmd)
            method = re.search(r"--method (\w+)", cmd).group(1)
            st = states.pop(0) if method == "state" and states else idle
            return "Result: Bundle[{state=%s}]\n" % st
        d.sh = sh
        return d

    def test_clip_call_reads_the_state_line(self):
        d = self.device(["on=true talking=true playing=true queued=a.wav,800ms"])
        self.assertEqual("on=true talking=true playing=true queued=a.wav,800ms", d.clip_call("state"))
        self.assertIn("content call --uri content://%s.voiceclip --method state" % uat.PKG, d.calls[0])

    def test_clip_call_with_no_state_is_blocked(self):
        d = uat.Device.__new__(uat.Device)
        d.sh = lambda cmd: "Error while accessing provider"
        with self.assertRaises(uat.Blocked):
            d.clip_call("state")

    def test_done_once_nothing_is_queued_and_nothing_plays_or_no_talk_is_on(self):
        self.assertTrue(uat.clips_done("on=true talking=true playing=false queued="))
        self.assertTrue(uat.clips_done("on=true talking=false playing=true queued="))
        self.assertFalse(uat.clips_done("on=true talking=true playing=true queued="))
        self.assertFalse(uat.clips_done("on=true talking=false playing=false queued=b.wav"))

    def test_poll_waits_for_the_clips_time_then_the_app(self):
        d = self.device(["on=true talking=true playing=true queued=", "on=true talking=true playing=false queued="])
        p = uat.ClipPlay(d, 0)
        p.end = 0
        self.assertIsNone(p.poll())
        self.assertEqual(0, p.poll())
        p.end = time.time() + 60
        self.assertIsNone(p.poll())   # its time not passed: the app not even asked
        self.assertEqual(2, len(d.calls))

    def test_a_wait_that_times_out_kills_it(self):
        d = self.device([], idle="on=true talking=true playing=true queued=")
        p = uat.ClipPlay(d, 0)
        p.end = 0
        with mock.patch.object(uat.time, "sleep", lambda s: None), \
                self.assertRaises(uat.subprocess.TimeoutExpired):
            p.wait(0.01)
        self.assertEqual(["clear", "on"], [re.search(r"--method (\w+)", c).group(1) for c in d.calls[-2:]])

    def test_kill_from_a_finally_hides_no_failure_when_the_app_no_longer_answers(self):
        d = uat.Device.__new__(uat.Device)
        d.sh = lambda cmd: "Error while accessing provider"
        uat.ClipPlay(d, 0).kill()   # no Blocked over the case's own Fail

    def test_the_clips_time_counts_from_the_queueing(self):
        d = self.device([])
        self.assertEqual(100 + 2 + 0.2, uat.ClipPlay(d, 2, start=100).end)

    def test_a_queueing_alongside_with_no_state_line_is_blocked(self):
        d = uat.Device.__new__(uat.Device)
        d.adb = lambda *a, **k: ""
        with self.assertRaises(uat.Blocked):
            d.say([800], wait=False, alongside="sleep 1")

    def test_clip_mic_clears_before_it_turns_on(self):
        d = self.device([])
        d._clips_in = {"a"}
        d.clip_mic()
        self.assertEqual(["state", "clear", "on"], [re.search(r"--method (\w+)", c).group(1) for c in d.calls])
        self.assertEqual({"a"}, d._clips_in)


class ScreenBackTest(unittest.TestCase):
    def device(self, out):
        d = uat.Device.__new__(uat.Device)
        d.calls, d.rot, d._keys, d._kb_at, d.port = [], 1, "keys", "at", 5574

        def sh(cmd):
            d.calls.append(cmd)
            return out if cmd.startswith("wm size;") else ""
        d.sh = sh
        return d

    def test_a_case_left_resized_puts_the_screen_back(self):
        d = self.device("Physical size: 1080x2340\nOverride size: 2340x1080\nPhysical density: 440\n")
        uat.screen_back(d)
        self.assertEqual("wm size reset; wm density reset", d.calls[-1])
        self.assertEqual((0, None, None), (d.rot, d._keys, d._kb_at))

    def test_the_devices_own_screen_is_left_alone(self):
        d = self.device("Physical size: 1080x2340\nPhysical density: 440\n")
        uat.screen_back(d)
        self.assertEqual(1, len(d.calls))

    def test_run_case_puts_the_screen_back_however_the_case_ends(self):
        d = self.device("Physical size: 1080x2340\nOverride density: 320\n")
        def fn(_):
            raise uat.Fail("x")
        c = SimpleNamespace(id="X-1", visual=False, fn=fn, unmet=lambda d: None)
        run = SimpleNamespace(started=lambda *a: None, record=lambda *a: None)
        with mock.patch.object(uat, "stepped", lambda d, e: str(e)):
            uat.run_case(d, c, run)
        self.assertIn("wm size reset; wm density reset", d.calls)

    def test_a_case_not_run_here_asks_the_screen_nothing(self):
        # a hundred-odd jvm/voice/release cases each cost a wm round trip for nothing
        d = self.device("Physical size: 1080x2340\n")
        def fn(_):
            raise AssertionError("not run")
        c = SimpleNamespace(id="X-1", visual=False, fn=fn, unmet=lambda d: (uat.Elsewhere, "jvm"))
        run = SimpleNamespace(started=lambda *a: None, record=lambda *a: None)
        self.assertEqual("在别处跑", uat.run_case(d, c, run))
        self.assertEqual([], d.calls)


class ClearAndPacksTest(unittest.TestCase):
    """the reset's data clearing and the packs' import: a failure blocks the case, not the device's thread"""

    def device(self, answer):
        d = uat.Device.__new__(uat.Device)
        d.calls, d.case, d.serial = [], None, "emulator-5556"

        def sh(cmd):
            d.calls.append(cmd)
            return answer(cmd)
        d.sh = sh
        d.adb = lambda *a, **kw: ""
        return d

    def test_a_clearing_that_did_not_finish_is_blocked(self):
        d = self.device(lambda cmd: "rm: Permission denied\n" if cmd.startswith("run-as") else "")
        with mock.patch.object(uat, "BUILD", "debug"), self.assertRaises(uat.Blocked):
            uat.clear_keeping_packs(d)

    def test_a_clearing_resets_the_microphone_flags_and_the_app_language(self):
        d = self.device(lambda cmd: "cleared\nwrote\n" if "run-as" in cmd else "")
        with mock.patch.object(uat, "BUILD", "debug"):
            uat.clear_keeping_packs(d)
        self.assertIn("clear-permission-flags", d.calls[0])
        # and the guide written as gone through: a cleared app keeping its packs is otherwise an upgrade
        self.assertTrue(any("youmo-uat-prefs.xml" in c and "cp " in c for c in d.calls))
        self.assertIn("set-app-locales", d.calls[0])

    def test_a_pack_not_imported_inside_a_case_blocks_it(self):
        d = self.device(lambda cmd: "Result: Bundle[{result=refused:bad}]" if "--method import" in cmd
                        else "Result: Bundle[{text=missing}]")
        d.case = object()
        ok = SimpleNamespace(returncode=0, stdout="", stderr="")
        with mock.patch.object(uat, "BUILD", "debug"), \
                mock.patch.object(uat, "pack_files", return_value={"text": (__file__, 2)}), \
                mock.patch.object(uat.subprocess, "run", return_value=ok), \
                self.assertRaises(uat.Blocked):
            uat.import_packs(d, voice=False)

    def test_no_pack_built_inside_a_case_blocks_it_outside_stops(self):
        d = self.device(lambda cmd: "")
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp):
            with self.assertRaises(SystemExit):
                uat.import_packs(d)
            d.case = object()
            with self.assertRaises(uat.Blocked):
                uat.import_packs(d)

    def test_a_stop_on_a_devices_thread_before_its_first_case_blocks(self):
        d = SimpleNamespace(case=None)
        out = []

        def on_thread():
            try:
                uat.stop(d, "no pack")
            except BaseException as e:
                out.append(e)
        t = threading.Thread(target=on_thread)
        t.start()
        t.join()
        self.assertIsInstance(out[0], uat.Blocked)

    def test_a_release_run_says_it_ignores_voice_fun(self):
        err = io.StringIO()
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp), \
                mock.patch.object(uat, "BUILD", "release"), mock.patch.object(uat, "Device"), \
                mock.patch.object(uat, "HTTP_PORT", uat.HTTP_PORT), contextlib.redirect_stderr(err), \
                self.assertRaises(SystemExit):
            uat.run_on(SimpleNamespace(no_voice=False, voice_fun=True), [], [5554])
        self.assertIn("--voice-fun ignored", err.getvalue())

    def test_a_pack_already_at_the_builds_version_is_not_copied_again(self):
        sha = uat.file_sha256(__file__)
        d = self.device(lambda cmd: f"{sha} g1-1\n" if cmd.startswith("cat ")
                        else "g1-1\n" if cmd.startswith("run-as ") else "Result: Bundle[{text=v2}]")
        with mock.patch.object(uat, "BUILD", "debug"), \
                mock.patch.object(uat, "pack_files", return_value={"text": (__file__, 2)}), \
                mock.patch.object(uat.subprocess, "run") as run:
            uat.import_packs(d, voice=False)
        run.assert_not_called()

    def test_the_basic_voice_pack_of_the_same_version_is_not_taken_for_the_enhanced_one(self):
        sha = uat.file_sha256(__file__)
        ok = SimpleNamespace(returncode=0, stdout="", stderr="")
        for state, copies in (("v1", 1), ("v1:fun", 0)):
            with self.subTest(state):
                d = self.device(lambda cmd: f"{sha} g1-1\n" if cmd.startswith("cat ")
                                else "g1-1\n" if cmd.startswith("run-as ")
                                else "Result: Bundle[{result=imported:voice:v1}]" if "--method import" in cmd
                                else "Result: Bundle[{voice=%s}]" % state)
                with mock.patch.object(uat, "BUILD", "debug"), \
                        mock.patch.object(uat, "pack_files", return_value={"voice": (__file__, 1)}), \
                        mock.patch.object(uat.subprocess, "run", return_value=ok) as run:
                    uat.import_packs(d, voice_fun=True)
                self.assertEqual(copies, run.call_count)

    def test_a_pack_imported_by_hand_since_the_mark_is_imported_again(self):
        # another file of the same version was imported since (a new generation); kept, the run would test that pack
        sha = uat.file_sha256(__file__)
        rows = ((f"{sha} g1-1", "g2-1", "imported by hand after the runner's import: another generation"),
                (sha, "g2-1", "a mark of the runner before generations were marked, a hand import after it"))
        for mark, generation, why in rows:
            with self.subTest(why):
                d = self.device(lambda cmd: mark + "\n" if cmd.startswith("cat ")
                                else generation + "\n" if cmd.startswith("run-as ")
                                else "Result: Bundle[{result=imported:text:v2}]" if "--method import" in cmd
                                else "Result: Bundle[{text=v2}]")
                ok = SimpleNamespace(returncode=0, stdout="", stderr="")
                with mock.patch.object(uat, "BUILD", "debug"), \
                        mock.patch.object(uat, "pack_files", return_value={"text": (__file__, 2)}), \
                        mock.patch.object(uat.subprocess, "run", return_value=ok) as run:
                    uat.import_packs(d, voice=False)
                run.assert_called_once()

    def test_a_generation_not_readable_after_an_import_is_said(self):
        # the mark is then "<sha> ", which never matches: each run copies the pack over adb again, said once a run
        d = self.device(lambda cmd: "" if cmd.startswith(("cat ", "run-as "))
                        else "Result: Bundle[{result=imported:text:v2}]" if "--method import" in cmd
                        else "Result: Bundle[{text=v2}]")
        ok = SimpleNamespace(returncode=0, stdout="", stderr="")
        out = io.StringIO()
        with mock.patch.object(uat, "BUILD", "debug"), \
                mock.patch.object(uat, "pack_files", return_value={"text": (__file__, 2)}), \
                mock.patch.object(uat.subprocess, "run", return_value=ok), contextlib.redirect_stdout(out):
            uat.import_packs(d, voice=False)
        self.assertIn("text pack's generation not readable", out.getvalue())

    def test_a_run_takes_a_gates_emulator_dropping_its_mark(self):
        # a run on a gate's kept device makes it the run's, so a later gate refuses it instead of killing it
        d = self.device(lambda cmd: "1\n" if cmd.startswith("getprop") else "")
        stop = RuntimeError("past the devices")
        with mock.patch.object(uat, "BUILD", "debug"), mock.patch.object(uat, "Device", return_value=d), \
                mock.patch.object(uat, "ours"), mock.patch.object(uat, "need_root"), mock.patch.object(uat, "install"), \
                mock.patch.object(uat, "version", side_effect=stop), mock.patch.object(uat, "HTTP_PORT", 8000):
            d.adb = lambda *a, **k: None
            with self.assertRaises(RuntimeError):
                uat.run_on(SimpleNamespace(no_voice=True), [], ["5560"])
        self.assertIn(f"rm -f {uat.GATE_MARK}", d.calls)

    def test_a_pack_rebuilt_at_the_same_version_is_imported_and_marked(self):
        # the build's pack has another file than the one last imported: same version, new content
        d = self.device(lambda cmd: "0" * 64 + " g1-1\n" if cmd.startswith("cat ")
                        else "g3-1\n" if cmd.startswith("run-as ")
                        else "Result: Bundle[{result=imported:text:v2}]" if "--method import" in cmd
                        else "Result: Bundle[{text=v2}]")
        ok = SimpleNamespace(returncode=0, stdout="", stderr="")
        with mock.patch.object(uat, "BUILD", "debug"), \
                mock.patch.object(uat, "pack_files", return_value={"text": (__file__, 2)}), \
                mock.patch.object(uat.subprocess, "run", return_value=ok) as run:
            uat.import_packs(d, voice=False)
        run.assert_called_once()
        self.assertTrue(any(f"{uat.file_sha256(__file__)} g3-1" in c and "text.sha256" in c for c in d.calls))


class PlugTest(unittest.TestCase):
    def device(self, plugged, nav_on):
        d = mock.Mock()
        d.kb_plugged.return_value = plugged
        d.sh.side_effect = lambda c: (f"[x] com.android.internal.systemui.navbar.{nav_on}\n"
                                      if c.startswith("cmd overlay list") else "")
        return d

    def enabled(self, d):
        return [a.args[0] for a in d.sh.call_args_list if "enable-exclusive" in a.args[0]]

    def test_a_keyboard_already_plugged_still_gets_gesture_nav(self):
        d = self.device(True, "threebutton")
        with mock.patch.object(uat.time, "sleep"):
            uat.plug(d, "B0-实体")
        d.kb.assert_not_called()
        self.assertEqual(1, len(self.enabled(d)))
        self.assertIn("gestural", self.enabled(d)[0])

    def test_the_nav_is_set_even_when_the_keyboard_fails(self):
        d = self.device(True, "gestural")
        d.kb.side_effect = uat.Blocked("no")
        with mock.patch.object(uat.time, "sleep"), self.assertRaises(uat.Blocked):
            uat.plug(d, "B0")
        self.assertIn("threebutton", self.enabled(d)[0])

    def test_nothing_to_change_changes_nothing(self):
        d = self.device(False, "threebutton")
        with mock.patch.object(uat.time, "sleep") as sleep:
            uat.plug(d, "B0")
        self.assertEqual([], self.enabled(d))
        sleep.assert_not_called()


class EngineProbeTest(unittest.TestCase):
    """UAT_G12: RustEngineProbe's Bundle read, and a case whose engine did not load or map blocked (G12)"""

    ANSWER = ("Result: Bundle[{panics=0, failed=none, remakes=0, kernel=MLAL, busy=0, enginePanics=0, "
              "mapped=engine/charinfo.data,engine/english.data,engine/pinyin.data,engine/sentence-model-large.safetensors,"
              "engine/sentence-model.safetensors,engine/stroke.data}]")

    def device(self, answer):
        return SimpleNamespace(sh=lambda cmd: answer)

    def test_the_bundle_is_read_with_commas_inside_a_value(self):
        got = uat.engine_probe(self.device(self.ANSWER))
        self.assertEqual(got["failed"], "none")
        self.assertEqual(got["remakes"], "0")
        self.assertEqual(len(got["mapped"].split(",")), 6)

    def test_no_answer_blocks(self):
        with self.assertRaises(uat.Blocked):
            uat.engine_probe(self.device("Error: no provider"))

    def test_a_loaded_engine_with_its_files_passes_others_block(self):
        with mock.patch.object(uat, "G12", True):
            uat.engine_check(self.device(self.ANSWER))
            with self.assertRaises(uat.Blocked):
                uat.engine_check(self.device(self.ANSWER.replace("engine/stroke.data", "x")))
            with self.assertRaises(uat.Blocked):
                uat.engine_check(self.device(self.ANSWER.replace(
                    "failed=none", "failed=java.lang.UnsatisfiedLinkError: dlopen failed, library not found")))
        with mock.patch.object(uat, "G12", False):
            uat.engine_check(self.device("anything"))


class BoardRecordTest(unittest.TestCase):
    """UAT_BOARD: a case's recording asked of the debug build and pulled under the case's id"""

    def test_stop_pulls_the_file_named_for_the_case(self):
        d = mock.Mock()
        d.sh.return_value = "Result: Bundle[{bytes=12, path=/data/user/0/p/files/board/PY-01.board}]"
        d.adb.return_value = b"board 1.0\n"
        with tempfile.TemporaryDirectory() as out, mock.patch.object(uat, "BUILD", "debug"):
            dest = uat.board_record(d, "stop", "PY 01", out=out)
            self.assertEqual(os.path.join(out, "PY_01.board"), dest)
            with open(dest, "rb") as f:
                self.assertEqual(b"board 1.0\n", f.read())
        self.assertIn("--method stop --arg PY_01", d.sh.call_args[0][0])
        self.assertIn("cat /data/user/0/p/files/board/PY-01.board", d.adb.call_args[0][1])

    def test_a_long_id_is_cut_to_what_the_provider_takes(self):
        d = mock.Mock()
        d.sh.return_value = "Error: name refused"
        with tempfile.TemporaryDirectory() as out, mock.patch.object(uat, "BUILD", "debug"):
            self.assertIsNone(uat.board_record(d, "stop", "x" * 80, out=out))
        self.assertIn("--arg " + "x" * 64, d.sh.call_args[0][0])
        self.assertNotIn("x" * 65, d.sh.call_args[0][0])

    def test_nothing_without_a_directory_or_on_a_release_build(self):
        d = mock.Mock()
        self.assertIsNone(uat.board_record(d, "start"))
        with mock.patch.object(uat, "BUILD", "release"):
            self.assertIsNone(uat.board_record(d, "start", out="/nowhere"))
        d.sh.assert_not_called()


# case bodies for PlatformsTest's scan: only their source is read
def _neutral_body(d):
    d.type("nihao")
    if "你好" not in d.cands():
        raise uat.Fail("没有你好")
    d.space()
    d.expect_field("你好")


def _shell_body(d):
    d.sh("settings put system user_rotation 1")
    d.type("nihao")


def _helper_body(d):
    uat.switch_im_helper(d)


def _alias_body(d):
    dev = d
    dev.type("a")


def _android_args_body(d):
    d.type("nihao")
    d.pick(1, 0.3)


class PlatformsTest(unittest.TestCase):
    """one driver interface for the three platforms; a case runs on iOS and HarmonyOS only when tagged, and a
    tagged case uses that interface alone"""

    def plat_case(self, fn, platforms="android,ios,harmony", needs=None, base="B0"):
        with mock.patch.dict(uat.CASES, clear=True):
            uat.case("XP-01", base=base, needs=needs, platforms=platforms)(fn)
            return uat.CASES["XP-01"]

    def test_a_case_runs_on_android_alone_unless_tagged(self):
        with mock.patch.dict(uat.CASES, clear=True):
            uat.case("XP-01")(_neutral_body)
            self.assertEqual(("android",), uat.CASES["XP-01"].platforms)

    def test_a_tag_names_the_platforms_it_runs_on(self):
        self.assertEqual(("android", "ios", "harmony"), self.plat_case(_neutral_body).platforms)

    def test_an_unknown_platform_is_refused(self):
        with self.assertRaises(ValueError):
            self.plat_case(_neutral_body, platforms="android,windows")

    def test_the_android_device_is_a_driver_for_android(self):
        self.assertTrue(issubclass(uat.Device, uat.Driver))
        self.assertEqual("android", uat.Device.platform)
        # not one step left to the base, which would block every case on Android
        self.assertEqual([], [s for s in uat.DRIVER_STEPS if s not in vars(uat.Device)])

    def test_the_android_device_opens_a_field_on_the_test_page(self):
        d = uat.Device("5556")
        with mock.patch.object(d, "open_page") as page:
            d.open_field("chat")
        page.assert_called_once_with("chat")

    def test_ios_and_harmony_drivers_block_every_step_saying_which_platform(self):
        for cls, name in ((uat.IosDriver, "iOS"), (uat.HarmonyDriver, "鸿蒙")):
            d = cls("x")
            for step in (lambda: d.type("a"), lambda: d.press("space"), lambda: d.cands(), lambda: d.pick(1),
                         lambda: d.preedit(), lambda: d.field_text(), lambda: d.clear(), lambda: d.shot(),
                         lambda: d.open_field("text")):
                with self.subTest(cls.__name__), self.assertRaises(uat.Blocked) as e:
                    step()
                self.assertIn(name, str(e.exception))

    def test_a_case_not_tagged_for_the_platform_runs_elsewhere(self):
        c = self.plat_case(_neutral_body, platforms=None)
        unmet = c.unmet(uat.IosDriver("x"))
        self.assertIs(uat.Elsewhere, unmet[0])
        self.assertIn("android", unmet[1])

    def test_a_tagged_case_runs_on_each_platform_it_names(self):
        c = self.plat_case(_neutral_body)
        self.assertIsNone(c.unmet(uat.IosDriver("x")))
        self.assertIsNone(c.unmet(SimpleNamespace(platform="android", voice=True)))

    def test_a_case_using_the_interface_alone_is_neutral(self):
        self.assertEqual([], uat.not_neutral(self.plat_case(_neutral_body)))

    def test_an_android_call_makes_a_case_not_neutral(self):
        self.assertEqual(["d.sh"], uat.not_neutral(self.plat_case(_shell_body)))

    def test_handing_the_driver_on_makes_a_case_not_neutral(self):
        for fn in (_helper_body, _alias_body):
            with self.subTest(fn.__name__):
                self.assertEqual(["d handed on"], uat.not_neutral(self.plat_case(fn)))

    def test_a_step_called_with_arguments_drivers_does_not_take_is_not_neutral(self):
        # Device.pick's second is s=, the other drivers' after=: 0.3 would be a Screen on Android
        self.assertEqual(["d.pick's arguments"], uat.not_neutral(self.plat_case(_android_args_body)))
        with self.assertRaises(TypeError):
            uat.IosDriver("x").pick(1, 0.3)

    def test_a_settings_baseline_or_a_needs_is_not_neutral(self):
        self.assertEqual(["base B0-设置"], uat.not_neutral(self.plat_case(_neutral_body, base="B0-设置")))
        self.assertEqual(["needs jvm:x"], uat.not_neutral(self.plat_case(_neutral_body, needs="jvm:x")))

    def test_a_tagged_case_that_is_not_neutral_is_a_problem(self):
        cases = [self.plat_case(_shell_body), self.plat_case(_neutral_body), self.plat_case(_shell_body, platforms=None)]
        self.assertEqual(["XP-01: tagged platforms=android,ios,harmony but not platform-neutral: d.sh"],
                         uat.platform_problems(cases))

    def test_a_manual_case_tagged_for_two_platforms_is_no_problem(self):
        cases = [self.plat_case(_neutral_body, platforms="ios,harmony", needs="manual:x"),
                 # HarmonyOS's own script, iOS's side told by its tests
                 self.plat_case(_shell_body, platforms="ios,harmony", needs="harmony:x"),
                 self.plat_case(_neutral_body, platforms="ios,harmony", needs="jvm:x")]
        self.assertEqual(["XP-01: tagged platforms=ios,harmony but not platform-neutral: needs jvm:x"],
                         uat.platform_problems(cases))

    def test_counts_say_how_many_device_cases_run_on_every_platform(self):
        n, _ = uat.tally({"PY-01": None, "PY-02": None, "PY-03": "jvm:X"}, {"PY-01": "P0", "PY-02": "P0", "PY-03": "P1"},
                         {"PY-03"}, everywhere={"PY-01"})
        self.assertEqual(1, n["everywhere"])
        self.assertIn("1 条标了三个平台都跑", uat.counts_line(n))

    def test_untagged_neutral_device_cases_are_offered_to_tag_p0_first(self):
        cases = [uat.Case(_neutral_body, "PY-02", "B0", "text", False, False, False, None),
                 uat.Case(_neutral_body, "EN-01", "B0-英文", "text", False, False, False, None),
                 uat.Case(_shell_body, "PY-03", "B0", "text", False, False, False, None),
                 uat.Case(_neutral_body, "PY-04", "B0", "text", False, False, False, None,
                          platforms=("android", "ios", "harmony"))]
        self.assertEqual([("P0", "PY-02"), ("P1", "EN-01")],
                         uat.neutral_candidates(cases, {"PY-02": "P0", "EN-01": "P1", "PY-03": "P0", "PY-04": "P0"}))


class FakeDialog:
    """a phone whose screens are dumped in turn, the last again and again: each has the dialog's 确定 or not"""
    wait = uat.Device.wait

    def __init__(self, *shown):
        self.shown, self.taps = list(shown), []

    def screen(self):
        there = self.shown.pop(0) if len(self.shown) > 1 else self.shown[0]
        b = SimpleNamespace(rid="button1", c=(1, 2), text="确定", pkg=uat.PKG)
        return SimpleNamespace(nodes=[b] if there else [])

    def tap(self, at, after=0):
        self.taps.append(at)


class DialogOkTest(unittest.TestCase):
    def ok(self, d):
        # waits that do not wait, the clock going on
        now = iter(range(10_000))
        with mock.patch.object(uat.time, "sleep", lambda s: None), mock.patch.object(uat.time, "time", lambda: next(now)):
            uat.script("13-words").ok(d)

    def test_a_dump_without_the_dialog_is_not_a_dialog_closed(self):
        d = FakeDialog(False, True, False)
        self.ok(d)
        self.assertEqual([(1, 2)], d.taps)

    def test_no_dialog_at_all_blocks_the_case(self):
        with self.assertRaises(uat.Blocked):
            self.ok(FakeDialog(False))

    def test_a_dialog_that_stays_blocks_the_case(self):
        with self.assertRaises(uat.Blocked):
            self.ok(FakeDialog(True))


class FakeLoop:
    """the XCUITest command loop's stand-in: records each command; answers from [answers] by op (a list: one
    answer per call, the last repeated; a callable: called with the command's arguments)"""

    def __init__(self, **answers):
        self.calls, self.answers = [], answers

    def call(self, op, **args):
        self.calls.append((op, args))
        a = self.answers.get(op)
        if callable(a):
            return a(**args)
        if isinstance(a, list):
            return a.pop(0) if len(a) > 1 else a[0]
        return a

    def taps(self):
        return [i for op, args in self.calls if op in ("tap", "taps") for i in (args["ids"] if op == "taps" else [args["id"]])]


class IosDriverTest(unittest.TestCase):
    """the iOS driver's steps as commands to the XCUITest loop, keys and candidates by their accessibility ids"""

    def driver(self, **answers):
        d = uat.IosDriver("UDID-1", loop=FakeLoop(**answers))
        return d, d.loop

    def test_typing_taps_each_keys_id_space_comma_and_period_by_name_in_one_command(self):
        d, loop = self.driver()
        d.type("ni h,.")
        self.assertEqual(["key-n", "key-i", "key-space", "key-h", "key-comma", "key-period"], loop.taps())
        self.assertEqual(1, len(loop.calls))

    def test_backspace_and_enter_tap_their_keys(self):
        d, loop = self.driver()
        d.bksp(2)
        d.enter()
        self.assertEqual(["key-backspace", "key-backspace", "key-enter"], loop.taps())

    def test_candidates_are_read_in_the_bars_order(self):
        d, _ = self.driver(list=[[["cand-10", "x"], ["cand-2", "b"], ["cand-0", "a"], ["cand-1", "c"]]])
        self.assertEqual(["a", "c", "b", "x"], d.cands())

    def test_reading_candidates_waits_for_the_bar_to_show(self):
        d, _ = self.driver(list=[[], [], [["cand-0", "你好"]]])
        with mock.patch.object(uat.time, "sleep"):
            self.assertEqual(["你好"], d.cands(timeout=5))

    def test_picking_by_position_counts_from_one(self):
        d, loop = self.driver(list=[[["cand-0", "你好"], ["cand-1", "拟好"]]])
        self.assertEqual("拟好", d.pick(2, after=0))
        self.assertEqual(["cand-1"], loop.taps())

    def test_picking_by_text_taps_the_candidate_showing_it(self):
        d, loop = self.driver(list=[[["cand-0", "你好"], ["cand-1", "拟好"]]])
        d.pick("拟好", after=0)
        self.assertEqual(["cand-1"], loop.taps())

    def test_picking_a_candidate_not_shown_fails(self):
        d, _ = self.driver(list=[[["cand-0", "你好"]]])
        with self.assertRaises(uat.Fail):
            d.pick("泥号", after=0)

    def test_the_field_text_is_the_fields_value(self):
        d, loop = self.driver(value="你好")
        self.assertEqual("你好", d.field_text())
        self.assertEqual(("value", {"id": "field"}), loop.calls[-1])

    def test_clearing_taps_backspace_until_the_field_and_the_bar_are_empty(self):
        d, loop = self.driver(value=["ab", "ab", "a", ""], list=[[["cand-0", "啊"]], []])
        d.clear()
        self.assertEqual(["key-backspace"] * 3, loop.taps())

    def test_settings_relaunch_the_app_with_them_as_its_engine_options(self):
        d, loop = self.driver()
        d.settings(swipe_right=True, key_swipes="@1\tfirst-up\nfull/i.right\ttext:右")
        op, args = loop.calls[-1]
        self.assertEqual("launch", op)
        options = args["args"][args["args"].index("-engineOptions") + 1]
        self.assertEqual("swipe_right=true,key_swipes=@1\tfirst-up\\nfull/i.right\ttext:右", options)
        with self.assertRaises(uat.Blocked):
            d.settings(key_swipes="a,b")

    def test_a_slide_drags_the_key_so_many_letter_widths(self):
        d, loop = self.driver()
        with mock.patch.object(uat.time, "sleep"):
            d.slide(" ", -0.5, 1)
        self.assertEqual(("drag", {"id": "key-space", "x": -0.5, "y": 1}), loop.calls[-1])

    def test_a_baseline_the_keyboard_has_not_got_blocks_naming_ios(self):
        d, loop = self.driver()
        with self.assertRaises(uat.Blocked) as e:
            d.reach("B0-语音", None)
        self.assertIn("iOS", str(e.exception))
        self.assertEqual([], loop.calls)

    def test_reaching_the_baseline_relaunches_the_app_with_nothing_learned(self):
        d, loop = self.driver()
        with mock.patch.object(d, "forget_learned") as forget:
            d.reach("B0", None)
        forget.assert_called_once()
        self.assertEqual(["terminate", "launch"], [op for op, _ in loop.calls])

    def test_the_apps_one_field_is_the_only_field_there(self):
        d, loop = self.driver()
        d.open_field("text")
        with self.assertRaises(uat.Blocked):
            d.open_field("chat")

    def test_a_board_recording_is_not_asked_of_ios(self):
        d, loop = self.driver()
        with mock.patch.object(uat, "BUILD", "debug"):
            self.assertIsNone(uat.board_record(d, "start", out="/nowhere"))
        self.assertEqual([], loop.calls)


class IosLoopTest(unittest.TestCase):
    """the files between uat.py and the XCUITest loop: <n>.cmd written, <n>.out read and both removed"""

    def answer(self, tmp, out):
        def swift():
            cmd = os.path.join(tmp, "1.cmd")
            while not os.path.exists(cmd):
                time.sleep(0.01)
            with open(cmd) as f:
                self.seen = json.load(f)
            with open(os.path.join(tmp, "1.out.tmp"), "w") as f:
                json.dump(out, f)
            os.rename(os.path.join(tmp, "1.out.tmp"), os.path.join(tmp, "1.out"))
        t = threading.Thread(target=swift, daemon=True)
        t.start()
        return t

    def test_a_command_is_answered_through_the_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            t = self.answer(tmp, {"value": [["cand-0", "你好"]]})
            got = uat.IosLoop(tmp, timeout=5).call("list", prefix="cand-")
            t.join()
            self.assertEqual([["cand-0", "你好"]], got)
            self.assertEqual({"op": "list", "prefix": "cand-"}, self.seen)
            self.assertEqual([], os.listdir(tmp))

    def test_an_error_answer_blocks_naming_ios(self):
        with tempfile.TemporaryDirectory() as tmp:
            t = self.answer(tmp, {"error": "no element key-q"})
            with self.assertRaises(uat.Blocked) as e:
                uat.IosLoop(tmp, timeout=5).call("tap", id="key-q")
            t.join()
            self.assertIn("iOS", str(e.exception))
            self.assertIn("key-q", str(e.exception))

    def test_no_answer_in_time_blocks(self):
        with tempfile.TemporaryDirectory() as tmp, self.assertRaises(uat.Blocked):
            uat.IosLoop(tmp, timeout=0.2).call("tap", id="key-n")


def _pass_body(d):
    return "ok"


class IosRunTest(unittest.TestCase):
    """an iOS run: one case after another on one simulator, each from its baseline afresh"""

    def run_cases(self, cases, reach=None):
        d = uat.IosDriver("UDID-1", loop=FakeLoop())
        run = mock.Mock()
        run.results = {}
        run.record.side_effect = lambda c, state, *a: run.results.__setitem__(c.id, (state,))
        with mock.patch.object(d, "reach", side_effect=reach) as r:
            uat.run_cases_on(d, cases, run)
        return run, r

    def test_each_case_tagged_for_ios_starts_from_its_baseline(self):
        cases = [uat.Case(_pass_body, "PY-01", "B0", None, "learn", False, False, None, platforms=uat.PLATFORMS),
                 uat.Case(_pass_body, "PY-02", "B0", None, False, False, False, None, platforms=uat.PLATFORMS)]
        run, reach = self.run_cases(cases)
        self.assertEqual(2, reach.call_count)
        self.assertEqual({"PY-01": ("通过",), "PY-02": ("通过",)}, run.results)

    def test_a_case_for_android_alone_is_recorded_elsewhere_untouched(self):
        cases = [uat.Case(_pass_body, "PY-03", "B0", None, False, False, False, None)]
        run, reach = self.run_cases(cases)
        reach.assert_not_called()
        self.assertEqual({"PY-03": ("在别处跑",)}, run.results)

    def test_a_baseline_not_reached_blocks_that_case_and_the_run_goes_on(self):
        cases = [uat.Case(_pass_body, "EN-02", "B0-英文", None, False, False, False, None, platforms=uat.PLATFORMS),
                 uat.Case(_pass_body, "PY-01", "B0", None, False, False, False, None, platforms=uat.PLATFORMS)]
        run, _ = self.run_cases(cases, reach=lambda base, page: base == "B0" or uat.IosDriver("x").reach(base, page))
        self.assertEqual("阻塞", run.results["EN-02"][0])
        self.assertEqual("通过", run.results["PY-01"][0])


class FakeHdc:
    """hdc's shell for the HarmonyOS driver: a layout (or several, one a read), the keys' log; records what it ran"""

    def __init__(self, layouts=None, log=""):
        self.layouts, self.log, self.ran = list(layouts or [{}]), log, []

    def sh(self, cmd):
        self.ran.append(cmd)
        return self.log if cmd.startswith("hilog") else ""

    def layout(self):
        return self.layouts.pop(0) if len(self.layouts) > 1 else self.layouts[0]

    def install(self, path):
        self.ran.append(f"install {path}")
        return "install bundle successfully."

    def clicks(self):
        return [tuple(int(v) for v in c.split()[-2:]) for c in self.ran if c.startswith("uitest uiInput click")]


def _bm_dump(build):
    """bm dump's lines on the keyboard's extension from the emulator, for a build signed by default or with AGC debug's profile"""
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "testdata", f"bm-dump-{build}.txt"), encoding="utf-8") as f:
        return f.read()


class _BmDumpHdc(FakeHdc):
    """FakeHdc whose bm dump is that build's"""

    def __init__(self, build, layouts=None, log=""):
        super().__init__(layouts, log)
        self.build = build

    def sh(self, cmd):
        if cmd.startswith("bm dump"):
            self.ran.append(cmd)
            return _bm_dump(self.build)
        return super().sh(cmd)


class FakeMethodsApp(FakeHdc):
    """the HarmonyOS app's pages down to 设置 → 输入法 → 输入法, tapped by where their nodes are"""

    def __init__(self, methods, group=True):
        super().__init__()
        self.methods, self.group, self.page, self.adding = methods, group, 0, False

    def ids(self):
        if self.page == 0:
            return ["open-settings"]
        if self.page == 1:
            return ["settings-cat-methods"] + ([] if self.group else ["settings-no-group"])
        if self.page == 2:
            return ["settings-methods"]
        rows = [f"method-{k}{m}" for m in self.methods for k in ("", "up-", "remove-")] + ["method-add"]
        return rows + ([f"method-add-{m}" for m in ("a", "b", "c", "d") if m not in self.methods] if self.adding else [])

    def layout(self):
        return _node("", "[0,0][9,9]", children=[_node(i, f"[0,{n}][0,{n}]") for n, i in enumerate(self.ids())])

    def sh(self, cmd):
        if cmd.endswith("Back"):
            self.page -= 1
        elif "click" in cmd:
            id = self.ids()[int(cmd.split()[-1])]
            verb, _, m = id.removeprefix("method-").partition("-")
            if self.page < 3:
                self.page += 1
            elif verb == "up":
                i = self.methods.index(m)
                self.methods[i - 1:i + 1] = [m, self.methods[i - 1]]
            elif verb == "remove":
                self.methods.remove(m)
            elif m:
                self.methods.append(m)
                self.adding = False
            else:
                self.adding = True
        return ""


def _node(id, bounds, text=None, children=(), **more):
    a = {"id": id, "bounds": bounds, **more}
    if text is not None:
        a["text"] = text
    return {"attributes": a, "children": list(children)}


def _harmony_layout(cands=(), field="", preedit=""):
    bar = [_node(f"cand-{i}", f"[{i * 100},1743][{i * 100 + 100},1877]", c) for i, c in enumerate(cands)]
    return _node("", "[0,0][1320,2856]", children=[
        _node("try-lines", "[84,1067][1236,1403]", field), _node("preedit", "[0,1671][1320,1743]", preedit),
        *bar, _node("keyboard", "[0,1877][1320,2699]")])


_HARMONY_KEYS_LOG = """12-08 13:56:19.875 1 1 I A05970/youmo: keys: 4
12-08 13:56:19.875 1 1 I A05970/youmo: key n=858,411,990,617
12-08 13:56:19.875 1 1 I A05970/youmo: key i=924,0,1056,206
12-08 13:56:19.875 1 1 I A05970/youmo: key space=449,617,858,822
12-08 13:56:19.875 1 1 I A05970/youmo: key backspace=1122,411,1320,617
"""
_HARMONY_RESET_LOG = _HARMONY_KEYS_LOG + "12-08 13:56:20.875 1 1 I A05970/youmo: uat: reset\n"
# the baseline's settings (句首自动大写 off) written by the uat build too
_HARMONY_RESET_LOG += "12-08 13:56:21.000 1 1 I A05970/youmo: uat: set\n"


class FakeImportApp(FakeHdc):
    """the HarmonyOS app's home page and the system's file picker, each tap on what is asked for a step on"""
    STEPS = ["导入文字包", "浏览", "我的手机", "Download", "uat-p.youmopack"]

    def __init__(self, state, said):
        super().__init__()
        self.state, self.said, self.at, self.sent, self.kept = state, said, 0, [], True

    def send(self, local, remote):
        self.sent.append(remote)

    def sh(self, cmd):
        if cmd.startswith("uitest uiInput click"):
            self.at += 1
        return "there" if cmd.startswith("ls ") and self.kept else super().sh(cmd)

    def layout(self):
        def node(id, text):
            return {"attributes": {"id": id, "text": text, "bounds": "[0,0][10,10]"}}
        if 0 < self.at < len(self.STEPS):
            return {"children": [node("", self.STEPS[self.at])]}
        return {"children": [node("pack-state", self.state), node("pack-import", self.STEPS[0])] +
                ([node("pack-said", self.said)] if self.at else [])}


class FakeReaderHdc:
    """a clock and the ScreenReader on it: its process comes `late` s after the switch and goes `late` s after it, at most 17"""

    def __init__(self, on=False, late=0, page=True):
        self.now, self.late, self.page = 0.0, (min(late, 17), late), page
        self.turns = [(-1e9, on)]

    def turn(self):
        self.turns.append((self.now, not self.turns[-1][1]))

    def running(self):
        return [on for t, on in self.turns if t + self.late[on] <= self.now][-1]

    def sh(self, cmd):
        if cmd.startswith("ps "):
            return "com.huawei.hmos.screenreader" if self.running() else ""
        if cmd.startswith("uinput -K"):
            self.now += 4
            self.turn()
        return ""


class HarmonyReaderTest(unittest.TestCase):
    """the ScreenReader is off after a case and before a run, however late its process comes and goes"""

    def reader(self, hdc):
        import harmony_reader

        class R(harmony_reader.Reader):
            def _page(self):
                if not hdc.page or hdc.running():
                    raise uat.Blocked("设置")

            def nodes(self):
                return [{"id": harmony_reader.SWITCH}, {"type": "Button", "text": "确认"}]

            def touch(self, a):
                if a.get("type") == "Button":
                    hdc.turn()
        clock = SimpleNamespace(time=lambda: hdc.now, sleep=lambda s: setattr(hdc, "now", hdc.now + s))
        self.enterContext(mock.patch.object(harmony_reader, "time", clock))
        return R(SimpleNamespace(hdc=hdc))

    def ends_off(self, hdc):
        hdc.now += 100
        self.assertFalse(hdc.running())

    def test_on_for_the_case_and_off_after_it(self):
        for on in (False, True):
            for late in (0, 3, 9, 17):
                with self.subTest(left_on=on, late=late):
                    hdc = FakeReaderHdc(on, late)
                    with self.reader(hdc):
                        self.assertTrue(hdc.running())
                    self.assertEqual(4 if on else 3, len(hdc.turns))
                    self.ends_off(hdc)

    def test_off_where_the_case_never_began(self):
        for hdc in (FakeReaderHdc(True, 3, page=False), FakeReaderHdc(False, 30)):
            with self.assertRaises(uat.Blocked):
                self.reader(hdc).__enter__()
            self.ends_off(hdc)


class HarmonyFaultsTest(unittest.TestCase):
    """a crash is put down to the case it happened in, and a fault log that cannot be read is no 'none'"""

    class Hdc(FakeHdc):
        """a device whose clock the cases move, its fault logs, and what breaks it"""

        def __init__(self):
            super().__init__()
            self.now, self.logs, self.broken = 20261220120000, [], None

        def sh(self, cmd):
            if self.broken == "hung" or (self.broken == "log" and uat.HARMONY_FAULTS in cmd):
                if self.broken == "hung":
                    raise uat.Blocked("hdc 两分钟没有应答")
                return "ls: /data/log/faultlog/faultlogger/: Permission denied"
            if cmd.startswith("date"):
                return f"{self.now}\n"
            if cmd.startswith("ls"):
                return "\n".join(self.logs + ["listed\n"])
            return "the stack" if cmd.startswith("head") else ""

        def crash(self, when, kind="jscrash"):
            self.logs.append(f"{kind}-{uat.HARMONY_BUNDLE}-20020075-{when}792.log")

    def run_cases(self, bodies, hdc=None, reach=None, ended=lambda: None, unmet=()):
        """the bodies as cases a minute apart, PY-01 and on: the run's results"""
        self.enterContext(mock.patch.object(uat, "OUT", self.enterContext(tempfile.TemporaryDirectory())))
        hdc = hdc or self.Hdc()
        d = uat.HarmonyDriver("x", hdc=hdc)

        def at(body):
            def fn(d):
                body(hdc)
                hdc.now += 100
            return fn
        cases = [uat.Case(at(b), f"PY-0{n}", "B0", None, False, False, False,
                          "harmonyunit:elsewhere" if f"PY-0{n}" in unmet else None, platforms=uat.PLATFORMS)
                 for n, b in enumerate(bodies, 1)]
        run = uat.Run("t", [c.id for c in cases], "harmony")
        with mock.patch.object(d, "reach", side_effect=reach), \
                mock.patch.object(uat.time, "sleep", side_effect=lambda s: ended()):
            uat.run_cases_on(d, cases, run)
        return run.results

    def states(self, results):
        return [r[0] for r in results.values()]

    def test_a_crash_logged_late_fails_the_case_it_happened_in(self):
        got = self.run_cases([lambda h: None, lambda h: h.crash(h.now - 50), lambda h: None])
        self.assertEqual(["失败", "通过", "通过"], self.states(got))
        self.assertIn("the stack", got["PY-01"][1])
        self.assertEqual("失败", got["PY-01"][4][-1]["state"])

    def test_a_crash_after_the_last_case_is_waited_for(self):
        hdc = self.Hdc()
        got = self.run_cases([lambda h: None, lambda h: None], hdc,
                             ended=lambda: hdc.logs or hdc.crash(20261220120130, "appfreeze"))
        self.assertEqual(["通过", "失败"], self.states(got))

    def test_a_last_look_that_fails_blocks_the_last_case(self):
        hdc = self.Hdc()

        def ended():
            hdc.broken = "log"
        got = self.run_cases([lambda h: None, lambda h: None], hdc, ended=ended)
        self.assertEqual(["通过", "阻塞"], self.states(got))
        self.assertIn("Permission denied", got["PY-02"][1])

    def test_a_device_that_has_gone_is_not_waited_for_case_after_case(self):
        ran = []

        def goes(h):
            h.broken = "hung"

        def tried(h):
            ran.append(1)
        got = self.run_cases([goes] + [tried] * 5)
        self.assertEqual(["阻塞"] * 6, self.states(got))
        self.assertEqual(3, len(ran))
        self.assertIn("没有应答", got["PY-06"][1])

    def test_a_device_back_after_three_cases_goes_on(self):
        hdc = self.Hdc()

        def goes(h):
            h.broken = "hung"
        real, asked = uat.Faults.gone, []

        def gone(faults):
            if faults.silent == 3:
                asked.append(1)
                hdc.broken = None
            return real(faults)
        with mock.patch.object(uat.Faults, "gone", gone):
            got = self.run_cases([goes] + [lambda h: None] * 4, hdc)
        self.assertEqual([1], asked)
        self.assertEqual("通过", got["PY-05"][0])

    def test_cases_not_run_here_are_not_counted_silent(self):
        hdc = self.Hdc()

        def goes(h):
            h.broken = "hung"

        def back(base, page):
            hdc.broken = None
        got = self.run_cases([goes] + [lambda h: None] * 4, hdc, back, unmet=("PY-02", "PY-03", "PY-04"))
        self.assertEqual("通过", got["PY-05"][0])
        self.assertEqual("在别处跑", got["PY-03"][0])

    def test_a_crash_on_the_way_to_the_baseline_fails_that_case(self):
        hdc = self.Hdc()

        def reach(base, page):
            hdc.crash(hdc.now)
            raise uat.Blocked("没有键盘")
        got = self.run_cases([lambda h: None], hdc, reach)
        self.assertEqual(["失败"], self.states(got))
        self.assertIn("没有键盘", got["PY-01"][1])

    def test_one_there_before_the_run_is_nobodys(self):
        hdc = self.Hdc()
        hdc.crash(20261219120000)
        self.assertEqual(["通过"], self.states(self.run_cases([lambda h: None], hdc)))

    def test_another_apps_is_nobodys(self):
        self.assertEqual(["通过"], self.states(self.run_cases([lambda h: h.logs.append(f"jscrash-com.other-1-{h.now}001.log")])))

    def test_a_log_that_cannot_be_read_blocks_the_cases_it_leaves_unknown(self):
        def breaks(h):
            h.broken = "log"
        got = self.run_cases([lambda h: None, breaks, lambda h: None])
        self.assertEqual(["通过", "阻塞", "阻塞"], self.states(got))
        self.assertIn("Permission denied", got["PY-02"][1])

    def test_read_again_it_tells_of_the_cases_between(self):
        def breaks(h):
            h.broken = "log"
            h.crash(h.now)

        def mends(h):
            h.broken = None
        self.assertEqual(["失败", "通过"], self.states(self.run_cases([breaks, mends])))

    def test_an_hdc_that_hangs_blocks_cases_and_the_run_goes_on(self):
        def hangs(h):
            h.broken = "hung"
            h.sh("ls")

        def mends(h):
            h.broken = None
        got = self.run_cases([hangs, mends, lambda h: None])
        self.assertEqual(["阻塞", "通过", "通过"], self.states(got))

    def test_the_run_does_not_begin_where_the_log_cannot_be_read(self):
        hdc = self.Hdc()
        hdc.broken = "log"
        with self.assertRaises(uat.Blocked):
            self.run_cases([lambda h: None], hdc)

    def test_a_hung_hdc_is_blocked(self):
        with mock.patch.object(uat.subprocess, "run", side_effect=uat.subprocess.TimeoutExpired("hdc", 120)), \
                self.assertRaises(uat.Blocked):
            uat.HdcShell("x").sh("ls")


class HarmonyDriverTest(unittest.TestCase):
    """the HarmonyOS driver: keys tapped at the places the keyboard logs, the bar and the field read by their ids"""

    def test_a_setting_at_the_bottom_edge_is_scrolled_up_before_it_is_tapped(self):
        class Page(FakeHdc):
            """设置 on a 2856 px screen, the row asked for showing only its top at the bottom edge (ST-316)"""
            top = 2780

            def sh(self, cmd):
                if cmd.startswith("uitest uiInput swipe"):
                    _, y1, _, y2, _ = map(int, cmd.split()[3:])
                    self.top -= y1 - y2
                return super().sh(cmd)

            def layout(self):
                rows = [_node("open-settings", "[0,100][9,200]"), _node("settings-cat-methods", "[0,300][9,400]")]
                if self.top < 2856:
                    rows.append(_node("settings-engine/Wubi/Hint", f"[112,{self.top}][1208,{min(self.top + 235, 2856)}]"))
                return _node("", "[0,0][1320,2856]", children=rows)

        # the module as well as its cases: one left loaded is not loaded again by a test that needs its cases
        with mock.patch.dict(uat.CASES, clear=True), mock.patch.dict(sys.modules), mock.patch.object(uat.time, "sleep"):
            uat.load_scripts(files=["14-settings.py"])
            app = Page()
            d = uat.HarmonyDriver("x", hdc=app)
            with mock.patch.object(d, "_back_home"):
                sys.modules["uat_14_settings"]._harmony_setting(d, "engine/Wubi/Hint")
            d._tap_node("settings-engine/Wubi/Hint")
        self.assertLess(app.clicks()[-1][1], 2856 * 0.85)

    def test_a_field_the_page_moved_from_under_the_tap_is_tapped_again(self):
        class Page(FakeHdc):
            """the page scrolls 300 px between the first look and the tap, which 网址 gets (PR-90)"""
            top, focused = 1190, None

            def layout(self):
                return _node("", "[0,0][1320,2856]", children=[
                    _node(id, f"[98,{self.top + y}][1222,{self.top + y + 200}]", focused=str(self.focused == id).lower())
                    for id, y in (("try-lines", 0), ("try-url", 300))])

            def sh(self, cmd):
                if cmd.startswith("uitest uiInput click"):
                    self.top = 890
                    y = int(cmd.split()[4]) - self.top
                    self.focused = "try-lines" if y < 200 else "try-url"
                return super().sh(cmd)
        app = Page()
        with mock.patch.object(uat.time, "sleep"):
            uat.HarmonyDriver("x", hdc=app).open_field("text")
        self.assertEqual(("try-lines", 2), (app.focused, len(app.clicks())))

    def test_a_pack_the_page_has_not_looked_for_yet_is_not_imported(self):
        app = FakeImportApp("", "导入失败：应用自带的文字包（v5）不比这个（v5）旧，不用导入")

        def sleep(_):
            app.state = "随应用自带，v5（331 MB）"
        with mock.patch.object(uat.time, "sleep"), mock.patch.object(uat.HarmonyDriver, "_scroll_to"):
            uat.time.sleep.side_effect = sleep
            uat.HarmonyDriver("x", hdc=app)._import_pack()
        self.assertEqual((0, []), (app.at, app.sent))

    def test_a_node_not_there_yet_is_waited_for(self):
        app = FakeHdc()
        looks = [{}, {}, _node("", "[0,0][1320,2856]", children=[_node("bar-more", "[10,10][20,20]")])]
        app.layout = lambda: looks.pop(0)
        with mock.patch.object(uat.time, "sleep"):
            uat.HarmonyDriver("x", hdc=app)._tap_node("bar-more")
        self.assertEqual([(15, 15)], app.clicks())

    def test_a_home_page_scrolled_to_its_field_is_not_left(self):
        class Home(FakeHdc):
            top, backs = -300, 0

            def layout(self):
                rows = [_node("try-lines", f"[98,{self.top + 1190}][1222,{self.top + 1490}]")]
                if self.top >= 0:
                    rows.append(_node("open-settings", "[1110,221][1264,375]"))
                return _node("", "[0,0][1320,2856]", children=rows)

            def sh(self, cmd):
                if "keyEvent Back" in cmd:
                    self.backs += 1
                if cmd.startswith("uitest uiInput swipe"):
                    self.top = 0
                return super().sh(cmd)
        app = Home()
        with mock.patch.object(uat.time, "sleep"):
            uat.HarmonyDriver("x", hdc=app)._back_home()
        self.assertEqual((0, 0), (app.top, app.backs))

    def test_the_text_pack_is_imported_where_the_app_has_none(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(uat.time, "sleep"):
            pack = os.path.join(d, "p.youmopack")
            open(pack, "w").close()
            with mock.patch.dict(os.environ, HARMONY_TEXT_PACK=pack):
                app = FakeImportApp("还没有文字包，导入后才能打字", "已导入文字包 v1")
                uat.HarmonyDriver("x", hdc=app)._import_pack()
                self.assertEqual((app.at, app.sent), (5, [f"{uat.HARMONY_DOWNLOAD}/uat-p.youmopack"]))
                app = FakeImportApp("还没有文字包，导入后才能打字", "已导入文字包 v1")
                app.kept = False
                with self.assertRaises(uat.Fail):   # an import never takes the user's own file
                    uat.HarmonyDriver("x", hdc=app)._import_pack()
                # Packs.ets's packLine
                for said in ("文字包 v1（311 MB）", "随应用自带，v4（328 MB）", "正在用导入的 v5（328 MB），应用自带 v4",
                             "随应用自带，v4（328 MB）。以前导入的用不上了，键盘下次打开时自动删掉",
                             "导入的 v5 打不开，正在用自带的 v4（328 MB），可以删掉导入的"):
                    with self.subTest(said):
                        there = FakeImportApp(said, "")
                        uat.HarmonyDriver("x", hdc=there)._import_pack()
                        self.assertEqual((there.at, there.sent), (0, []))
                with self.assertRaises(uat.Blocked):
                    uat.HarmonyDriver("x", hdc=FakeImportApp("文字包已损坏，请重新导入", "导入失败：空间不够"))._import_pack()

    def driver(self, layouts=None, log=_HARMONY_RESET_LOG):
        hdc = FakeHdc(layouts or [_harmony_layout()], log)
        return uat.HarmonyDriver("127.0.0.1:5557", hdc=hdc), hdc

    def test_the_permission_a_page_asks_for_is_refused_by_the_last_button(self):
        buttons = [{"attributes": {"id": f"permission_dialog_vertical_button_{i}", "bounds": f"[0,{t}][100,{t + 50}]"}}
                   for i, t in ((0, 100), (1, 200), (2, 300))]
        with mock.patch.object(uat.time, "sleep"):
            d, hdc = self.driver([{"children": buttons}])
            d._refuse_permission()
            self.assertEqual([(50, 325)], hdc.clicks())
            d, hdc = self.driver()
            d._refuse_permission()
            self.assertEqual([], hdc.clicks())

    def test_the_permission_sheet_asked_once_refused_is_answered_by_a_choice_and_its_button(self):
        rows = ("Allow this time only", "Allow all the time", "Deny", "Confirm")
        sheet = {"children": [{"attributes": {"text": t, "bounds": f"[0,{i * 100}][100,{i * 100 + 50}]"}} for i, t in enumerate(rows)]}
        with mock.patch.object(uat.time, "sleep"):
            d, hdc = self.driver([sheet])
            d._refuse_permission()
            self.assertEqual([(50, 225), (50, 325)], hdc.clicks())
            d, hdc = self.driver([sheet])
            self.assertTrue(d.answer_permission("始终允许", "Allow all the time"))
            self.assertEqual([(50, 125), (50, 325)], hdc.clicks())
            # the first dialog's own button is its answer
            d, hdc = self.driver([{"children": sheet["children"][:3]}])
            self.assertTrue(d.answer_permission("始终允许", "Allow all the time"))
            self.assertEqual([(50, 125)], hdc.clicks())

    def test_typing_taps_each_keys_middle_where_the_keyboard_canvas_is(self):
        d, hdc = self.driver()
        d.type("ni ")
        self.assertEqual([(924, 1877 + 514), (990, 1877 + 103), (653, 1877 + 719)], hdc.clicks())

    def test_backspace_taps_its_key(self):
        d, hdc = self.driver()
        d.bksp()
        self.assertEqual([(1221, 1877 + 514)], hdc.clicks())

    def test_a_key_the_keyboard_never_logged_blocks_naming_it_and_the_platform(self):
        d, _ = self.driver()
        with self.assertRaises(uat.Blocked) as e:
            d.type("q")
        self.assertIn("鸿蒙", str(e.exception))
        self.assertIn("q", str(e.exception))

    def test_key_lines_without_their_head_are_no_keys_yet(self):
        # the ring buffer dropped "keys:": the lines left may be several layouts' mixed
        log = "".join(ln + "\n" for ln in _HARMONY_KEYS_LOG.splitlines() if "keys:" not in ln)
        d, _ = self.driver(log=log)
        self.assertEqual({}, d._key_places())

    def test_a_run_on_a_device_not_an_emulator_is_refused_unless_asked(self):
        a = SimpleNamespace(hdc="FMR0223A01000123", real_device=False)
        with mock.patch.object(uat, "Run") as run, self.assertRaises(SystemExit) as e:
            uat.run_harmony(a, [])
        run.assert_not_called()
        self.assertIn("--real-device", str(e.exception))

    def test_keys_still_being_logged_are_none_yet(self):
        d, _ = self.driver(log=_HARMONY_KEYS_LOG.rsplit("\n", 2)[0] + "\n")
        self.assertEqual({}, d._key_places())

    def test_a_split_keyboards_keys_count_with_both_halves_letters(self):
        # an unfolded screen's keyboard logs g and v on each half: 4 lines, 3 names, all there
        log = ("x I A05970/youmo: keys: 4\nx I A05970/youmo: key g=0,0,100,100\nx I A05970/youmo: key v=100,0,200,100\n"
               "x I A05970/youmo: key g=900,0,1000,100\nx I A05970/youmo: key h=1000,0,1100,100\n")
        d, _ = self.driver(log=log)
        self.assertEqual({"g", "v", "h"}, set(d._key_places()))

    def test_the_latest_logged_keys_count(self):
        log = _HARMONY_KEYS_LOG + "x I A05970/youmo: keys: 1\nx I A05970/youmo: key n=0,0,100,100\n"
        d, hdc = self.driver(log=log)
        d.type("n")
        self.assertEqual([(50, 1877 + 50)], hdc.clicks())

    def test_a_web_page_field_is_tapped_where_the_page_logged_it_and_read_from_its_log(self):
        log = ('x I A07357/Testbed: {"page":"web","t":1,"field":"page","event":"web_rects","dpr":3,'
               '"rects":{"w_text":[8,20,400,30],"w_url":[8,60,400,30]}}\n'
               'x I A07357/Testbed: {"page":"web","t":2,"field":"w_url","event":"web_input","value":"ab"}\n'
               'x I A07357/Testbed: {"page":"web","t":3,"field":"w_text","event":"web_input","value":"x"}\n')
        web = _node("web", "[42,458][1278,2758]")
        d, hdc = self.driver([{"attributes": {}, "children": [web]}], log=log)
        with mock.patch.object(uat.os.path, "exists", return_value=True), mock.patch.object(uat.time, "sleep"):
            hdc.sh = lambda cmd, sh=hdc.sh: (sh(cmd) if not cmd.startswith("bm dump") else uat.HARMONY_TESTBED)
            d.testbed("web", "w_url")
        self.assertEqual([(42 + (8 + 200) * 3, 458 + (60 + 15) * 3)], hdc.clicks())
        self.assertEqual("ab", d.field_text())

    def test_an_address_keyboards_dot_and_at_are_typed_as_period_and_at(self):
        log = ("x I A05970/youmo: keys: 2\nx I A05970/youmo: key dot=0,0,100,100\n"
               "x I A05970/youmo: key at=100,0,200,100\n")
        d, hdc = self.driver(log=log)
        d.type(".@")
        self.assertEqual([(50, 1877 + 50), (150, 1877 + 50)], hdc.clicks())

    def test_candidates_are_read_in_the_bars_order(self):
        d, _ = self.driver([_harmony_layout(cands=("你", "拟", "尼"))])
        self.assertEqual(["你", "拟", "尼"], d.cands())

    def test_a_candidate_drawn_under_its_readings_reads_whole_though_a_character_overhangs_by_a_pixel(self):
        # as the Mate X7 unfolded lays 「你好」 out under 拼音 readings: 好's cell ends a pixel past the candidate's
        def text(t, b):
            return {"attributes": {"type": "Text", "text": t, "bounds": b}}

        def stack(b, *kids):
            return {"attributes": {"type": "Stack", "bounds": b}, "children": list(kids)}
        cand = {"attributes": {"id": "cand-0", "bounds": "[29,1454][154,1527]"}, "children": [
            {"attributes": {"type": "Row", "bounds": "[29,1454][154,1527]"}, "children": [
                stack("[29,1454][92,1527]", text("你", "[29,1454][92,1527]"), text("nǐ", "[47,1417][73,1454]")),
                stack("[92,1454][155,1527]", text("好", "[92,1454][155,1527]"), text("hǎo", "[96,1417][150,1454]"))]}]}
        self.assertEqual("你好", uat._layout_nodes({"children": [cand]}, "cand-")["cand-0"]["text"])

    def test_a_text_with_no_bounds_is_never_read_into_a_candidate(self):
        # anywhere along the bar: the slack once let one in where the candidate's left met its top
        for bounds in ("[29,1454][154,1527]", "[1500,1454][1600,1527]"):
            cand = {"attributes": {"id": "cand-0", "bounds": bounds}, "children": [
                {"attributes": {"type": "Text", "text": "X"}},
                {"attributes": {"type": "Row"}, "children": [{"attributes": {"type": "Text", "text": "你", "bounds": bounds}}]}]}
            self.assertEqual("你", uat._layout_nodes({"children": [cand]}, "cand-")["cand-0"]["text"], bounds)

    def test_reading_candidates_waits_for_the_bar_to_show(self):
        d, _ = self.driver([_harmony_layout(), _harmony_layout(cands=("你好",))])
        with mock.patch.object(uat.time, "sleep"):
            self.assertEqual(["你好"], d.cands(timeout=5))

    def test_picking_by_text_taps_that_candidates_middle(self):
        d, hdc = self.driver([_harmony_layout(cands=("你", "拟"))])
        self.assertEqual("拟", d.pick("拟", after=0))
        self.assertEqual([(150, 1810)], hdc.clicks())

    def test_picking_what_the_bar_lacks_fails(self):
        d, _ = self.driver([_harmony_layout(cands=("你",))])
        with self.assertRaises(uat.Fail):
            d.pick("好", after=0)

    def test_the_field_and_the_preedit_are_read_from_their_nodes(self):
        d, _ = self.driver([_harmony_layout(field="你好", preedit="ni")])
        self.assertEqual("你好", d.field_text())
        self.assertEqual("ni", d.preedit())

    def test_a_baseline_the_keyboard_lacks_blocks(self):
        d, _ = self.driver()
        with self.assertRaises(uat.Blocked) as e:
            d.reach("B0-九键双拼", None)
        self.assertIn("B0-九键双拼", str(e.exception))

    def test_a_settings_row_is_found_on_its_page_of_settings(self):
        pages = {k: uat.harmony_setting_page(k) for k in ("follow-dark", "engine/Abbreviations", "corrections", "words-english",
                                                           "english-words", "engine/Wubi/AutoSelect", "engine/Wubi/Hint", "about",
                                                           "emoji-tone", "swipe_guard_typing", "fuzzy-C_CH")}
        self.assertEqual({"follow-dark": "look", "engine/Abbreviations": "typing", "corrections": "typing",
                          "words-english": "words", "english-words": "methods", "engine/Wubi/AutoSelect": "methods",
                          "engine/Wubi/Hint": "methods", "about": None, "emoji-tone": "clip", "swipe_guard_typing": "keys",
                          "fuzzy-C_CH": "typing"}, pages)
        with self.assertRaises(uat.Blocked):
            uat.harmony_setting_page("no-such-row")

    def test_the_baselines_input_methods_are_set_whatever_the_last_case_left(self):
        for left in (["b"], ["c", "b", "a"], ["a", "b", "c"], ["d"]):
            app = FakeMethodsApp(left)
            with mock.patch.object(uat.time, "sleep"):
                uat.HarmonyDriver("x", hdc=app)._set_methods(["a", "b", "c"])
            self.assertEqual((["a", "b", "c"], 0), (app.methods, app.page))

    def test_an_added_input_method_blocks_where_the_keyboard_cannot_be_told(self):
        with mock.patch.object(uat.time, "sleep"), self.assertRaises(uat.Blocked):
            uat.HarmonyDriver("x", hdc=FakeMethodsApp(["a", "b"], group=False))._set_methods(["a", "b", "c"])

    def test_reaching_the_baseline_waits_for_the_keyboard_to_show(self):
        no_keyboard = _node("", "[0,0][1320,2856]", children=[_node("try-lines", "[84,1067][1236,1403]", "")])
        d, hdc = self.driver([_harmony_layout(), no_keyboard, no_keyboard, _harmony_layout()])
        with mock.patch.object(uat.time, "sleep"):
            d.reach("B0", None)
        d.type("n")
        self.assertEqual((924, 1877 + 514), hdc.clicks()[-1])

    def test_a_keyboard_that_never_shows_blocks_the_baseline(self):
        no_keyboard = _node("", "[0,0][1320,2856]", children=[_node("try-lines", "[84,1067][1236,1403]", "")])
        d, _ = self.driver([no_keyboard])
        with mock.patch.object(uat.time, "sleep"), mock.patch.object(uat.time, "time", side_effect=range(0, 1000, 5)):
            with self.assertRaises(uat.Blocked):
                d.reach("B0", None)

    def test_the_data_group_is_reset_by_the_app_and_a_build_that_does_not_blocks(self):
        for log, want in (("x E A05970/youmo: uat: not reset: an engine is on the learning", "没清掉"),
                          (_HARMONY_KEYS_LOG, "UAT=1")):
            d, hdc = self.driver(log=log)
            with mock.patch.object(uat.time, "sleep"), mock.patch.object(uat.time, "time", side_effect=range(0, 1000, 5)):
                with self.assertRaises(uat.Blocked) as e:
                    d._reset_group()
            self.assertIn(want, str(e.exception))
        d, hdc = self.driver(log="x I A05970/youmo: uat: reset")
        d._reset_group()
        self.assertEqual("aa force-stop io.github.sraw.youmo", hdc.ran[-1])

    def test_a_build_without_the_data_group_blocks_a_setting_the_keyboard_would_never_read(self):
        no_group = _HARMONY_KEYS_LOG + "x E A05970/youmo: uat: not reset: no data group: 12300002\nx I A05970/youmo: uat: set\n"
        d, hdc = self.driver(log=no_group)
        with mock.patch.object(uat.time, "sleep"):
            d.reach("B0", None)
            self.assertNotIn("--ps uat set", " | ".join(hdc.ran))
            self.assertIn((660, 1235), hdc.clicks())
            with self.assertRaises(uat.Blocked) as e:
                d.settings(key_drawing="Glide")
        self.assertIn("数据组", str(e.exception))
        d, hdc = self.driver()
        with mock.patch.object(uat.time, "sleep"):
            d.reach("B0", None)
            d.settings(key_drawing="Glide")
        self.assertIn("--ps key key_drawing", " | ".join(hdc.ran))

    def test_an_app_that_cannot_reach_the_group_its_signing_gives_it_fails_rather_than_blocks(self):
        no_group = _HARMONY_KEYS_LOG + "x E A05970/youmo: uat: not reset: no data group: 12300002\n"

        hdc = _BmDumpHdc("agc-debug", [_harmony_layout()], no_group)
        d = uat.HarmonyDriver("127.0.0.1:5557", hdc=hdc)
        with mock.patch.object(uat.time, "sleep"), self.assertRaises(uat.Fail) as e:
            d.reach("B0", None)
        self.assertIn("App 却拿不到", str(e.exception))
        # the profile is read once a driver: an install's does not change
        with mock.patch.object(uat.time, "sleep"), self.assertRaises(uat.Fail):
            d._reset_group()
        self.assertEqual(1, sum(c.startswith("bm dump") for c in hdc.ran))

    def test_a_build_signed_without_the_group_blocks_saying_so_once_though_it_declares_it(self):
        no_group = _HARMONY_KEYS_LOG + "x E A05970/youmo: uat: not reset: no data group: 12300002\n"
        hdc = _BmDumpHdc("default", [_harmony_layout()], no_group)
        d = uat.HarmonyDriver("127.0.0.1:5557", hdc=hdc)
        err = io.StringIO()
        with mock.patch.object(uat.time, "sleep"), contextlib.redirect_stderr(err):
            d.reach("B0", None)
            d.reach("B0", None)
            with self.assertRaises(uat.Blocked):
                d.settings(key_drawing="Glide")
        self.assertEqual(1, err.getvalue().count("没有应用数据组"))
        self.assertEqual(1, sum(c.startswith("bm dump") for c in hdc.ran))

    def test_a_build_with_neither_pack_nor_group_blocks_at_the_baseline(self):
        # Settings.ets's NO_SHARED_DATA
        rows = [_node("pack-state", "[0,0][10,10]", "读不到和键盘共用的数据（设置、学到的词）：请重启手机；还不行再从应用市场重新安装，没备份的词会丢")]
        with mock.patch.object(uat.time, "sleep"):
            d, _ = self.driver([_node("", "[0,0][9,9]", children=rows + [_node("home-step-pack", "[0,0][10,10]")])])
            with self.assertRaises(uat.Blocked) as e:
                d._import_pack()
            self.assertIn("TEXT_PACK", str(e.exception))
            # its own pack types without the group
            d, hdc = self.driver([_node("", "[0,0][9,9]", children=rows)])
            d._import_pack()
            self.assertEqual([], hdc.clicks())

    def test_a_line_under_the_long_press_menus_fold_is_scrolled_to(self):
        class Menu(FakeHdc):
            """the clipboard's menu, six lines high, 删除 the seventh (TB-420)"""
            at, lines = 0, ["Favorite", "FavoriteTo", "Split", "Edit", "Quick", "Share", "Delete"]

            def sh(self, cmd):
                if cmd.startswith("uitest uiInput swipe"):
                    self.at = 1
                return super().sh(cmd)

            def layout(self):
                return _node("", "[0,0][1320,2856]", children=[
                    _node(f"clip-act-{n}", f"[900,{1900 + 130 * i}][1200,{2030 + 130 * i}]", n)
                    for i, n in enumerate(self.lines[self.at:self.at + 6])])

        with mock.patch.object(uat.time, "sleep"):
            for asked, there in (("clip-act-Delete", True), ("clip-act-Favorite", True), ("clip-act-None", False)):
                self.assertEqual(there, uat.HarmonyDriver("x", hdc=Menu()).menu_node(asked) is not None, asked)
            self.assertEqual(Menu.lines, list(uat.HarmonyDriver("x", hdc=Menu()).menu_lines_of("clip-act-")))

    def test_an_emulator_short_of_room_is_started_anew_before_a_case(self):
        class Disk(FakeHdc):
            free, after, restarts = 900, 2100, 0

            def sh(self, cmd):
                if cmd.startswith("df"):
                    return f"Filesystem 1K-blocks Used Available Use% Mounted on\n/dev/block/vdd 5979328 1 {self.free * 1024} 92% /data\n"
                return super().sh(cmd)

            def restart(self):
                self.restarts, self.free = self.restarts + 1, self.after

        for serial, free, after, restarts in (("127.0.0.1:1", 900, 2100, 1), ("127.0.0.1:1", 1300, 2100, 0), ("a phone", 900, 2100, 0)):
            disk = Disk()
            disk.free, disk.after = free, after
            uat.HarmonyDriver(serial, hdc=disk).room()
            self.assertEqual(restarts, disk.restarts, (serial, free))
        full = Disk()
        full.after = 900
        with self.assertRaises(uat.Blocked):
            uat.HarmonyDriver("127.0.0.1:1", hdc=full).room()

    def test_each_case_runs_on_the_package_it_wants(self):
        class Two(uat.HarmonyDriver):
            now_on, installed = "main", []

            def package(self):
                return self.now_on

            def install(self, directory):
                self.now_on = os.path.basename(directory)
                self.installed = self.installed + [self.now_on]

            def width(self):
                return 1320

        def cases():
            for id, needs in (("A-1", None), ("A-2", "harmony,nopack:x"), ("A-3", "harmony,bothpacks:x"),
                              ("A-4", "harmony,unfolded:x"), ("A-5", "manual:x")):
                uat.case(id, platforms="harmony", needs=needs)(lambda d: None)
            return list(uat.CASES.values())

        def went(haps, states):
            """{id: (state, the packages it ran on)}, a case's state on a package from [states], else 通过"""
            ran = {}

            def on(d, here, run):
                for c in here:
                    ran.setdefault(c.id, []).append(d.now_on)
                    run.record(c, "在别处跑" if c.unmet(d) else states.get((c.id, d.now_on), "通过"), "", d.port, 0)
            run, d = uat.Run("t", list(uat.CASES), "harmony"), Two("x", hdc=FakeHdc())
            with mock.patch.object(uat, "run_cases_on", on), mock.patch("builtins.print"):
                uat.harmony_passes(d, list(uat.CASES.values()), run, haps)
            return {cid: (run.results[cid][0], ran.get(cid, [])) for cid in uat.CASES}, d.installed

        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(uat.CASES, clear=True), mock.patch.object(uat, "OUT", tmp):
            cases()
            for p in ("main", "nopack"):
                os.makedirs(os.path.join(tmp, p))
                open(os.path.join(tmp, p, "entry-default-signed.hap"), "w").close()
            got, installed = went(tmp, {("A-3", "main"): "失败"})
            self.assertEqual(["main", "nopack"], installed)
            self.assertEqual({"A-1": ("通过", ["main"]), "A-2": ("通过", ["nopack"]), "A-3": ("失败", ["main", "nopack"]),
                              "A-4": ("在别处跑", []), "A-5": ("在别处跑", ["main"])}, got)
            # without the packages: the one installed alone, the rest told where they run
            got, installed = went(None, {})
            self.assertEqual([], installed)
            self.assertEqual({"A-1": ("通过", ["main"]), "A-2": ("在别处跑", []), "A-3": ("通过", ["main"]),
                              "A-4": ("在别处跑", []), "A-5": ("在别处跑", ["main"])}, got)

    def test_which_harmony_build_it_is_is_told_by_its_modules(self):
        class Modules(FakeHdc):
            dump = ""

            def sh(self, cmd):
                return self.dump if cmd.startswith("bm dump") else super().sh(cmd)

        with mock.patch.dict(uat.CASES, clear=True), mock.patch.dict(sys.modules):
            uat.load_scripts(files=["01-setup.py"])
            own = sys.modules["uat_01_setup"].harmony_own
            d = uat.HarmonyDriver("x", hdc=Modules())
            entry = _bm_dump("agc-debug")
            for dump, has in ((entry, False), (entry + '"moduleName": "textpack",', True)):
                d.hdc.dump = dump
                own(d, has)
                with self.assertRaises(uat.Blocked):
                    own(d, not has)
            d.hdc.dump = "error: failed to get information"
            for has in (True, False):
                with self.assertRaises(uat.Blocked):
                    own(d, has)

    def test_only_the_groups_the_signing_profile_allows_count(self):
        # as the Mate X7 dumps the keyboard's extension: both builds declare the group, only AGC debug's profile grants it
        self.assertFalse(uat.signed_group(_bm_dump("default")))
        self.assertTrue(uat.signed_group(_bm_dump("agc-debug")))
        self.assertIn('"dataGroupIds": [\n                        "group.1516753898738609155"', _bm_dump("default"))

    def test_deleting_the_pack_confirms_in_the_dialog_not_on_the_page(self):
        page = _node("", "[0,0][9,9]", children=[
            _node("pack-import", "[0,0][10,10]", "导入文字包"), _node("pack-delete", "[0,20][10,30]", "删除"),
            _node("", "[0,40][10,50]", "删除"), _node("try-lines", "[0,60][10,70]", "")])
        d, hdc = self.driver([page])
        with mock.patch.object(uat.time, "sleep"):
            d.delete_pack()
        self.assertEqual([(5, 25), (5, 45), (5, 65)], hdc.clicks())

    def test_reaching_the_baseline_restarts_the_app_without_its_learned_words_and_switches_to_ours(self):
        d, hdc = self.driver()
        with mock.patch.object(uat.time, "sleep"):
            d.reach("B0", None)
        ran = " | ".join(hdc.ran)
        for want in ("aa force-stop io.github.sraw.youmo", "bm clean -n io.github.sraw.youmo -d", "aa start", "ime -s io.github.sraw.youmo"):
            self.assertIn(want, ran)
        self.assertLess(ran.index("bm clean"), ran.index("aa start"))
        self.assertIn((660, 1235), hdc.clicks())


class ParityTest(unittest.TestCase):
    """what is the shared code's, and what each platform still has to show of its own"""

    ALL = tuple(uat.PLATFORMS)

    def case(self, cid, needs=None, platforms=("android",)):
        return uat.Case(_pass_body, cid, "B0", None, False, False, False, needs, platforms=platforms)

    def parity(self, cases, marked=(), absent=None, **side):
        none = {p: {} for p in uat.PLATFORMS}
        tests = {k: set(side.get(k, ())) for k in ("shared", *uat.PLATFORMS)}
        tests["door"] = {p: set(side.get("door", {}).get(p, ())) for p in uat.PLATFORMS}
        return uat.parity(cases, {c.id: "P0" for c in cases}, set(marked), {**none, **(absent or {})}, tests)

    def test_a_marked_case_is_shared_and_no_platforms_own(self):
        par, problems = self.parity([self.case("PY-02")], ["PY-02"], shared=["PY-02"])
        self.assertEqual((par["shared"], [par[p]["own"] for p in self.ALL], problems), ({"PY-02"}, [set()] * 3, []))

    def test_a_marked_case_no_shared_test_asserts_is_a_problem(self):
        _, problems = self.parity([self.case("PY-02")], ["PY-02"], android=["PY-02"])
        self.assertEqual(len(problems), 1)
        self.assertIn("PY-02: [共用] but no test of the shared Rust", problems[0])

    def test_a_shared_test_shows_the_rule_and_no_platforms_own_part(self):
        par, _ = self.parity([self.case("KB-44", "jvm:X")], shared=["KB-44"])
        self.assertEqual((par["shared"], par["rule"]), (set(), {"KB-44"}))
        self.assertEqual([(par[p]["own"], par[p]["shown"]) for p in self.ALL], [({"KB-44"}, set())] * 3)

    def test_a_platforms_own_test_shows_its_part_alone(self):
        par, _ = self.parity([self.case("KB-44", "jvm:X")], android=["KB-44"], ios=["KB-44"])
        self.assertEqual({p: par[p]["shown"] for p in self.ALL}, {"android": {"KB-44"}, "ios": {"KB-44"}, "harmony": set()})

    def test_a_test_of_the_doors_alone_shows_no_part_and_is_told_apart(self):
        par, _ = self.parity([self.case("KB-44", "jvm:X"), self.case("KB-45", "jvm:X")], ios=["KB-45"], door={"ios": ["KB-44", "KB-45"]})
        self.assertEqual((par["ios"]["shown"], par["ios"]["door"], par["harmony"]["door"]), ({"KB-45"}, {"KB-44"}, set()))

    def test_the_doors_tests_are_no_platforms_nor_the_shared_codes(self):
        with tempfile.TemporaryDirectory() as d:
            for crate, cid in (("ffi-ios", "KB-01"), ("typist", "KB-02"), ("core", "KB-03")):
                os.makedirs(os.path.join(d, crate, "src"))
                with open(os.path.join(d, crate, "src/lib.rs"), "w", encoding="utf-8") as f:
                    f.write(f'// @Uat("{cid}")\n#[test]\nfn typed() {{}}\n')
            none = {n: mock.Mock(return_value={}) for n in ("uat_tests", "harmony_uat_tests", "ios_uat_tests")}
            with mock.patch.multiple(uat, CARGO_ROOTS=[d], **none):
                side = uat.tests_by_side()
        self.assertEqual(side, {"shared": {"KB-03"}, "android": set(), "harmony": set(), "ios": set(),
                                "door": {"android": set(), "harmony": {"KB-02"}, "ios": {"KB-01", "KB-02"}}})

    def test_a_marked_case_two_platforms_lack_is_a_problem(self):
        lacks = {"harmony": {"VO-43": "没有"}, "ios": {"VO-43": "没有"}}
        _, problems = self.parity([self.case("VO-43")], ["VO-43"], lacks, shared=["VO-43"])
        self.assertEqual(problems, ["VO-43: [共用] but platforms.tsv says ios、harmony have no such feature: one platform's alone"])

    def test_a_marked_case_one_platform_lacks_is_none(self):
        _, problems = self.parity([self.case("VO-68")], ["VO-68"], {"ios": {"VO-68": "没有"}}, shared=["VO-68"])
        self.assertEqual(problems, [])

    def test_the_second_table_counts_the_cases_android_has_too(self):
        par, _ = self.parity([self.case("KB-44", "jvm:X"), self.case("KB-45", "jvm:X"), self.case("MN-06", "harmony:x", ("harmony",))],
                             absent={"ios": {"KB-45": "没有"}}, android=["KB-44", "KB-45"], harmony=["KB-45", "MN-06"])
        lines = uat.parity_lines(par, {"KB-44": "P0", "KB-45": "P1", "MN-06": "P0"})
        self.assertEqual(lines[-2:], ["| 鸿蒙 | 2（P0 1） | 2（P0 1） | 1（P0 0） |", "| iPhone | 1（P0 1） | 1（P0 1） | 0（P0 0） |"])

    def test_a_script_shows_the_part_where_it_runs(self):
        par, _ = self.parity([self.case("PY-01", platforms=self.ALL), self.case("LC-01")])
        self.assertEqual({p: par[p]["shown"] for p in self.ALL},
                         {"android": {"PY-01", "LC-01"}, "ios": {"PY-01"}, "harmony": {"PY-01"}})

    def test_a_case_by_hand_or_with_no_script_shows_nothing(self):
        par, _ = self.parity([self.case("ST-56", "manual:x"), self.case("ST-57", "block:x"), self.case("PR-13", "release:x"),
                              self.case("MN-79", "harmony,manual:x", ("harmony",))])
        self.assertEqual([par[p]["shown"] for p in self.ALL], [set()] * 3)

    def test_a_platforms_own_script_shows_the_cases_it_covers_but_one_by_hand_does_not(self):
        own = self.case("WD-120", "harmony:x", platforms=("harmony",))
        hand = self.case("LS-76", "manual:x", platforms=("harmony",))
        own.covers, hand.covers = ("WD-03",), ("LS-60", "XX-1")
        par, problems = self.parity([self.case("WD-03"), self.case("LS-60"), own, hand])
        self.assertEqual({"WD-03", "WD-120"}, par["harmony"]["shown"])
        self.assertNotIn("WD-03", par["ios"]["shown"])
        self.assertEqual(["LS-76: covers XX-1, which is no case"], problems)

    def test_a_feature_a_platform_lacks_is_absent_not_missing(self):
        par, problems = self.parity([self.case("HK-09")], absent={"ios": {"HK-09": "没有实体键盘"}})
        self.assertEqual((par["ios"]["own"], par["ios"]["absent"], par["harmony"]["own"]), (set(), {"HK-09"}, {"HK-09"}))
        self.assertEqual(problems, [])

    def test_a_platform_the_script_names_cannot_lack_the_feature(self):
        _, problems = self.parity([self.case("PY-01", platforms=self.ALL)], absent={"ios": {"PY-01": "没有"}})
        self.assertEqual(problems, ["PY-01: platforms= has ios, which platforms.tsv says has no such feature"])

    def test_one_platforms_case_is_no_others(self):
        par, _ = self.parity([self.case("MN-06", "harmony:x", ("harmony",))])
        self.assertEqual({p: par[p]["own"] for p in self.ALL}, {"android": set(), "ios": set(), "harmony": {"MN-06"}})

    def test_the_lines_tell_p0_apart(self):
        par, _ = self.parity([self.case("PY-02"), self.case("KB-44", "jvm:X"), self.case("KB-45", "jvm:X")], ["PY-02"],
                             shared=["PY-02"], android=["KB-44"])
        lines = uat.parity_lines(par, {"PY-02": "P0", "KB-44": "P0", "KB-45": "P1"})
        self.assertTrue(lines[0].startswith("共用 1（P0 1）："), lines[0])
        self.assertIn("| 安卓 | 2（P0 1） | 1（P0 1） | 1（P0 0） | 0（P0 0） | 0（P0 0） |", lines)
        self.assertIn("| 鸿蒙 | 2（P0 1） | 0（P0 0） | 2（P0 1） | 0（P0 0） | 0（P0 0） |", lines)

    def test_the_cases_nothing_asserts_only_get_fewer(self):
        par, _ = self.parity([self.case("KB-44", "jvm:X"), self.case("KB-45", "jvm:X")], android=["KB-44", "KB-45"], ios=["KB-44"])
        self.assertEqual(uat.unshown_problems(par, {"android": 0, "harmony": 2, "ios": 1}), [])
        fewer, more = uat.unshown_problems(par, {"android": 0, "harmony": 1, "ios": 3})
        self.assertIn("harmony: 2 cases have the feature and no test", more)
        self.assertIn("ios: 1 cases go unasserted now", fewer)

    def absent(self, text):
        with tempfile.NamedTemporaryFile("w", suffix=".tsv", encoding="utf-8") as f:
            f.write(text)
            f.flush()
            return uat.read_absent(f.name, ["HK-01", "HK-02", "PY-01"])

    def test_what_platforms_lack_is_read_by_id_or_pattern_the_first_why_kept(self):
        absent, problems = self.absent("# a comment\nios\tHK-01\t一\nios,harmony\tHK-*\t二\n")
        self.assertEqual(absent, {"android": {}, "ios": {"HK-01": "一", "HK-02": "二"}, "harmony": {"HK-01": "二", "HK-02": "二"}})
        self.assertEqual(problems, [])

    def test_a_line_of_no_case_no_platform_or_no_why_is_a_problem(self):
        _, problems = self.absent("ios\tXX-01\t一\nweb\tPY-01\t二\nios\tPY-01\n")
        self.assertEqual(problems, ["platforms.tsv:1: XX-01 is no case", "platforms.tsv:2: no platform web",
                                    "platforms.tsv:3: not platforms, cases and why, a tab between"])

    def test_the_mark_is_no_part_of_the_title(self):
        with tempfile.TemporaryDirectory() as d, mock.patch.object(uat, "UAT", d):
            path = os.path.join(d, "02-keyboard.md")
            with open(path, "w", encoding="utf-8") as f:
                f.write("### PY-02 [P0] [共用] 整句\n- **预期**：x\n\n### PY-03 [P1] 共用的\n- **预期**：y\n")
            self.assertEqual([v[0] for v in uat.parse_md(path).values()], ["整句", "共用的"])
            self.assertEqual(uat.shared_marked(), {"PY-02"})
            with open(path, "w", encoding="utf-8") as f:
                f.write("### PY-02 [P0] 整句 [共用]\n")
            with self.assertRaises(ValueError):
                uat.shared_marked()

    def test_every_crate_is_placed(self):
        self.assertEqual(uat.crate_problems(uat.CARGO_ROOTS[0]), [])

    def test_a_crate_not_placed_with_uat_tests_is_a_problem(self):
        with tempfile.TemporaryDirectory() as d:
            os.makedirs(os.path.join(d, "new/src"))
            with open(os.path.join(d, "new/src/lib.rs"), "w", encoding="utf-8") as f:
                f.write('// @Uat("PY-01")\n#[test]\nfn typed() {}\n')
            self.assertEqual(uat.crate_problems(d),
                             ["lib/engine-rs/new: has @Uat tests but is in neither SHARED_CRATES nor DOOR_CRATES (uat.py)"])


class MatrixTest(unittest.TestCase):
    """case × platform from each platform's run results: one table, a cell per platform with the state and why"""

    def setUp(self):
        self.dir = tempfile.mkdtemp()
        os.makedirs(os.path.join(self.dir, "runs"))
        for p in (mock.patch.object(uat, "OUT", self.dir), mock.patch.object(uat, "UAT", self.dir)):
            p.start()
            self.addCleanup(p.stop)
        self.cases = [uat.Case(_pass_body, "PY-01", "B0", None, False, False, False, None, platforms=tuple(uat.PLATFORMS)),
                      uat.Case(_pass_body, "EN-02", "B0-英文", None, False, False, False, None,
                               platforms=tuple(uat.PLATFORMS)),
                      uat.Case(_pass_body, "KB-01", "B0", None, False, False, False, None)]

    def run_dir(self, name, results):
        d = os.path.join(self.dir, name)
        os.makedirs(d)
        with open(os.path.join(d, "results.json"), "w", encoding="utf-8") as f:
            json.dump({k: list(v) for k, v in results.items()}, f, ensure_ascii=False)
        return d

    def rows(self, runs):
        md, _ = uat.matrix(self.cases, runs, "m")
        with open(md, encoding="utf-8") as f:
            lines = f.read().splitlines()
        return {ln.split("|")[1].strip(): [x.strip() for x in ln.split("|")[2:-1]]
                for ln in lines if re.match(r"\| [A-Z]+-\d+ \|", ln)}

    def test_the_platform_of_a_run_is_what_run_wrote(self):
        run = uat.Run("2026-12-07-emulator-fix-ios-input", [], "android")
        self.assertEqual("android", uat.run_platform(run.dir))
        self.assertEqual("ios", uat.run_platform(uat.Run("2026-12-07-x", [], "ios").dir))

    def test_the_platform_of_a_run_from_before_is_read_from_its_name(self):
        self.assertEqual("ios", uat.run_platform("2026-12-07-ios-1.0"))
        self.assertEqual("harmony", uat.run_platform("2026-12-08-harmony-1.0.0"))
        self.assertEqual("android", uat.run_platform("2026-12-06-emulator-0.7.1-137-gb977792ec"))

    def test_a_case_tagged_for_three_platforms_has_each_platforms_state(self):
        rows = self.rows([self.run_dir("2026-12-06-emulator-v", {"PY-01": ("通过", "", "5554", 3)}),
                          self.run_dir("2026-12-07-ios-1.0", {"PY-01": ("通过", "", "ios-A", 28)})])
        self.assertEqual(["通过", "通过"], rows["PY-01"][:2])

    def test_a_case_for_android_alone_has_no_row(self):
        rows = self.rows([self.run_dir("2026-12-06-emulator-v", {"KB-01": ("通过", "", "5554", 3)})])
        self.assertNotIn("KB-01", rows)

    def test_a_blocked_cell_says_why(self):
        rows = self.rows([self.run_dir("2026-12-07-ios-1.0",
                                       {"EN-02": ("阻塞", "基线没到：iOS 的键盘还没有基线 B0-英文", "ios-A", 0)})])
        self.assertEqual("阻塞：基线没到：iOS 的键盘还没有基线 B0-英文", rows["EN-02"][1])

    def test_a_platform_without_a_run_is_not_run_there(self):
        rows = self.rows([self.run_dir("2026-12-07-ios-1.0", {"PY-01": ("通过", "", "ios-A", 28)})])
        self.assertEqual("没跑：没有鸿蒙的 run", rows["PY-01"][2])

    def test_a_case_missing_from_its_platforms_run_is_not_run_there(self):
        rows = self.rows([self.run_dir("2026-12-06-emulator-v", {"PY-01": ("通过", "", "5554", 3)})])
        self.assertEqual("没跑：这次 run 里没有", rows["EN-02"][0])

    def test_a_case_not_tagged_for_a_platform_is_a_dash_there(self):
        self.cases[0] = uat.Case(_pass_body, "PY-01", "B0", None, False, False, False, None, platforms=("android", "ios"))
        rows = self.rows([self.run_dir("2026-12-07-ios-1.0", {"PY-01": ("通过", "", "ios-A", 28)})])
        self.assertEqual("—", rows["PY-01"][2])

    def test_two_runs_of_one_platform_are_refused(self):
        with self.assertRaises(SystemExit):
            uat.matrix(self.cases, [self.run_dir("2026-12-06-emulator-a", {}), self.run_dir("2026-12-07-emulator-b", {})], "m")

    def test_the_tsv_has_a_line_per_case_and_platform(self):
        _, tsv = uat.matrix(self.cases, [self.run_dir("2026-12-07-ios-1.0", {"PY-01": ("通过", "", "ios-A", 28)})], "m")
        with open(tsv, encoding="utf-8") as f:
            lines = f.read().splitlines()
        self.assertEqual("id\tplatform\tstate\tseen", lines[0])
        self.assertIn("PY-01\tios\t通过\t", lines)
        self.assertEqual(1 + 2 * 3, len(lines))

    def test_a_rerun_case_is_its_last_state_in_the_tsv_and_its_attempts_in_the_table(self):
        att = [{"at": "", "dev": "ios-A", "state": "失败", "seen": "框里是「你」", "secs": 9, "beside": []},
               {"at": "", "dev": "ios-A", "state": "通过", "seen": "", "secs": 9, "beside": []}]
        run = self.run_dir("2026-12-07-ios-1.0", {"PY-01": ("通过", "", "ios-A", 9, att)})
        md, tsv = uat.matrix(self.cases, [run], "m")
        with open(tsv, encoding="utf-8") as f:
            self.assertIn("PY-01\tios\t通过\t", f.read().splitlines())
        self.assertTrue(self.rows([run])["PY-01"][1].startswith("通过（第 2 次；第 1 次 失败"))

    def test_without_runs_named_the_newest_run_of_each_platform_is_read(self):
        old = self.run_dir("2026-12-05-emulator-a", {})
        new = self.run_dir("2026-12-06-emulator-b", {})
        ios = self.run_dir("2026-12-07-ios-1.0", {})
        os.utime(os.path.join(old, "results.json"), (1, 1))
        self.assertEqual(sorted([new, ios]), sorted(uat.latest_runs()))

    def test_the_record_is_written_under_runs(self):
        md, _ = uat.matrix(self.cases, [], "2026-12-07-matrix-v")
        self.assertEqual(os.path.join(self.dir, "runs", "2026-12-07-matrix-v.md"), md)


if __name__ == "__main__":
    unittest.main()

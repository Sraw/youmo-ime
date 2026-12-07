"""uat.py's record keeping, without a device: python3 -m unittest test_uat (in uat/tools)"""
import contextlib
import importlib.util
import inspect
import io
import json
import os
import re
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
        # the ☰ tapped where it is, 下载 as it is; neither on screen blocks, no blind tap
        def screen(desc, text=""):
            node = f'<node package="com.android.documentsui" content-desc="{desc}" bounds="[10,300][110,400]"/>' if desc else ""
            if text:
                node += f'<node package="com.google.android.documentsui" text="{text}" bounds="[0,500][400,600]"/>'
            return uat.Screen(f'<hierarchy><window type="1">{node}</window></hierarchy>')
        d = uat.Device("5556")
        tapped, texts = [], []
        d.tap = lambda xy, after=None: tapped.append(xy)
        d.tap_text = lambda t, **kw: texts.append(t)
        uat.to_downloads(d, screen("显示根目录"))
        self.assertEqual([(60, 350)], tapped)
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

    def test_needs_names_each_test_by_its_own_uat(self):
        found = {"WD-19": [("org.x.LexiconUatTest", "aPhrase")], "WD-35": [("org.x.LexiconUatTest", "clear")]}
        cases = {"WD-35": "jvm:LexiconUatTest.clear、LexiconUatTest.aPhrase、LexiconUatTest.gone、LexiconUatTest",
                 "WD-36": "release:LexiconUatTest.gone"}   # not jvm: not checked
        self.assertEqual(["WD-35: needs= names LexiconUatTest.aPhrase, whose @Uat is WD-19's",
                          "WD-35: needs= names LexiconUatTest.gone, which has no @Uat"],
                         uat.needs_problems(cases, found))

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
                mock.patch.dict(uat.CASES, {"XX-01": SimpleNamespace(id="XX-01", needs="jvm:KeysTest.address")}, clear=True), \
                contextlib.redirect_stdout(out):
            uat.cmd_counts(SimpleNamespace())
        self.assertIn("problem: XX-01: its **JVM** line names gone, which is no test", out.getvalue())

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
                self.assertRaises(SystemExit) as e:
            uat.cmd_run(a)
        self.assertIn("AVD dsapp", str(e.exception.code))
        install.assert_not_called()
        self.assertFalse([c for c in self.calls() if c in ("root", "shell whoami") or c.startswith("reverse")])


class RunNameTest(unittest.TestCase):
    def test_another_avd_has_its_own_record(self):
        import datetime
        day = datetime.date(2026, 11, 8)
        self.assertEqual(uat.run_name(day, "0.5.2-1-gabc", "youmo"), "2026-11-08-emulator-0.5.2-1-gabc")
        self.assertEqual(uat.run_name(day, "0.5.2-1-gabc", "youmo29"), "2026-11-08-emulator-0.5.2-1-gabc-youmo29")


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

    def test_a_release_run_with_no_pack_built_stops_before_any_device(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(uat, "PACKS", tmp), \
                mock.patch.object(uat, "BUILD", "release"), mock.patch.object(uat, "Device") as dev, \
                mock.patch.object(uat, "HTTP_PORT", uat.HTTP_PORT), self.assertRaises(SystemExit):
            uat.run_on(SimpleNamespace(no_voice=True), [], [5554])
        dev.assert_not_called()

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



class DoorBenchTest(unittest.TestCase):
    """door_bench.py's R4 verdict: ratios per pair, the first runs skipped in run id order, n/a below 3 pairs"""

    def verdict(self, rows, skip=1):
        import door_bench
        with tempfile.TemporaryDirectory() as tmp:
            f = os.path.join(tmp, "x.keys.tsv")
            with open(f, "w") as fh:
                fh.write("run\tpath\ttotal_ns\tcore_ns\tcalls\tfirst_after_commit\n")
                for run, path, ms in rows:
                    fh.write(f"{run}\t{path}\t{int(ms * 1e6)}\t{int(ms * 5e5)}\t1\t0\n")
            out = io.StringIO()
            with mock.patch.object(sys, "argv", ["door_bench.py", f, "--boot", "200", "--skip-runs", str(skip)]), \
                    contextlib.redirect_stdout(out):
                door_bench.main()
            return out.getvalue()

    def test_fewer_than_three_pairs_is_no_verdict(self):
        out = self.verdict([(r, p, 1.0 if p == "kotlin" else 0.5) for r in "012" for p in ("kotlin", "jna")])
        self.assertIn("runs skipped: 0", out)
        self.assertIn("jna/kotlin p95: pairs 2", out)
        self.assertIn("n/a", out)

    def test_runs_are_skipped_by_number_not_by_text(self):
        rows = [(r, p, (100.0 if r == "9" else 0.5) if p == "jna" else 1.0) for r in ("9", "10", "11", "12")
                for p in ("kotlin", "jna")]
        out = self.verdict(rows)
        self.assertIn("runs skipped: 9", out)
        self.assertIn("jna/kotlin p95: pairs 3, median 0.500", out)
        self.assertIn("not worse", out)

    def test_each_pair_is_its_own_ratio(self):
        kotlin = {"1": 1.0, "2": 10.0, "3": 100.0}
        rows = [(r, "kotlin", ms) for r, ms in kotlin.items()] + [(r, "jna", ms * 1.1) for r, ms in kotlin.items()]
        out = self.verdict(rows + [("0", "kotlin", 1.0), ("0", "jna", 1.0)])
        self.assertIn("jna/kotlin p95: pairs 3, median 1.100", out)
        self.assertIn("WORSE", out)


class DoorRunTest(unittest.TestCase):
    """door_run.py refuses an --out that already has the block's pairs: two runs' run ids would merge"""

    def test_a_block_already_in_the_out_dir_is_refused_before_any_run(self):
        import door_run
        with tempfile.TemporaryDirectory() as tmp:
            args = SimpleNamespace(limit=None, pairs=5, parity=False, out=tmp, cool=33)
            name = door_run.name_of("G1", {})
            open(os.path.join(tmp, f"{name}.keys.tsv"), "w").close()
            with mock.patch.object(door_run, "instrument", side_effect=AssertionError("ran")), \
                    self.assertRaises(SystemExit) as refused:
                door_run.block("G1", args)
            self.assertIn("already in", str(refused.exception))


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


if __name__ == "__main__":
    unittest.main()

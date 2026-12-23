"""The gate scripts' device-free parts: python3 -m unittest test_gates (in uat/gates)."""
import json
import os
import sys
import tempfile
import unittest
import zipfile

os.environ.setdefault("UAT_BUILD", "debug")
import gates  # noqa: E402
import phase  # noqa: E402

FIXTURE = os.path.join(gates.FIXTURES, "v0.3.2", "backup.zip")


class RetargetTest(unittest.TestCase):
    def test_a_release_backup_becomes_the_debug_builds_and_back(self):
        with tempfile.TemporaryDirectory() as tmp:
            debug = gates.retarget(FIXTURE, os.path.join(tmp, "d.zip"), "io.github.sraw.youmo.debug")
            with zipfile.ZipFile(debug) as z:
                self.assertEqual("io.github.sraw.youmo.debug", json.loads(z.read("metadata.json"))["packageName"])
                self.assertIn("shared_prefs/io.github.sraw.youmo.debug_preferences.xml", z.namelist())
                self.assertNotIn("shared_prefs/io.github.sraw.youmo_preferences.xml", z.namelist())
            back = gates.retarget(debug, os.path.join(tmp, "r.zip"), "io.github.sraw.youmo")
            with zipfile.ZipFile(FIXTURE) as a, zipfile.ZipFile(back) as b:
                self.assertEqual(sorted(a.namelist()), sorted(b.namelist()))
                for n in a.namelist():
                    if n != "metadata.json":
                        self.assertEqual(a.read(n), b.read(n), n)


class IniValuesTest(unittest.TestCase):
    def test_reads_as_fcitx_does(self):
        text = "# ModelLevel=High\nModelLevel=Medium\n# [Fuzzy]\n[EnabledIM]\n0=engine-pinyin\n[A/B]\nk = v\n"
        self.assertEqual({"ModelLevel": "Medium", "EnabledIM/0": "engine-pinyin", "A/B/k ": " v"},
                         phase.ini_values(text))


class FileChecksTest(unittest.TestCase):
    """phase.file_checks on a device that holds the v0.3.2 fixture's files as restore-files leaves them"""

    class FakeDevice:
        """the files restore-files left, the first start's move into host-config/host-data made"""

        def __init__(self, tars, ext_left=(), punc_kept=False):
            """punc_kept: the fixture's edited punctuation table still there; by default gone, as 0.6.1's first
            start deletes it (ST-145)"""
            self.tars, self.ext_left = tars, ext_left
            self.punc_kept = punc_kept

        def root(self, cmd):
            if cmd.startswith("ls -d "):   # what of the old copies is left on the external storage
                return " ".join(self.ext_left)
            path = cmd.split()[1]
            if path.endswith("/punctuation/punc.mb.zh_CN") and not self.punc_kept:
                return ""
            # external.tar has config/ and data/: the move put them here
            path = path.replace(phase.HOST_CONFIG, phase.EXTERNAL + "/config").replace(
                phase.HOST_DATA, phase.EXTERNAL + "/data")
            for prefix, t in self.tars.items():
                if path.startswith(prefix + "/"):
                    rel = path[len(prefix) + 1:]
                    # the preferences file is named after the package (restore_files renames it)
                    rel = rel.replace(f"{phase.PKG}_preferences", "io.github.sraw.youmo_preferences")
                    try:
                        return t.extractfile("./" + rel).read().decode()
                    except KeyError:
                        return ""
            return ""

    def test_the_fixtures_files_pass_every_item_but_an_edited_punctuation_table_left(self):
        import tarfile
        v = os.path.join(gates.FIXTURES, "v0.3.2")
        rows = [
            # the first start's moves made, the edited table deleted (ST-145): every item passes
            (False, []),
            # the fixture's edited punctuation table still there: 0.6.1 deletes it, so its item fails
            (True, ["中文标点"]),
        ]
        for punc_kept, failed in rows:
            with self.subTest(punc_kept=punc_kept), tarfile.open(os.path.join(v, "data.tar")) as data, \
                    tarfile.open(os.path.join(v, "external.tar")) as ext:
                res = phase.file_checks(self.FakeDevice({phase.DATA: data, phase.EXTERNAL: ext}, punc_kept=punc_kept))
                self.assertEqual(7, len(res))
                self.assertEqual(failed, [r["item"].split()[0] for r in res if not r["ok"]])

    def test_a_fixtures_tars_and_the_old_external_copies(self):
        with tempfile.TemporaryDirectory() as tmp:
            for v, tars in (("with", ("data", "external", "de")), ("without", ("data", "external"))):
                os.makedirs(os.path.join(tmp, v))
                for n in tars:
                    open(os.path.join(tmp, v, f"{n}.tar"), "w").close()
            saved, phase.FIXTURES = phase.FIXTURES, tmp
            try:
                self.assertEqual(["data", "external", "de"], phase.names("with"))
                self.assertEqual(["data", "external"], phase.names("without"))
                ext = "外部存储的旧副本已删 (Android/data config、data、theme)"
                rows = [
                    # gate 2, the move read back and the old copies deleted: passes
                    ("with", (), [True]),
                    # an old copy left after the first start: fails, naming it
                    ("with", (f"{phase.EXTERNAL}/config",), [False]),
                    # gate 3 (no version): not checked, the restore is what is under test
                    (None, (f"{phase.EXTERNAL}/config",), []),
                ]
                for version, ext_left, want in rows:
                    with self.subTest(version=version, ext_left=ext_left):
                        res = phase.file_checks(self.FakeDevice({}, ext_left=ext_left), version)
                        self.assertEqual(want, [r["ok"] for r in res if r["item"] == ext])
            finally:
                phase.FIXTURES = saved

    def test_a_missing_file_fails_every_item_but_the_punctuation_table(self):
        res = phase.file_checks(self.FakeDevice({}))
        # but 中文标点: no table at all is the stock punctuation, what 0.6.1 leaves
        self.assertEqual(["中文标点"], [r["item"].split()[0] for r in res if r["ok"]])

    def test_the_input_methods_out_of_order_fail(self):
        import io
        import tarfile
        profile = b"[Groups/0/Items/0]\nName=keyboard-us\n[Groups/0/Items/1]\nName=engine-pinyin\n"
        buf = io.BytesIO()
        with tarfile.open(fileobj=buf, mode="w") as t:
            info = tarfile.TarInfo("./config/profile")
            info.size = len(profile)
            t.addfile(info, io.BytesIO(profile))
        buf.seek(0)
        with tarfile.open(fileobj=buf) as t:
            res = {r["item"]: r for r in phase.file_checks(self.FakeDevice({phase.EXTERNAL: t}))}
        self.assertEqual((False, ["keyboard-us", "engine-pinyin"]), (res["输入法 拼音、英文、双拼 (profile)"]["ok"],
                                                                    res["输入法 拼音、英文、双拼 (profile)"]["got"]))


class TypedChecksTest(unittest.TestCase):
    """phase.typed_checks' learned-word item on a keyboard that offers [cands] for jingmiaoyu"""

    class FakeKeyboard:
        def __init__(self, cands):
            self.cands_, self.typed = cands, ""

        def open_page(self, page):
            self.typed = ""

        def im_label(self):
            return "拼音"

        def type(self, keys):
            self.typed = keys

        def cands(self):
            return self.cands_ if self.typed == "jingmiaoyu" else []

        def space(self):
            pass

        def field_text(self):
            return ""

    def learned(self, version, cands):
        saved = phase.home, phase.time.sleep

        def blocked(*args):
            raise phase.Blocked("no settings here")
        phase.home, phase.time.sleep = blocked, lambda s: None
        try:
            res = phase.typed_checks(self.FakeKeyboard(cands), version)
        finally:
            phase.home, phase.time.sleep = saved
        return [r["ok"] for r in res if r["item"].startswith("学到的词")]

    def test_the_learned_word_as_each_fixture_should_have_it(self):
        rows = [
            # a version whose learning this build reads: the learned word first
            ("v0.3.2", ["鲸喵屿", "鲸"], [True]),
            ("v0.3.2", ["鲸", "鲸喵屿"], [False]),
            # v0.3.0's learning is not read: another word first passes
            ("v0.3.0", ["鲸", "鲸喵屿"], [True]),
            ("v0.3.0", ["鲸喵屿"], [False]),
            # no candidates at all is typing broken, not the learning left unread
            ("v0.3.0", [], [False]),
        ]
        for version, cands, want in rows:
            with self.subTest(version=version, cands=cands):
                self.assertEqual(want, self.learned(version, cands))


class NotCheckedTest(unittest.TestCase):
    """ok None: an item the fixture could not exercise; neither a failure nor a silent pass"""
    ITEMS = [{"item": "a", "ok": True, "got": "x"}, {"item": "b", "ok": None, "got": "the fixture has none"}]

    def gate(self, tmp, items):
        g = object.__new__(gates.Gate)
        g.dir, g.rows, g.name = tmp, [], "t"
        g.new, g.new_pkg, g.new_ver = "new.apk", "pkg", "1"

        def phase_(pkg, *args):
            with open(args[1], "w") as f:
                json.dump(items, f)
            return True, "done"
        g.phase = phase_
        return g

    def report(self, items):
        with tempfile.TemporaryDirectory() as tmp:
            os.makedirs(os.path.join(tmp, "runs"))
            g = self.gate(tmp, items)
            g.checked("s", "pkg")
            saved, gates.UAT_DIR = gates.UAT_DIR, tmp
            try:
                verdict = g.report("t")
            finally:
                gates.UAT_DIR = saved
            [name] = os.listdir(os.path.join(tmp, "runs"))
            with open(os.path.join(tmp, "runs", name)) as f:
                return bool(verdict), f.read()

    def test_the_verdict_and_its_row(self):
        for why, items, passed, row in (
            ("not checked is no failure, but it is shown", self.ITEMS, True, "| s | PASS | NOT CHECKED b: the fixture has none |"),
            ("a false item still fails beside it", self.ITEMS + [{"item": "c", "ok": False, "got": "left"}], False,
             "| s | FAIL | c: left; NOT CHECKED b: the fixture has none |"),
        ):
            with self.subTest(why):
                verdict, text = self.report(items)
                self.assertEqual(passed, verdict)
                self.assertIn(row, text)

    def test_the_phase_summary_counts_them_apart(self):
        res = self.ITEMS + [{"item": "c", "ok": False, "got": "left"}]
        saved = phase.with_page
        phase.with_page = lambda d, run: res
        try:
            with tempfile.TemporaryDirectory() as tmp:
                line = phase.check(None, os.path.join(tmp, "out.json"))
        finally:
            phase.with_page = saved
        self.assertEqual("1/3 ok; failed: ['c']; not checked: ['b']", line)


class EmulatorTest(unittest.TestCase):
    """the gates on uat.py's emulator (B14): its snapshot up and down, the text pack before a new build's first start"""

    def test_the_gate_brings_up_and_down_uat_s_emulator(self):
        calls = []
        saved = gates.uat.up, gates.uat.down, gates.uat.avd_name, gates.uat.Device
        gates.uat.up, gates.uat.down = (lambda p: calls.append(("up", p))), (lambda p: calls.append(("down", p)))

        class Device:
            mark = ""

            def __init__(self, port):
                pass

            def sh(self, cmd):
                if cmd.startswith(f"cat {gates.GATE_MARK}"):
                    return Device.mark
                calls.append(("sh", cmd))
                return ""
        gates.uat.Device = Device
        marked = ("sh", f"echo gate > {gates.GATE_MARK}")
        try:
            for why, running, mark, keep, want in (
                ("nothing on the port: started from the snapshot, marked, killed after", "", "", False,
                 [("up", "5560"), marked, ("down", "5560")]),
                ("--keep: left up", "", "", True, [("up", "5560"), marked]),
                ("a gate's emulator left up: killed and started again, a clean device", gates.uat.AVD, "gate\n", False,
                 [("down", "5560"), ("up", "5560"), marked, ("down", "5560")]),
                # uat.py --devices auto reaches 5560 too: its emulator was killed in the middle of its run
                ("this AVD up without the gate's mark (a uat.py run's): the gate stops, nothing killed", gates.uat.AVD,
                 "", False, SystemExit),
            ):
                with self.subTest(why):
                    calls.clear()
                    Device.mark = mark
                    gates.uat.avd_name = lambda d, running=running: running
                    g = object.__new__(gates.Gate)
                    g.a = type("A", (), {"port": "5560", "keep": keep})()
                    g.serial = "emulator-5560"
                    if want is SystemExit:
                        with self.assertRaises(SystemExit):
                            g.up()
                        self.assertEqual([], calls)
                        continue
                    g.up()
                    g.down()
                    self.assertEqual(want, calls)
        finally:
            gates.uat.up, gates.uat.down, gates.uat.avd_name, gates.uat.Device = saved

    def test_main_runs_the_gate_asked_for(self):
        # main used to exit before any gate (redroid's runner): the gate called with its arguments, its verdict the status
        ran = []
        saved = sys.argv, gates.cmd_upgrade
        sys.argv = ["gates.py", "--port", "5560", "upgrade", "new.apk"]
        gates.cmd_upgrade = lambda a: ran.append((a.port, a.new)) or True
        try:
            with self.assertRaises(SystemExit) as e:
                gates.main()
        finally:
            sys.argv, gates.cmd_upgrade = saved
        self.assertEqual([("5560", "new.apk")], ran)
        self.assertEqual(0, e.exception.code)

    def test_what_a_backup_lost_or_gained_on_the_way(self):
        sent = ["setting\ta=1", "file\tandroid/shared_prefs/x.xml\t0", "file\tclipboard/favorites.json\t0", "word\t鲸喵屿\tx\t1"]
        for back, lost, want in (
            (sent, None, [True, True]),
            (["word\t鲸喵屿\tx\t1"], gates.ANDROID_ONLY.match, [False, True]),
            (["setting\ta=1", "word\t鲸喵屿\tx\t1"], gates.ANDROID_ONLY.match, [True, True]),
            # a count doubled is one word lost and another added
            (["setting\ta=1", "word\t鲸喵屿\tx\t2"], gates.ANDROID_ONLY.match, [False, False]),
        ):
            with self.subTest(back=back):
                items = gates.compared(sent, back, *([lost] if lost else []))
                self.assertEqual(want, [i["ok"] for i in items])

    def test_a_hop_may_lose_only_the_settings_its_platform_has_not(self):
        # a schema of its own: the real one moves a key to a platform with no change to the filter
        schema = {"settings": [
            {"key": "android_only", "platforms": ["android"], "store": "prefs"},
            {"key": "not_ohos", "platforms": ["android", "ios"], "store": "prefs"},
            {"key": "everywhere", "platforms": ["android", "ios", "ohos"], "store": "prefs"},
            {"key": "local_one", "platforms": ["android", "ios", "ohos"], "store": "prefs", "local": True},
            {"key": "a_row", "platforms": ["android", "ios", "ohos"], "store": "row"},
        ]}
        saved = gates.SCHEMA
        with tempfile.TemporaryDirectory() as d:
            gates.SCHEMA = os.path.join(d, "schema.json")
            with open(gates.SCHEMA, "w", encoding="utf-8") as f:
                json.dump(schema, f)
            try:
                ios, ohos = gates.not_on("ios"), gates.not_on("ohos")
            finally:
                gates.SCHEMA = saved
        self.assertTrue(ios("setting\tandroid_only=true") and ohos("setting\tandroid_only=true"))
        self.assertEqual((False, True), (ios("setting\tnot_ohos=true"), ohos("setting\tnot_ohos=true")))
        self.assertFalse(ios('setting\teverywhere="Enabled"') or ohos('setting\teverywhere="Enabled"'))
        self.assertTrue(ios("setting\tlocal_one=1") and ohos("setting\ta_row=1"))
        self.assertFalse(ios("word\t鲸喵屿\tx\t1"))

    def test_gate_3_hands_the_backup_round_both_ways_and_back(self):
        phases, turns = [], []

        class G:
            def __init__(self, a, name, new):
                self.a, self.dir, self.new, self.new_pkg, self.rows = a, "gate", new, "io.github.sraw.youmo.debug", []

            def up(self):
                pass

            def down(self):
                pass

            def uninstall(self, *p):
                pass

            def phase(self, pkg, *args):
                phases.append((pkg, args[0], os.path.basename(args[-1])))
                return True, "ok"

            def checked(self, scenario, pkg, version=None):
                pass

            def report(self, *a):
                return self.rows

        def youmo_backup(cmd, *args):
            if cmd == "again":
                turns.append((args[0], os.path.basename(args[1])))
            return ["word\t鲸喵屿\tx\t1"]
        saved = gates.Gate, gates.retarget, gates.upgrade_into, gates.youmo_backup, gates.empty_backup, gates.VERSIONS
        gates.Gate, gates.retarget, gates.upgrade_into = G, (lambda src, dst, pkg: dst), (lambda g, v: None)
        gates.youmo_backup, gates.empty_backup, gates.VERSIONS = youmo_backup, (lambda src, dst: dst), ("v0.3.2",)
        try:
            rows = gates.cmd_backups(type("A", (), {"new": "new.apk"})())
        finally:
            (gates.Gate, gates.retarget, gates.upgrade_into, gates.youmo_backup, gates.empty_backup,
             gates.VERSIONS) = saved
        self.assertEqual([("ios", "first.youmobackup"), ("ohos", "ios-ohos-ios.youmobackup"),
                          ("ohos", "first.youmobackup"), ("ios", "ohos-ios-ohos.youmobackup"),
                          ("windows", "first.youmobackup")], turns)
        self.assertEqual(["ios-ohos-ohos.youmobackup", "ohos-ios-ios.youmobackup", "windows-windows.youmobackup",
                          "empty.youmobackup", "ios-ohos-ohos.youmobackup", "v0.3.2-for-new.zip"],
                         [f for _, step, f in phases if step == "import"])
        self.assertTrue(rows and all(r[1] for r in rows), rows)


if __name__ == "__main__":
    unittest.main()

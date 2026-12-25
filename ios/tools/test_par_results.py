#!/usr/bin/env python3
"""par-results.py's summary of made-up shards: python3 ios/tools/test_par_results.py. No Xcode, no simulator."""
import pathlib
import subprocess
import sys
import tempfile
import unittest

TOOL = pathlib.Path(__file__).resolve().parent / "par-results.py"
UI = "Test Case '-[YoumoUITests.TypingUITests testMenu]' passed (3.0 seconds)."
UNIT = "Test Case '-[YoumoHarnessTests.TypingHarnessTests testNihao]' passed (1.0 seconds)."


class ParResultsTest(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.out = pathlib.Path(d.name)

    def shard(self, log, unit="0", status="0", run=""):
        d = self.out / "0"
        d.mkdir()
        (d / "tests.txt").write_text("testMenu\nunit\n")
        (d / "uitest.log").write_text("\n".join(log) + "\n")
        (d / "run.log").write_text(run)
        (d / "status").write_text(status + "\n")
        if unit is not None:
            (d / "unit.status").write_text(unit + "\n")

    def tool(self, mode, *args):
        return subprocess.run([sys.executable, TOOL, mode, self.out, "1", *args], capture_output=True, text=True)

    def summary(self):
        result = self.tool("summary", self.out / "durations.txt", "60")
        self.assertEqual("", result.stderr)
        return result.returncode, result.stdout

    def test_all_passed(self):
        self.shard([UNIT, UI])
        code, said = self.summary()
        self.assertEqual(0, code, said)
        self.assertIn("2 passed, 0 failed", said)

    def test_unit_tests_that_never_started_fail_the_run(self):
        self.shard([UI], unit=None, status="1")
        code, said = self.summary()
        self.assertEqual(1, code, said)
        self.assertIn("shard 0: the unit tests did not run to their end, 0 of them with a result", said)

    def test_none_of_the_unit_tests_run_fails_the_run(self):
        self.shard([UI], unit="1", status="1", run="no test ran for: -only-testing:YoumoTests\n")
        code, said = self.summary()
        self.assertEqual(1, code, said)
        self.assertIn("the unit tests ended with 1, 0 of them", said)

    def test_a_crash_in_the_unit_tests_fails_the_run(self):
        self.shard([UNIT, "Test Case '-[YoumoHarnessTests.TypingHarnessTests testLuan17]' started.", UI], unit="65", status="65")
        code, said = self.summary()
        self.assertEqual(1, code, said)
        self.assertIn("the unit tests ended with 65, 1 of them", said)

    def test_a_failed_assertion_is_named_and_not_retried(self):
        self.shard([UNIT.replace("passed", "failed"), UI,
                    "a.swift:1: error: -[YoumoHarnessTests.TypingHarnessTests testNihao] : 你 is not 好"], unit="65", status="65")
        self.assertEqual("\n", self.tool("retry").stdout)
        code, said = self.summary()
        self.assertEqual(1, code, said)
        self.assertIn("1 passed, 1 failed", said)
        self.assertIn("TypingHarnessTests/testNihao (shard 0): 你 is not 好", said)

    def test_a_test_over_time_is_retried_and_counts_as_its_retry(self):
        self.shard([UNIT, "Test Case '-[YoumoUITests.TypingUITests testMenu]' exceeded execution time allowance of 900 seconds.",
                    UI.replace("passed", "failed")], status="65")
        self.assertEqual("testMenu\n", self.tool("retry").stdout)
        code, said = self.summary()
        self.assertEqual(1, code, said)
        retry = self.out / "retry"
        retry.mkdir()
        (retry / "tests.txt").write_text("testMenu\n")
        (retry / "uitest.log").write_text(UI + "\n")
        code, said = self.summary()
        self.assertEqual(0, code, said)
        self.assertIn("retried: testMenu (shard 0, over time) -> passed", said)

    def test_a_shard_that_ended_with_a_failure_nothing_tells_of_fails_the_run(self):
        self.shard([UNIT, UI], status="65")
        code, said = self.summary()
        self.assertEqual(1, code, said)
        self.assertIn("shard 0: sim-test.sh ended with 65", said)


if __name__ == "__main__":
    unittest.main()

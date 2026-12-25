"""release-report.sh's `cell` and engine-data.sh's copy of it, `top1`, run as the scripts have them on tables laid out
as youmo-eval prints them: a column put before the one read moves it, not what is read. That youmo-eval prints them so
is held by lib/engine-rs/eval/tests/learning/measures.rs."""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

LIB = Path(__file__).resolve().parent.parent.parent


def function(name, script):
    return re.search(rf'^{name}\(\) \{{\n.*?^\}}\n', (LIB / script).read_text(), re.M | re.S).group()


CELL = function('cell', 'ime-eval/release-report.sh')
TOP1 = function('top1', 'ime-dict-tool/engine-data.sh')


def bash(code, table, *args):
    run = subprocess.run(['bash', '-c', code, 'bash', *args], input=table, capture_output=True, text=True, check=True)
    return run.stdout.rstrip('\n')


def cell(name, row, table):
    return bash(CELL + 'cell "$1" "$2"', table, name, row)


def render(*rows):
    widths = [max(len(r[i]) for r in rows) for i in range(len(rows[0]))]
    return '\n'.join('  '.join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths))).rstrip() for r in rows)


SCORES = render(
    ['group', 'n', 'miss', 'top1', 'char', 'top3', 'top5', 'p50 ms', 'p95 ms', 'p99 ms'],
    ['chat', '90', '0', '70.0% (+1.1)', '80.0% (+0.5)', '90.0% (+0.0)', '95.0% (-0.2)', '1.2', '3.4', '-'],
    ['all', '1064', '2', '96.8% (-0.3)', '98.1% (+0.0)', '99.0% (+0.1)', '99.5% (+0.0)', '10.2', '13.4', '20.0'])
FLIPS = render(['group', 'n', 'won', 'lost', 'p'], ['all', '1064', '12', '3', '3.5e-2'])
LEARN = '\n'.join(
    '%-28s %6s %8s %7s %7s %7s %6s' % r for r in [
        ('group', 'n', 'reached', 'top1', 'top3', 'page', 'KSC'),
        ('tune, typed a third time', '1064', '1064', '100.0%', '100.0%', '100.0%', '2.345'),
        ('held-out, learning nothing', '1064', '1060', '71.2%', '80.0%', '99.1%', '-')])


class Cell(unittest.TestCase):
    def test_a_rate_is_read_without_its_difference(self):
        self.assertEqual('96.8%', cell('top1', 'all', SCORES))
        self.assertEqual('70.0%', cell('top1', 'chat', SCORES))

    def test_a_table_after_another_has_columns_of_its_own(self):
        both = SCORES + '\n\n' + FLIPS
        self.assertEqual(['12', '3', '3.5e-2'], [cell(c, 'all', FLIPS) for c in ('won', 'lost', 'p')])
        self.assertEqual('96.8%', cell('top1', 'all', both))
        self.assertEqual('12', cell('won', 'all', both))

    def test_a_label_of_several_words_is_one_cell(self):
        self.assertEqual('100.0%', cell('top1', 'tune, typed a third time', LEARN))
        self.assertEqual('71.2%', cell('top1', 'held-out, learning nothing', LEARN))

    def test_a_column_or_row_that_is_not_there_is_empty(self):
        self.assertEqual('', cell('top9', 'all', SCORES))
        self.assertEqual('', cell('top1', 'none', SCORES))

    def test_engine_datas_copy_reads_the_first_tables_rate_over_all(self):
        self.assertEqual('96.8%', bash(TOP1 + 'top1', SCORES + '\n\n' + FLIPS))
        self.assertEqual('', bash(TOP1 + 'top1', FLIPS))

    def test_a_report_is_not_compared_with_itself(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / 'report.txt').write_text('the last release')
            env = {**os.environ, 'EVAL': 'false', 'DATA': 'x', 'MODELS': 'x', 'BASE': d}
            run = subprocess.run(['bash', LIB / 'ime-eval/release-report.sh', d + '/.'], env=env, capture_output=True, text=True)
            self.assertEqual((2, 'BASE is the <out dir>: give this run another\n'), (run.returncode, run.stdout))
            self.assertEqual('the last release', (Path(d) / 'report.txt').read_text())


if __name__ == '__main__':
    unittest.main()

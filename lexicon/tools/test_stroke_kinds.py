"""stroke_kinds.py gives each character one order, the mainland's way: rime-stroke's mainland list first, then
the parts as stroke-order.tsv writes them where rime-stroke has that order (Taiwan's 艹 too), else rime-stroke's
first order with its 艹 made the mainland's."""
import contextlib
import io
import os
import tempfile
import unittest
import zipfile

import stroke_kinds

RIME = """# Rime dictionary
---
name: stroke
...
乂\tnp
林\thspnhspn
芀\tshhszp
芔\tshhsszs
迊\thnzznnzzn
𠀀\thzs
# 以下詞條繼承自原碼表
乂\tpn
# 以下詞條為人手增加
# 超級筆畫
"""
TSV = "# shapes\n木\tH S P D\n艹\tH S S\n力\tHZG P\n"
CHAIZI = "林\t木 木\n芀\t艹 力\n芔\t屮 艹\n迊\t辶 帀\n"


def derive(levels=(), total=None, radical=None):
    return stroke_kinds.Derive(
        stroke_kinds.read_rime(RIME.splitlines(True)), stroke_kinds.read_tsv(TSV.splitlines(True)),
        stroke_kinds.read_chaizi(CHAIZI.splitlines(True)), total or {}, set(levels), radical or {})


class StrokeKindsTest(unittest.TestCase):

    def test_shapes_go_to_the_mainland_kinds(self):
        self.assertEqual('hhspnnz', stroke_kinds.kinds(['H', 'T', 'SG', 'P', 'D', 'N', 'HZG']))

    def test_rime_orders_are_kept_by_section(self):
        rime = stroke_kinds.read_rime(RIME.splitlines(True))
        self.assertEqual((['np'], ['pn'], [], []), rime['乂'])
        self.assertEqual((['hzs'], [], [], []), rime['𠀀'])

    def test_the_mainland_list_goes_first(self):
        self.assertEqual(('pn', 'rime-mainland'), derive().derive('乂'))

    def test_parts_as_written_here_where_rime_stroke_has_that_order(self):
        self.assertEqual(('hspnhspn', 'parts'), derive().derive('林'))
        # rime-stroke's 艹 is Taiwan's four strokes; the parts give the mainland's three
        self.assertEqual(('hsszp', 'parts'), derive().derive('芀'))

    def test_else_rime_strokes_first_order_its_grass_the_mainlands(self):
        self.assertEqual(('hssszs', 'rime-first'), derive(radical={'芔': '140'}).derive('芔'))
        self.assertEqual(('shhsszs', 'rime-first'), derive().derive('芔'))
        self.assertIsNone(derive().derive('人'))

    def test_and_by_its_parts_where_no_radical_says_so(self):
        # 艹 last in the splits is not on top: 芔 stays
        self.assertEqual(('shhsszs', 'rime-first'), derive().derive('芔'))
        self.assertEqual(('hnzznnzn', 'rime-first'), derive().derive('迊'))

    def test_one_of_the_8105_takes_the_parts_shapes_of_its_count(self):
        d = derive(levels={'林'}, total={'林': 8})
        self.assertEqual((['H', 'S', 'P', 'D', 'H', 'S', 'P', 'D'], 'hspnhspn', 'parts'), d.standard('林'))
        # no parts: the mainland list's one order of its count
        self.assertEqual((None, 'pn', 'rime-mainland'), derive(levels={'乂'}, total={'乂': 2}).standard('乂'))

    def test_a_doubled_part_takes_the_shapes_learned_at_its_own_place(self):
        d = stroke_kinds.Derive(
            stroke_kinds.read_rime(RIME.splitlines(True)), stroke_kinds.read_tsv((TSV + "林\tH S P D H S P N\n").splitlines(True)),
            stroke_kinds.read_chaizi(CHAIZI.splitlines(True)), {}, set(), {})
        self.assertEqual([['H', 'S', 'P', 'D', 'H', 'S', 'P', 'N']], d.composed_shapes('林'))

    def test_every_character_but_the_tsvs_is_written_from_the_bmp_and_the_8105(self):
        with tempfile.TemporaryDirectory() as tmp:
            def write(name, text):
                path = os.path.join(tmp, name)
                with open(path, 'w', encoding='utf-8') as f:
                    f.write(text)
                return path
            unihan = os.path.join(tmp, 'Unihan.zip')
            with zipfile.ZipFile(unihan, 'w') as z:
                z.writestr('Unihan_IRGSources.txt', 'U+6797\tkTotalStrokes\t8\n')
                z.writestr('Unihan_OtherMappings.txt', 'U+6797\tkTGH\t2013:1234\n')
            args = [write('stroke.dict.yaml', RIME), write('chaizi-jt.txt', CHAIZI), unihan, write('o.tsv', TSV)]
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                stroke_kinds.main(args)
            lines = [line for line in out.getvalue().splitlines() if not line.startswith('#')]
            self.assertEqual(['乂\tpn\trime-mainland', '林\thspnhspn\tparts', '芀\thsszp\tparts', '芔\tshhsszs\trime-first', '迊\thnzznnzn\trime-first'], lines)
            shapes = io.StringIO()
            with contextlib.redirect_stdout(shapes):
                stroke_kinds.main(args + ['--shapes'])
            self.assertEqual('林\tH S P D H S P D\n', shapes.getvalue())


if __name__ == '__main__':
    unittest.main()

#!/usr/bin/env python3
"""stroke_kinds.py <stroke.dict.yaml> <chaizi-jt.txt> <Unihan.zip> <stroke-order.tsv> > stroke-kinds.tsv: one
mainland-style stroke order for each character 笔画 types that lexicon/stroke-order.tsv has none of (the user,
2026-12-14: one order a character, the mainland's way, no Taiwan alternates, over every character typed before).

The characters: rime-stroke's of the BMP and the 通用规范汉字表's 8,105 (Unihan kTGH). For each, the first that
holds of:

- `rime-mainland`: rime-stroke's table inherited from the original (北大中文论坛's) list "for the mainland's
  glyphs" has the character apart: its first order there. (Its section of stroke.dict.yaml starts at
  「以下詞條繼承自原碼表」; it kept only orders the CNS 11643 table above it lacks.)
- `parts`: the character's parts (chaizi-jt.txt, in writing order, 辶 廴 last) in their orders as written here
  (stroke-order.tsv's, or made the same way), checked against one of rime-stroke's orders of the character,
  rime-stroke counting a 竖钩 as 折 or a 提 as 点 allowed (and Taiwan's 艹 and 辶 of four strokes).
- `rime-first`: rime-stroke's first order (CNS 11643's, or the 超级笔画 list's), its 艹 and 辶 as the mainland
  writes them where Unihan's radical says the character has them.

One of the 8,105 instead takes the original list's or CNS's orders of Unihan's count when they agree on one, the
parts' where they agree with one of those. Checked against stroke-order.tsv's 8,105 hidden one at a time, the
three give the tsv's kinds for 99.1%, 99.6% and 100% of them. `--shapes` instead prints stroke-order.tsv lines
(shapes) for the 8,105 whose parts give an order of these kinds, as the tsv's shapes of the parts write them.
"""
import collections
import functools
import io
import itertools
import sys
import zipfile

KIND = {'H': 'h', 'T': 'h', 'S': 's', 'SG': 's', 'P': 'p', 'D': 'n', 'N': 'n'}
# written last though chaizi-jt lists them first (这 = 辶 文)
LAST = {'辶', '廴'}
TAIWAN = {'艹': 'shhs', '辶': 'nzzn'}


def kinds(shapes):
    return ''.join(KIND.get(s, 'z') for s in shapes)


def read_rime(lines):
    """character: [orders of CNS 11643, of the original (mainland) list, added by hand, of 超级笔画]"""
    section, data, out = 0, False, {}
    for line in lines:
        if not data:
            data = line.rstrip() == '...'
            continue
        if line.startswith('#'):
            for i, mark in enumerate(('以下詞條繼承自原碼表', '以下詞條為人手增加', '超級筆畫')):
                if mark in line:
                    section = i + 1
            continue
        f = line.rstrip('\n').split('\t')
        if len(f) >= 2 and len(f[0]) == 1:
            out.setdefault(f[0], ([], [], [], []))[section].append(f[1])
    return out


def read_tsv(lines):
    out = {}
    for line in lines:
        if line.startswith('#') or not line.strip():
            continue
        f = line.rstrip('\n').split('\t')
        out[f[0]] = f[1].split()
    return out


def read_chaizi(lines):
    out = collections.defaultdict(list)
    for line in lines:
        f = line.rstrip('\n').split('\t')
        c = f[0].strip()
        if len(c) != 1:
            continue
        for way in f[1:]:
            parts = way.split()
            if len(parts) >= 2 and all(len(p) == 1 and p != c for p in parts) and parts not in out[c]:
                out[c].append(parts)
    return out


def read_unihan(zip_path):
    """(kTotalStrokes' first, the 8,105 by kTGH, kRSUnicode's radical)"""
    total, levels, radical = {}, set(), {}
    with zipfile.ZipFile(zip_path) as z:
        for name in ('Unihan_IRGSources.txt', 'Unihan_OtherMappings.txt'):
            for line in io.TextIOWrapper(z.open(name), encoding='utf-8'):
                f = line.rstrip('\n').split('\t')
                if len(f) != 3 or not f[0].startswith('U+'):
                    continue
                c = chr(int(f[0][2:], 16))
                if f[1] == 'kTotalStrokes':
                    total[c] = int(f[2].split()[0])
                elif f[1] == 'kTGH':
                    levels.add(c)
                elif f[1] == 'kRSUnicode':
                    radical[c] = f[2].split()[0].split('.')[0]
    return total, levels, radical


def relaxed(k, r):
    """[k] is [r] but for rime-stroke's 竖钩 as 折 or 提 as 点"""
    return len(k) == len(r) and all(a == b or (a == 's' and b == 'z') or (a == 'h' and b == 'n') for a, b in zip(k, r))


class Derive:
    def __init__(self, rime, tsv, chaizi, total, levels, radical):
        self.rime, self.tsv, self.chaizi = rime, tsv, chaizi
        self.total, self.levels, self.radical = total, levels, radical
        self.placed = collections.defaultdict(collections.Counter)
        self.learned = collections.defaultdict(collections.Counter)
        for _ in range(3):
            self._learn()
        self.kinds_of = functools.lru_cache(None)(self._kinds_of)
        self.derive = functools.lru_cache(None)(self._derive)

    def _known(self, p):
        if p in self.tsv:
            return self.tsv[p]
        return list(self.learned[p].most_common(1)[0][0]) if self.learned.get(p) else None

    # a part's shapes where it stands, as the tsv's characters write it (土 as 地's left ends in a 提), and the
    # shapes of parts the tsv lacks (氵 扌 宀), from characters they are the one unknown part of
    def _learn(self):
        for c, shapes in self.tsv.items():
            for way in self.chaizi.get(c, []):
                known = [self._known(p) for p in way]
                missing = [j for j, k in enumerate(known) if k is None]
                if not missing and sum(map(len, known)) == len(shapes):
                    slices, at = [], 0
                    for k in known:
                        slices.append(tuple(shapes[at:at + len(k)]))
                        at += len(k)
                    if all(kinds(s) == kinds(k) for s, k in zip(slices, known)):
                        for i, (p, s) in enumerate(zip(way, slices)):
                            self.placed[(p, i, len(way))][s] += 1
                elif len(missing) == 1:
                    j = missing[0]
                    size = len(shapes) - sum(len(k) for k in known if k)
                    at = sum(len(k) for k in known[:j])
                    before = [s for k in known[:j] for s in k]
                    after = [s for k in known[j + 1:] for s in k]
                    if size > 0 and kinds(shapes[:at]) == kinds(before) and kinds(shapes[at + size:]) == kinds(after):
                        self.learned[way[j]][tuple(shapes[at:at + size])] += 1

    def _part_shapes(self, p, i, n):
        if self.placed.get((p, i, n)):
            return list(self.placed[(p, i, n)].most_common(1)[0][0])
        return self._known(p)

    # the orders [way]'s parts are written in, as their places in [way]
    def _arrangements(self, way):
        order = list(range(len(way)))
        yield order
        if way[0] in LAST:
            yield order[1:] + order[:1]

    def composed_shapes(self, c):
        out = []
        for way in self.chaizi.get(c, []):
            for order in self._arrangements(way):
                # each by its own place: a doubled part's (木 木) second is not the first
                parts = [self._part_shapes(way[i], i, len(way)) for i in order]
                if all(parts):
                    out.append([s for part in parts for s in part])
        return out

    def every(self, c):
        return [o for section in self.rime.get(c, ()) for o in section]

    def _kinds_of(self, c, depth):
        known = self._known(c)
        if known:
            return kinds(known)
        found = self.derive(c, depth)
        return found[0] if found else None

    def _derive(self, c, depth=3):
        """(kinds, how) of a character outside the 8,105 the tsv lacks; None: rime-stroke has none"""
        r = self.rime.get(c)
        if r and r[1]:
            return r[1][0], 'rime-mainland'
        every = self.every(c)
        if depth > 0:
            for way in self.chaizi.get(c, []):
                for order in self._arrangements(way):
                    arrangement = [way[i] for i in order]
                    ks = [self.kinds_of(p, depth - 1) for p in arrangement]
                    if any(k is None for k in ks):
                        continue
                    k = ''.join(ks)
                    taiwan = ''.join(TAIWAN.get(p, x) for p, x in zip(arrangement, ks))
                    if any(relaxed(k, o) or relaxed(taiwan, o) for o in every):
                        return k, 'parts'
        if not r:
            return None
        first = (r[0] + r[2] + r[3])[0]
        if (self.radical.get(c) == '140' or self._ends_in(c, '艹', 0)) and first.startswith('shhs'):
            first = 'hss' + first[4:]
        elif (self.radical.get(c) == '162' or self._ends_in(c, '辶', 0)) and first.endswith('nzzn'):
            first = first[:-4] + 'nzn'
        return first, 'rime-first'

    def _ends_in(self, c, part, depth):
        """[c] starts with 艹 or ends with 辶 by chaizi's splits, which list 辶 first though it is written last"""
        if depth > 3:
            return False
        for way in self.chaizi.get(c, []):
            if way[0] == part or self._ends_in(way[-1] if part in LAST else way[0], part, depth + 1):
                return True
        return False

    def standard(self, c):
        """(shapes or None, kinds, how) of one of the 8,105 the tsv lacks"""
        r = self.rime.get(c, ([], [], [], []))
        count = self.total.get(c)
        mainland = r[1] if r[1] else r[0] + r[2] + r[3]
        want = [o for o in mainland if count in (None, len(o))]
        composed = [s for s in self.composed_shapes(c) if count in (None, len(s))]
        for s in composed:
            if kinds(s) in want:
                return s, kinds(s), 'parts'
        if len(set(want)) == 1:
            return None, want[0], 'rime-mainland' if r[1] else 'rime-first'
        for s in composed:
            if kinds(s) in self.every(c):
                return s, kinds(s), 'parts'
        if r[1]:
            return None, r[1][0], 'rime-mainland'
        counted = [o for o in self.every(c) if count in (None, len(o))]
        return None, (counted or self.every(c))[0], 'rime-first'

    def characters(self):
        return sorted({c for c in self.rime if ord(c) <= 0xFFFF} | self.levels, key=ord)


HEAD = """# One stroke order for each character 笔画 types and filters by that stroke-order.tsv has none of, by its
# kinds (h 横 s 竖 p 撇 n 点 z 折, the mainland's classes: 提 is 横, 竖钩 竖, 捺 点), and where it came from.
# Made by lexicon/tools/stroke_kinds.py from rime-stroke's stroke.dict.yaml (github.com/rime/rime-stroke at
# 1e8fff9b9494ddec23b0cbc526bcfd8171a6fd48, LGPL-3.0: CNS 11643's orders, 北大中文论坛's for the mainland's
# glyphs, 超级笔画's), kfcd/chaizi's chaizi-jt.txt (e177ab54, CC BY 3.0) and Unihan 17.0.0 (Unicode-3.0), with
# stroke-order.tsv; see the script for each `how`. LGPL-3.0, as the rime-stroke orders it is derived from (chaizi's
# splits, CC BY 3.0, build some of them by parts: a stroke's kind is close to a fact). Kept by hand from here on, as stroke-order.tsv is: a wrong
# order is corrected in place (git keeps what it was), a character given its shapes moves to stroke-order.tsv.
"""


def main(argv):
    shapes_mode = '--shapes' in argv
    args = [a for a in argv if a != '--shapes']
    if len(args) != 4:
        sys.exit(__doc__)
    rime_path, chaizi_path, unihan_path, tsv_path = args
    with open(rime_path, encoding='utf-8') as f:
        rime = read_rime(f)
    with open(chaizi_path, encoding='utf-8') as f:
        chaizi = read_chaizi(f)
    with open(tsv_path, encoding='utf-8') as f:
        tsv = read_tsv(f)
    d = Derive(rime, tsv, chaizi, *read_unihan(unihan_path))
    out = sys.stdout
    if not shapes_mode:
        out.write(HEAD)
    for c in d.characters():
        if c in tsv:
            continue
        if c in d.levels:
            shapes, k, how = d.standard(c)
            if shapes_mode:
                if shapes:
                    out.write(f'{c}\t{" ".join(shapes)}\n')
                continue
        elif shapes_mode:
            continue
        else:
            k, how = d.derive(c)
        out.write(f'{c}\t{k}\t{how}\n')


if __name__ == '__main__':
    main(sys.argv[1:])

#!/usr/bin/env python3
"""EngineDoorBenchmark's per-key rows summed up for the R4 rules (dev/design/rust-p4-android.md §3.6, §6.4).

  door_bench.py <name>.keys.tsv [...] [--boot 2000] [--skip-runs 1]

Per file and path: keys, door calls a key, total p50/p95/p99.9 ms, the first key of an input p95 (the read-ahead
after a commit runs untimed between inputs, so this is not its cost); for the Rust
paths the core p50 and the boundary (total - core) p50/p95 a key and the boundary p95 against the core p50.
Then each pair's ratio of p95 (and p99.9) Rust/Kotlin, the pairs' median and its bootstrap 90% interval:
not worse than Kotlin is median <= 1.00 and upper bound <= 1.10; the rule needs at least 3 pairs (n/a below), the
reported numbers 5. --skip-runs: the first runs dropped (by run id order), which a JIT still warming would bias.
"""
import argparse
import csv
import random
import statistics
import sys
from collections import defaultdict


def q(values, p):
    v = sorted(values)
    if not v:
        return float('nan')
    return v[min(len(v) - 1, int(p * len(v)))]


def boot(ratios, n, rnd):
    if len(ratios) < 2:
        return float('nan'), float('nan')
    meds = sorted(statistics.median(rnd.choice(ratios) for _ in ratios) for _ in range(n))
    return meds[int(0.05 * n)], meds[int(0.95 * n) - 1]


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('files', nargs='+')
    p.add_argument('--boot', type=int, default=2000)
    p.add_argument('--skip-runs', type=int, default=1)
    a = p.parse_args()
    rnd = random.Random(7)
    for f in a.files:
        rows = defaultdict(list)  # (run, path) -> rows
        with open(f) as fh:
            for r in csv.DictReader(fh, delimiter='\t'):
                rows[(r['run'], r['path'])].append(r)
        skipped = sorted({k[0] for k in rows}, key=lambda r: (len(r), r))[:a.skip_runs]
        rows = {k: v for k, v in rows.items() if k[0] not in skipped}
        paths = sorted({k[1] for k in rows}, key=lambda s: ['kotlin', 'jna', 'jni'].index(s) if s in ('kotlin', 'jna', 'jni') else 9)
        print(f'== {f}')
        print(f'runs skipped: {",".join(skipped) or "none"}')
        print('path\tkeys\tcalls/key\tp50\tp95\tp99.9\tfirst key of an input p95\tcore p50\tboundary p50\tboundary p95\tboundary p95 / core p50')
        per_run = defaultdict(dict)  # path -> run -> (p95, p999)
        for path in paths:
            total, core, bound, first, calls = [], [], [], [], []
            for (run, pth), rs in rows.items():
                if pth != path:
                    continue
                t = [int(r['total_ns']) / 1e6 for r in rs]
                per_run[path][run] = (q(t, 0.95), q(t, 0.999))
                total += t
                first += [int(r['total_ns']) / 1e6 for r in rs if r['first_after_commit'] == '1']
                if path != 'kotlin':
                    core += [int(r['core_ns']) / 1e6 for r in rs]
                    bound += [(int(r['total_ns']) - int(r['core_ns'])) / 1e6 for r in rs]
                    calls += [int(r['calls']) for r in rs]
            line = [path, str(len(total)), f'{statistics.mean(calls):.2f}' if calls else '-',
                    f'{q(total, .5):.3f}', f'{q(total, .95):.3f}', f'{q(total, .999):.3f}', f'{q(first, .95):.3f}']
            if core:
                c50, b95 = q(core, .5), q(bound, .95)
                line += [f'{c50:.3f}', f'{q(bound, .5):.4f}', f'{b95:.4f}', f'{b95 / c50 * 100:.1f}%' if c50 else '-']
            else:
                line += ['-'] * 4
            print('\t'.join(line))
        for path in paths:
            if path == 'kotlin' or 'kotlin' not in per_run:
                continue
            for i, what in enumerate(('p95', 'p99.9')):
                ratios = [per_run[path][r][i] / per_run['kotlin'][r][i] for r in per_run[path] if r in per_run['kotlin']]
                if not ratios:
                    continue
                lo, hi = boot(ratios, a.boot, rnd)
                med = statistics.median(ratios)
                ok = 'n/a' if len(ratios) < 3 else 'not worse' if med <= 1.0 and hi <= 1.10 else 'WORSE'
                print(f'{path}/kotlin {what}: pairs {len(ratios)}, median {med:.3f}, 90% [{lo:.3f}, {hi:.3f}] {ok}')
    return 0


if __name__ == '__main__':
    sys.exit(main())

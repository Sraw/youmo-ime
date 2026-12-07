#!/usr/bin/env python3
"""Keyboard performance, two builds compared on one device.

  perf.py A [B] [--pairs 3] [--runs 20] [--only press,anim] [--trace] [--out DIR]

A and B are commits (built in a git worktree of their own under DIR) or source trees (built as they
are). Each is built as the benchmark type (specs/testing.md) with its text pack; then run alternately,
A1 B1 B2 A2 A3 B3 ...: installed, the text pack imported through PackImportProvider (not gradle's
connected task: it uninstalls the app, and the pack with it), KeyboardPerfBaselineTest run with
`am instrument`, its `KeyboardPerf` lines kept. Without --only a run is two calls, every family but the
motion ones, then `anim,picture`, the logs joined: all rows in one call pass JUnit's 30 min on the 6T
(the memory and lower-face rows, which only that call has, are not measured). Without B, A is run `--pairs` times alone.

Writes DIR/<run>.perf.log, DIR/rows.tsv (a line a row and run) and DIR/table.md: each row's mean ms,
p90 ms, KiB a step and GCs a step, the runs' mean, B against A in percent; the frame, idle and anim
lines as they are. --trace: built profileable, the process stopped before atrace starts, and the
`canvas anim` sections of every thread (A1 on) summed up from DIR/<run>.trace.

Device: ANDROID_SERIAL (default 127.0.0.1:5599). --lock DIR: a mkdir mutex held for each run.

--cool C: each run waits for the battery at or below C °C; the battery and cpu4's schedutil `pl` are
logged in DIR/<run>.heat.log, sampled through the run (pl 0: the vendor's throttle, rust-p4-android.md §6).
"""
import argparse
import json
import os
import re
import socket
import statistics
import subprocess
import sys
import threading
import time

PKG = 'io.github.sraw.youmo.bench'
ABI = 'arm64-v8a'
TEST = 'org.fcitx.fcitx5.android.input.KeyboardPerfBaselineTest'
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def sh(*cmd, out=None, check=True, **kw):
    print('+', ' '.join(cmd), file=sys.stderr)
    if out:
        with open(out, 'w') as f:
            return subprocess.run(cmd, stdout=f, stderr=subprocess.STDOUT, check=check, **kw)
    return subprocess.run(cmd, check=check, **kw)


def adb(*args, **kw):
    return sh('adb', *args, **kw)


def git(path, *args):
    return subprocess.run(['git', '-C', path, *args], check=True, capture_output=True, text=True).stdout.strip()


def tree(rev, name, out):
    """A source tree for rev and the commit it is at: itself if a directory (its HEAD, + if it has
    changes), else a worktree checked out at exactly that commit, every run."""
    if os.path.isdir(rev):
        path = os.path.abspath(rev)
        dirty = git(path, 'status', '--porcelain', '--untracked-files=no')
        return path, git(path, 'rev-parse', '--short=9', 'HEAD') + ('+' if dirty else '')
    sha = git(ROOT, 'rev-parse', '--verify', rev + '^{commit}')
    path = os.path.join(out, 'wt-' + name)
    if os.path.exists(path):
        # only a worktree of its own: git -C in a plain directory would act on the repository above it
        top = subprocess.run(['git', '-C', path, 'rev-parse', '--show-toplevel'], capture_output=True, text=True).stdout.strip()
        if not os.path.isfile(os.path.join(path, '.git')) or os.path.realpath(top) != os.path.realpath(path):
            sys.exit(f'{path} exists and is not a git worktree of its own: move it away or pick another --out')
        sh('git', '-C', path, 'checkout', '--detach', '--force', sha)
    else:
        sh('git', '-C', ROOT, 'worktree', 'add', '--detach', path, sha)
        # local.properties: the SDK's path (never printed)
        lp = os.path.join(ROOT, 'local.properties')
        if os.path.exists(lp):
            os.symlink(lp, os.path.join(path, 'local.properties'))
    if git(path, 'rev-parse', 'HEAD') != sha:
        sys.exit(f'{path} is not at {rev} ({sha})')
    return path, sha[:9]


def build(path, trace):
    args = ['./gradlew', ':app:assembleBenchmark', ':app:assembleBenchmarkAndroidTest', ':app:packTextPack',
            '-Pyoumo.testBuildType=benchmark', '-PbuildABI=' + ABI]
    if trace:
        args.append('-PbuildProfileable=true')
    sh(*args, cwd=path)


def apks(path):
    out = os.path.join(path, 'app/build/outputs/apk')
    # the app is split by ABI: the phone's, exactly one; the test APK is not split
    app = [os.path.join(out, 'benchmark', f) for f in os.listdir(os.path.join(out, 'benchmark')) if f.endswith('.apk') and ABI in f]
    test = [os.path.join(out, 'androidTest/benchmark', f) for f in os.listdir(os.path.join(out, 'androidTest/benchmark')) if f.endswith('.apk')]
    if len(app) != 1 or len(test) != 1:
        raise RuntimeError(f'want one {ABI} benchmark APK and one test APK in {out}: {app} {test}')
    # the newest listing names the pack, as uat.py's pack_files: the version is not always v1
    packs = os.path.join(path, 'app/build/packs')
    listings = sorted((f for f in (os.listdir(packs) if os.path.isdir(packs) else [])
                       if f.startswith('youmo-text-v') and f.endswith('.json')),
                      key=lambda f: os.path.getmtime(os.path.join(packs, f)))
    if not listings:
        raise RuntimeError(f'no text pack listing in {packs}')
    with open(os.path.join(packs, listings[-1])) as f:
        pack = os.path.join(packs, json.load(f)['file'])
    return app[0], test[0], pack


# every family but the motion ones; the idle rows run once, with the second call's anim
FULL_ONLY = 'theme,shift,build,press,popup,rebuild'
FAILED = re.compile(r'FAILURES!!!|INSTRUMENTATION_FAILED|Process crashed|shortMsg|INSTRUMENTATION_CODE: 0')


def shell_out(*cmd):
    return subprocess.run(['adb', 'shell', *cmd], capture_output=True, text=True).stdout.strip()


def battery():
    m = re.search(r'temperature: (\d+)', shell_out('dumpsys', 'battery'))
    return int(m.group(1)) / 10 if m else float('nan')


def pl():
    return shell_out('cat', '/sys/devices/system/cpu/cpu4/cpufreq/schedutil/pl')


def cool(limit, log):
    """Waits for the battery at or below limit °C, the start's temperature and pl logged."""
    while (t := battery()) > limit:
        print(f'battery {t} °C > {limit}: waiting', file=sys.stderr)
        time.sleep(30)
    log.write(f'start\t{time.strftime("%H:%M:%S")}\tbattery {t}\tpl {pl()}\n')


class Heat(threading.Thread):
    """pl and the battery every few seconds while a run lasts."""
    def __init__(self, log):
        super().__init__(daemon=True)
        self.log, self.done, self.pls = log, threading.Event(), []

    def run(self):
        while not self.done.wait(5):
            p, t = pl(), battery()
            self.pls.append(p)
            self.log.write(f'sample\t{time.strftime("%H:%M:%S")}\tbattery {t}\tpl {p}\n')
            self.log.flush()


def run(tag, path, args, out):
    app, test, pack = apks(path)
    adb('uninstall', PKG, check=False, stdout=subprocess.DEVNULL)
    adb('uninstall', PKG + '.test', check=False, stdout=subprocess.DEVNULL)
    adb('install', '-r', '-g', app, stdout=subprocess.DEVNULL)
    adb('install', '-r', '-g', test, stdout=subprocess.DEVNULL)
    name = os.path.basename(pack)
    with open(pack, 'rb') as f:
        adb('shell', 'content', 'write', '--uri', f'content://{PKG}.uat.packs/{name}', stdin=f)
    adb('shell', 'content', 'call', '--uri', f'content://{PKG}.uat.packs', '--method', 'import', '--arg', name,
        out=f'{out}/{tag}.import.log')
    # a refused import still exits 0: without the text pack the run would measure the gate
    imported = open(f'{out}/{tag}.import.log', errors='ignore').read()
    if 'imported:text' not in imported and 'already:text' not in imported:
        raise RuntimeError(f'{tag}: the text pack was not imported, see {tag}.import.log')
    # a run of every row passes JUnit's 30 min on the 6T: without --only, the rows go in two calls, logs joined
    parts = [args.only] if args.only else [FULL_ONLY, 'anim,picture']
    heat_log = open(f'{out}/{tag}.heat.log', 'w')
    if args.cool:
        cool(args.cool, heat_log)
    heat = Heat(heat_log)
    heat.start()
    if args.trace:
        # a non-debuggable app's own sections show only when atrace names it, and it is running anew
        adb('shell', 'am', 'force-stop', PKG)
        adb('shell', 'atrace', '--async_start', '-b', '32768', '-a', PKG, 'view', 'gfx', 'dalvik', 'sched', 'input')
    try:
        inst, perf = [], []
        for i, only in enumerate(parts):
            adb('logcat', '-c')
            adb('shell', 'am', 'instrument', '-w', '-e', 'class', TEST, '-e', 'perfRuns', str(args.runs), '-e', 'perfOnly',
                only, f'{PKG}.test/androidx.test.runner.AndroidJUnitRunner', out=f'{out}/{tag}.inst{i}.log', check=False)
            adb('logcat', '-d', '-s', 'KeyboardPerf:I', out=f'{out}/{tag}.perf{i}.log')
            inst.append(open(f'{out}/{tag}.inst{i}.log', errors='ignore').read())
            perf.append(open(f'{out}/{tag}.perf{i}.log', errors='ignore').read())
            os.remove(f'{out}/{tag}.inst{i}.log')
            os.remove(f'{out}/{tag}.perf{i}.log')
            open(f'{out}/{tag}.inst.log', 'w').write(''.join(inst))
            open(f'{out}/{tag}.perf.log', 'w').write(''.join(perf))
            if FAILED.search(inst[-1]) or 'OK (' not in inst[-1]:
                break
    finally:
        heat.done.set()
        heat.join()
        heat_log.write(f'end\t{time.strftime("%H:%M:%S")}\tbattery {battery()}\tpl {pl()}\tthrottled {"0" in heat.pls}\n')
        heat_log.close()
        if args.trace:
            adb('shell', 'atrace', '--async_stop', out=f'{out}/{tag}.trace', check=False)
        # the anim rows' battery saver undone here too: a test killed midway leaves the phone "unplugged"
        adb('shell', 'cmd', 'power', 'set-mode', '0', check=False)
        adb('shell', 'dumpsys', 'battery', 'reset', check=False)
    if len(inst) < len(parts) or any(FAILED.search(x) or 'OK (' not in x for x in inst):
        raise RuntimeError(f'{tag}: the test failed, see {tag}.inst.log')


ROW = re.compile(r'KeyboardPerf: (.*)$')


def parse(file):
    """{(what, label): (mean, p90, KiB, gcs)} and the other lines (frames, anim, memory, scene) as text."""
    rows, other = {}, []
    for line in open(file, errors='ignore'):
        m = ROW.search(line.rstrip('\n'))
        if not m:
            continue
        f = m.group(1).split('\t')
        if len(f) < 3:
            continue
        s = '\t'.join(f[2:])
        mean = re.search(r'\tmean ([\d.]+)', s)
        p90 = re.search(r'dispatch to done [\d.]+ / ([\d.]+)', s) or re.search(r'to frame done [\d.]+ / ([\d.]+)', s)
        alloc = re.search(r'allocated (-?\d+) KiB', s)
        gcs = re.search(r'gcs ([\d.]+)', s)
        if mean and p90:
            rows[(f[0], f[1])] = (float(mean.group(1)), float(p90.group(1)), float(alloc.group(1)) if alloc else 0.0,
                                  float(gcs.group(1)) if gcs else 0.0)
        else:
            other.append((f[0], f[1], s))
    return rows, other


def anim_slices(trace):
    """Durations (ms) of the `canvas anim` sections, each thread's begin/end matched."""
    pat = re.compile(r'-(\d+)\s+\(.*?\)\s+\[\d+\].*?\s([\d.]+):\s+tracing_mark_write:\s+([BE])\|\d+(?:\|(.*))?$')
    stacks, out = {}, []
    for line in open(trace, errors='ignore'):
        m = pat.search(line.rstrip('\n'))
        if not m:
            continue
        s = stacks.setdefault(m.group(1), [])
        if m.group(3) == 'B':
            s.append(((m.group(4) or '').strip(), float(m.group(2))))
        elif s:
            name, t = s.pop()
            if name == 'canvas anim':
                out.append((float(m.group(2)) - t) * 1000)
    return out


def median(d):
    n = len(d)
    return (d[n // 2] + d[(n - 1) // 2]) / 2


def pct(b, a):
    return '—' if not a else '%+.0f%%' % ((b - a) / a * 100)


def table(runs, out, commits, failed):
    missing = [t for t in runs if t not in failed and not os.path.exists(f'{out}/{t}.perf.log')]
    ok = [t for t in runs if t not in failed and t not in missing]
    sides = sorted({t[0] for t in runs})
    parsed = {t: parse(f'{out}/{t}.perf.log') for t in ok}
    runs = ok
    keys = []
    for t in runs:
        keys += [k for k in parsed[t][0] if k not in keys]
    with open(f'{out}/rows.tsv', 'w') as f:
        f.write('run\twhat\tlabel\tmean\tp90\tkib\tgcs\n')
        for t in runs:
            for k, v in parsed[t][0].items():
                f.write('\t'.join([t, *k, *map(str, v)]) + '\n')

    def avg(side, k):
        vs = [parsed[t][0][k] for t in runs if t[0] == side and k in parsed[t][0]]
        return (tuple(statistics.mean(x) for x in zip(*vs)), len(vs)) if vs else None

    want = {s: sum(1 for t in runs if t[0] == s) for s in sides}

    def cell(c, side):
        if not c:
            return '—'
        (m, p, k, g), n = c
        return '%.1f / %.1f / %.0f / %.2f' % (m, p, k, g) + ('' if n == want[side] else f' (n {n})')
    lines = ['Commits measured: ' + ', '.join(f'{s} = {commits.get(s, "?")}' for s in sides), '',
             'Each cell: mean ms / p90 ms / KiB a step / GCs a step, the mean of the runs that passed (%s);'
             ' (n k): a row only k of them have.' % ', '.join(runs)]
    for t, why in failed.items():
        lines.append(f'**{t} failed, not counted**: {why}')
    for t in missing:
        lines.append(f'**{t}: no log, not counted**')
    lines += ['',
             '| row | ' + ' | '.join(sides) + (' | B against A |' if len(sides) == 2 else ' |'),
             '|---|' + '---|' * (len(sides) + (len(sides) == 2))]
    for k in keys:
        cells = [avg(s, k) for s in sides]
        line = '| %s | %s |' % (' | '.join(k), ' | '.join(cell(c, s) for s, c in zip(sides, cells)))
        if len(sides) == 2:
            a, b = cells
            line += ' %s |' % (' / '.join(pct(b[0][i], a[0][i]) for i in range(3)) if a and b else '—')
        lines.append(line)
    lines += ['', 'The other lines (frames, idle, anim, memory, scene, ...), each run:', '']
    for t in runs:
        for what, label, s in parsed[t][1]:
            lines.append(f'- {t} {what} | {label}: {s.strip()}')
        if os.path.exists(f'{out}/{t}.trace'):
            d = sorted(anim_slices(f'{out}/{t}.trace'))
            lines.append(f'- {t} trace canvas anim: n {len(d)}' +
                         (' median %.2f p90 %.2f ms' % (median(d), d[max(0, -(-len(d) * 9 // 10) - 1)]) if d else ''))
    open(f'{out}/table.md', 'w').write('\n'.join(lines) + '\n')
    print('\n'.join(lines))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('a')
    p.add_argument('b', nargs='?')
    p.add_argument('--pairs', type=int, default=3)
    p.add_argument('--runs', type=int, default=20)
    p.add_argument('--only', help='perfOnly: theme,shift,build,press,popup,rebuild,idle,anim,picture')
    p.add_argument('--trace', action='store_true')
    p.add_argument('--cool', type=float, help='wait for the battery at or below this many °C before each run')
    p.add_argument('--out', default=os.path.join(ROOT, 'build/perf'))
    p.add_argument('--lock', help='a directory made (mkdir) as a mutex for each run; waited for, never taken over')
    p.add_argument('--dry-run', action='store_true', help='check out the trees and print the commits and the order, nothing built or run')
    p.add_argument('--no-build', action='store_true', help='use what the trees have built')
    p.add_argument('--table', action='store_true', help='only write the table from the runs in --out')
    args = p.parse_args()
    os.environ.setdefault('ANDROID_SERIAL', '127.0.0.1:5599')
    os.makedirs(args.out, exist_ok=True)
    if args.b:
        order = [('A', 1), ('B', 1)] + [x for i in range(1, args.pairs) for x in
                                       ([('B', i + 1), ('A', i + 1)] if i % 2 else [('A', i + 1), ('B', i + 1)])]
    else:
        order = [('A', i + 1) for i in range(args.pairs)]
    runs = ['%s%d' % x for x in order]
    failed, commits = {}, {}
    if not args.table:
        trees = {'A': tree(args.a, 'a', args.out)}
        if args.b:
            trees['B'] = tree(args.b, 'b', args.out)
        commits = {s: c for s, (_, c) in trees.items()}
        open(f'{args.out}/commits.txt', 'w').write(''.join(f'{s} {c}\n' for s, c in commits.items()))
        print('commits:', commits, 'order:', ' '.join(runs))
        if args.dry_run:
            return
        if not args.no_build:
            for t, _ in trees.values():
                build(t, args.trace)
        try:
            for r in runs:
                for attempt in (1, 2):
                    if args.lock:
                        lock(args.lock)
                    try:
                        run(r, trees[r[0]][0], args, args.out)
                        failed.pop(r, None)
                        break
                    except Exception as e:  # a run failed: once more, then told in the table
                        failed[r] = f'{type(e).__name__}: {e}'
                        print(f'{r} attempt {attempt} failed: {failed[r]}', file=sys.stderr)
                    finally:
                        if args.lock:
                            unlock(args.lock)
        finally:
            json.dump(failed, open(f'{args.out}/failed.json', 'w'))
            table(runs, args.out, commits, failed)
        return
    if os.path.exists(f'{args.out}/commits.txt'):
        commits = dict(l.split() for l in open(f'{args.out}/commits.txt') if l.strip())
    if os.path.exists(f'{args.out}/failed.json'):
        failed = json.load(open(f'{args.out}/failed.json'))
    table(runs, args.out, commits, failed)


def lock(path):
    """mkdir as a mutex (other sessions use the same directory with mkdir/rmdir): waited for, never taken."""
    told = False
    while True:
        try:
            os.mkdir(path)
            break
        except FileExistsError:
            if not told:
                try:
                    who = open(os.path.join(path, 'owner')).read().strip()
                except OSError:
                    who = 'unknown (no owner file)'
                print(f'waiting for {path}, held by {who}', file=sys.stderr)
                told = True
            time.sleep(30)
    with open(os.path.join(path, 'owner'), 'w') as f:
        f.write(f'perf.py pid {os.getpid()} on {socket.gethostname()} since {time.strftime("%Y-%m-%d %H:%M:%S")}\n')


def unlock(path):
    try:
        os.remove(os.path.join(path, 'owner'))
    except FileNotFoundError:
        pass   # a lock taken by another tool (plain mkdir) has no owner file
    os.rmdir(path)

if __name__ == '__main__':
    main()

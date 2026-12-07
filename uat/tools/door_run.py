#!/usr/bin/env python3
"""EngineDoorBenchmark on a phone, block by block (rust-p4-android.md §6.1; the arguments in its class comment).

  door_run.py [--pairs 5] [--cool 33] [--limit N] [--parity] [--out DIR] BLOCK...

BLOCK is `set[:arg=value,...]` with the test's arguments less their `door` prefix, e.g.
`pinyin-chat:level=high,traditional=true` or `shuangpin-xiaohe:im=engine-shuangpin,scheme=Xiaohe`. Each pair is
its own `am instrument` (A B C, then C B A), after the battery is at or below --cool °C; pl and the battery are
sampled through it (perf.py's). A pair that saw pl 0 is kept apart (`<name>.throttled.keys.tsv`) and run once more.
--parity: the first pair also runs G7; --pairs 0: G7 alone, untimed. Writes DIR/<name>.keys.tsv (run = pair), .extra.tsv, .g7.tsv, .heat.tsv;
a DIR that already has <name>.keys.tsv is refused (two runs' pairs would merge).
The benchmark APK and its test APK are installed beforehand; ANDROID_SERIAL as perf.py.
"""
import argparse
import os
import subprocess
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import perf  # noqa: E402

TEST = 'org.fcitx.fcitx5.android.engine.EngineDoorBenchmark'
DEVICE_DIR = f'/sdcard/Android/data/{perf.PKG}/files/door'


def name_of(set_, a):
    im = a.get('im', 'engine-pinyin')
    im = im.split('engine-', 1)[1] if 'engine-' in im else im
    return f"{set_}-{im}-{a.get('keys', 'plain')}-{a.get('level', 'medium')}" + ('-tw' if a.get('traditional') == 'true' else '')


def instrument(set_, a, extra):
    args = ['adb', 'shell', 'am', 'instrument', '-w', '-e', 'class', TEST, '-e', 'doorSet', set_]
    for k, v in {**a, **extra}.items():
        args += ['-e', 'door' + k[0].upper() + k[1:], v]
    args.append(f'{perf.PKG}.test/androidx.test.runner.AndroidJUnitRunner')
    print('+', ' '.join(args), file=sys.stderr)
    r = subprocess.run(args, capture_output=True, text=True)
    return r.stdout + r.stderr


def pull(name, what, to):
    r = subprocess.run(['adb', 'shell', 'cat', f'{DEVICE_DIR}/{name}.{what}.tsv'], capture_output=True, text=True)
    return r.stdout.splitlines() if r.returncode == 0 else None


def append(path, header, rows, run):
    new = not os.path.exists(path)
    with open(path, 'a') as f:
        if new and header:
            f.write(header + '\n')
        for r in rows:
            f.write(f'{run}\t' + r.split('\t', 1)[1] + '\n' if run is not None else r + '\n')


def block(spec, args):
    set_, _, rest = spec.partition(':')
    a = dict(kv.split('=', 1) for kv in rest.split(',') if kv)
    if args.limit and 'limit' not in a:
        a['limit'] = str(args.limit)
    name = name_of(set_, a)
    if args.pairs == 0:
        # G7 alone, untimed
        log = instrument(set_, a, {'pairs': '0', 'paths': 'kotlin', 'parity': 'true'})
        open(os.path.join(args.out, f'{name}.inst.log'), 'a').write(log)
        if 'OK (' not in log:
            raise RuntimeError(f'{name}: the run failed, see {name}.inst.log')
        g7 = pull(name, 'g7', args.out) or []
        open(os.path.join(args.out, f'{name}.g7.tsv'), 'w').write(''.join(l + '\n' for l in g7))
        print('\n'.join(l for l in log.splitlines() if 'door ' in l), file=sys.stderr)
        return name
    # run ids start at 0 each call: rows of a run before would share door_bench's (run, path) keys
    if os.path.exists(os.path.join(args.out, f'{name}.keys.tsv')):
        raise SystemExit(f'{name}.keys.tsv is already in {args.out}: another --out, or move it away')
    heat = open(os.path.join(args.out, f'{name}.heat.tsv'), 'a')
    done, attempts = 0, 0
    while done < args.pairs and attempts < args.pairs * 2:
        attempts += 1
        order = ['kotlin', 'jna', 'jni'] if done % 2 == 0 else ['jni', 'jna', 'kotlin']
        heat.write(f'# pair {done} attempt {attempts} order {",".join(order)}\n')
        perf.cool(args.cool, heat)
        h = perf.Heat(heat)
        h.start()
        start = time.time()
        log = instrument(set_, a, {'pairs': '1', 'paths': ','.join(order),
                                   'parity': 'true' if args.parity and done == 0 and attempts == 1 else 'false'})
        h.done.set()
        h.join()
        throttled = '0' in h.pls
        heat.write(f'end\t{time.strftime("%H:%M:%S")}\tbattery {perf.battery()}\tpl {perf.pl()}\tthrottled {throttled}\t{time.time() - start:.0f} s\n')
        heat.flush()
        status = [l for l in log.splitlines() if 'door ' in l or 'FAIL' in l or 'Error' in l or 'OK (' in l]
        print('\n'.join(status), file=sys.stderr)
        open(os.path.join(args.out, f'{name}.inst.log'), 'a').write(log)
        if 'OK (' not in log:
            raise RuntimeError(f'{name}: the run failed, see {name}.inst.log')
        keys = pull(name, 'keys', args.out)
        extra = pull(name, 'extra', args.out)
        if not keys or not extra:
            raise RuntimeError(f'{name}: {DEVICE_DIR}/{name}.{"keys" if not keys else "extra"}.tsv not read from the device')
        if args.parity and attempts == 1:
            g7 = pull(name, 'g7', args.out) or []
            append(os.path.join(args.out, f'{name}.g7.tsv'), None, g7, None)
            print(f'{name}: G7 {len(g7)} differences', file=sys.stderr)
        target = 'throttled.keys' if throttled else 'keys'
        append(os.path.join(args.out, f'{name}.{target}.tsv'), keys[0], keys[1:], done if not throttled else f't{attempts}')
        append(os.path.join(args.out, f'{name}.{"throttled.extra" if throttled else "extra"}.tsv'), extra[0], extra[1:],
               done if not throttled else f't{attempts}')
        if not throttled:
            done += 1
    heat.close()
    return name


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('blocks', nargs='+')
    p.add_argument('--pairs', type=int, default=5)
    p.add_argument('--cool', type=float, default=33)
    p.add_argument('--limit', type=int)
    p.add_argument('--parity', action='store_true')
    p.add_argument('--out', default='door-out')
    args = p.parse_args()
    os.environ.setdefault('ANDROID_SERIAL', '127.0.0.1:5599')
    os.makedirs(args.out, exist_ok=True)
    for b in args.blocks:
        print(f'== {b}: {block(b, args)}', file=sys.stderr)


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""sim-test-par.sh's reading of its shards' logs (ios/build/par/<k>/ and retry/).
  par-results.py retry <out> <n>                        the tests to run again: over XCTest's time allowance, or never
                                                        finished (an assertion's failure is never retried)
  par-results.py summary <out> <n> <durations> <wall>   the counts, the failures, the retried; exit 1 on any failure,
                                                        a shard that ended with one or unit tests that never ran among them
"""
import os
import re
import sys

CASE = re.compile(r"Test Case '-\[(\w+)\.(\w+) (\w+)\]' (passed|failed|skipped) \(([0-9.]+) seconds\)")
OVERTIME = re.compile(r"Test Case '-\[\w+\.\w+ (\w+)\]' exceeded execution time allowance")
# sim-test.sh's own failures beside the tests'
TROUBLE = re.compile(r"over \d+$|is there$|inboxes|crashed|\.ips$|build first")


def read(path):
    return open(path, errors="replace").read() if os.path.exists(path) else ""


def shard(d):
    """[(target, class, test, result, secs, why)], tests over time, tests listed, sim-test.sh's troubles."""
    log = read(f"{d}/uitest.log")
    cases = []
    for m in CASE.finditer(log):
        why = re.search(rf"error: -\[{m[1]}\.{m[2]} {m[3]}\] : (.*)", log) if m[4] == "failed" else None
        cases.append((m[1], m[2], m[3], m[4], float(m[5]), why[1][:200] if why else ""))
    listed = read(f"{d}/tests.txt").split()
    troubles = [l for l in read(f"{d}/run.log").splitlines() if TROUBLE.search(l) and "Test Case" not in l][-8:]
    # the unit bundles are not run again: not started, or a crash in them, shows in how they ended alone
    if "unit" in listed and (ended := read(f"{d}/unit.status").strip()) != "0":
        troubles.append(f"the unit tests {f'ended with {ended}' if ended else 'did not run to their end'}, "
                        f"{sum(c[1] != 'TypingUITests' for c in cases)} of them with a result")
    status = read(f"{d}/status").strip() or "no status"
    # its last checks not reached: a crash of the keyboard or a file left behind would go unsaid, whatever the tests did
    if not os.path.exists(f"{d}/finished"):
        troubles.append(f"sim-test.sh ended with {status} before its checks after the tests (run.log)")
    # an end no test nor trouble tells of
    elif status != "0" and not troubles and all(c[3] != "failed" for c in cases) and not to_retry(cases, set(OVERTIME.findall(log)), listed):
        troubles.append(f"sim-test.sh ended with {status} (run.log)")
    return cases, set(OVERTIME.findall(log)), listed, troubles


def to_retry(cases, overtime, listed):
    finished = {c[2] for c in cases if c[1] == "TypingUITests"}
    failed_in_time = {c[2] for c in cases if c[3] == "failed" and c[2] not in overtime}
    return sorted((overtime | {t for t in listed if t != "unit" and t not in finished}) - failed_in_time)


def main():
    mode, out, n = sys.argv[1], sys.argv[2], int(sys.argv[3])
    shards = [shard(f"{out}/{k}") for k in range(n)]
    if mode == "retry":
        print(",".join(t for s in shards for t in to_retry(*s[:3])))
        return 0
    durations, wall = sys.argv[4], int(sys.argv[5])
    times = {}
    if os.path.exists(durations):
        for line in open(durations):
            name, secs = line.split()
            times[name] = float(secs)
    counts = {"passed": 0, "failed": 0, "skipped": 0}
    failed, troubles, again = [], [], []
    for k, (cases, overtime, listed, said) in enumerate(shards):
        unit = 0.0
        retried = set(to_retry(cases, overtime, listed))
        for target, cls, test, result, secs, why in cases:
            if test in retried:
                continue
            counts[result] += 1
            if cls == "TypingUITests":
                times[test] = secs
            else:
                unit += secs
            if result == "failed":
                failed.append(f"{target}.{cls}/{test} (shard {k})" + (f": {why}" if why else ""))
        if "unit" in listed:
            times["unit"] = unit
        again += [(t, k, t in overtime) for t in sorted(retried)]
        troubles += [f"shard {k}: {l[:200]}" for l in said]
    retry = shard(f"{out}/retry")
    if os.path.isdir(f"{out}/retry"):
        results = {c[2]: c for c in retry[0] if c[1] == "TypingUITests"}
        for t in retry[2]:
            if not any(t == a[0] for a in again):
                again.append((t, None, False))
        lines = []
        for t, k, over in again:
            c = results.get(t)
            result = c[3] if c and t not in retry[1] else "did not finish"
            counts[result if result in counts else "failed"] += 1
            where = f"shard {k}, {'over time' if over else 'did not finish'}" if k is not None else "asked"
            lines.append(f"  retried: {t} ({where}) -> {result}" + (f": {c[5]}" if c and c[5] else ""))
            if result not in ("passed", "skipped"):
                failed.append(f"YoumoUITests.TypingUITests/{t} (retry): {result}" + (f": {c[5]}" if c and c[5] else ""))
        troubles += [f"retry: {l[:200]}" for l in retry[3]]
    else:
        lines = []
        for t, k, over in again:
            counts["failed"] += 1
            failed.append(f"YoumoUITests.TypingUITests/{t} (shard {k}): {'over time' if over else 'did not finish'}, not retried")
    if n:
        with open(durations, "w") as f:
            for name in sorted(times):
                f.write(f"{name} {times[name]:.1f}\n")
    print(f"\n{f'{n} simulators' if n else 'retry alone'}, {wall // 3600}h{wall % 3600 // 60:02d}m{wall % 60:02d}s: "
          f"{counts['passed']} passed, {counts['failed']} failed, {counts['skipped']} skipped (unit and UI tests)")
    for line in lines:
        print(line)
    for line in failed:
        print("  failed:", line)
    for line in troubles:
        print(" ", line)
    return 1 if failed or troubles else 0


if __name__ == "__main__":
    sys.exit(main())

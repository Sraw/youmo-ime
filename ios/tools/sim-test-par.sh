#!/bin/bash
# sim-test.sh's `all` on several simulators at once: the UI tests (TypingUITests, its extensions in ios/UITests) split
# into shards by each test's last time, the unit tests and testNoFullAccess in one of them; each shard is sim-test.sh
# with its list on a simulator of its own made for the run (its own data: a first run, set up as the serial run is),
# the app built once (build.sh's build-for-testing) and each run with test-without-building. One summary at the end;
# the simulators are deleted however the run ends. sim-test.sh <pack> all runs this.
#   ios/tools/sim-test-par.sh <text.youmopack> [--retry <test>[,<test>…]]
# A test over XCTest's time allowance, or never finished, runs once more after the shards, alone on a simulator of its
# own with nothing else running, and counts as its retry does (listed as retried); a test that failed an assertion is
# not retried. Under four simulators a test's app at times never goes idle, each tap then waiting XCTest's 60 s.
# --retry: only that retry, of the tests given (no shards).
# Tests of time that the other simulators' load makes late (QUIET) run alone in a quiet lane once the shards are done,
# on the first shard's simulator.
# ONLY: these tests (by commas) instead of all, and no unit tests: sim-test.sh's smoke.
# SIMS: the most simulators (default 4); fewer when the Mac's free memory (free + inactive pages) has not SIM_GB
#   (default 2) for each.
# STAGGER_S: seconds between the shards' starts (default 45): four boots and pack imports at once overloaded the Mac
#   and left a test's app never idle, each of its taps waiting XCTest's 60 s.
# SHOTS, CONFIGURATION, IMPORT, LEVEL_LIMIT_MB, TEST_TIMEOUT_S, THEME_DIR: as sim-test.sh's, for every shard.
# ios/build/par/<k>/: shard k's run.log (sim-test.sh's output) and status (its exit code), uitest.log (xcodebuild's), its result bundles.
# ios/build/test-durations.txt: each test's seconds in the last run, which the next splits by (without it the serial
# run's ios/build/uitest.log; a test with no time counts as the median).
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
PACK=${1:?usage: sim-test-par.sh <text.youmopack> [--retry <tests>]}
RETRY=""
if [ "${2:-}" = --retry ]; then RETRY=${3:?usage: sim-test-par.sh <text.youmopack> --retry <test>[,<test>…]}; fi
[ -f "$PACK" ] || { echo "no pack: $PACK" >&2; exit 1; }
CONFIGURATION=${CONFIGURATION:-Debug}
APP=$IOS/build/dd/Build/Products/$CONFIGURATION-iphonesimulator/Youmo.app
[ -d "$APP" ] || { echo "build first: ios/tools/build.sh" >&2; exit 1; }
SHOTS=${SHOTS:-$IOS/build/shots}
OUT=$IOS/build/par
DURATIONS=$IOS/build/test-durations.txt
began=$(date +%s)

# simulators a run killed outright left: their maker's pid (in the name) runs no more
xcrun simctl list devices | sed -n 's/^ *youmo-par-\([0-9]*\)-[0-9]* (\([0-9A-F-]*\)).*/\1 \2/p' |
  while read -r pid udid; do
    if ! kill -0 "$pid" 2>/dev/null; then
      xcrun simctl shutdown "$udid" 2>/dev/null || true
      xcrun simctl delete "$udid" || true
    fi
  done

free_gb=$(vm_stat | awk '/page size of/ { p = $8 } /^Pages (free|inactive|speculative):/ { sub(/\.$/, "", $NF); n += $NF }
  END { printf "%d", n * p / 1073741824 }')
N=$(( free_gb / ${SIM_GB:-2} ))
[ "$N" -le "${SIMS:-4}" ] || N=${SIMS:-4}
[ "$N" -ge 1 ] || N=1
[ -n "$RETRY" ] || echo "$N simulators (${free_gb} GB free)"

# the tests: TypingUITests' own and its extensions' (UatLoop is uat.py's), not those compiled for a phone alone: asked
# for here they run nothing
ALL=$(grep -lE '^(final )?(class|extension) TypingUITests\b' "$IOS"/UITests/*.swift |
  xargs sed -nE -e '/^ *#if !targetEnvironment\(simulator\)/,/^ *#endif/d' -e 's/^[[:space:]]*(@[A-Za-z]+[[:space:]]+)?func (test[A-Za-z0-9_]*)\(.*/\2/p' | sort -u)
UNIT=unit
if [ -n "${ONLY:-}" ]; then
  for t in ${ONLY//,/ }; do grep -qx "$t" <<<"$ALL" || { echo "no such UI test: $t" >&2; exit 1; }; done
  ALL=$(tr , '\n' <<<"$ONLY" | sort -u)
  UNIT=""
else
  # the App Store's pictures, made when asked for by name
  ALL=$(grep -vx testStoreScreens <<<"$ALL")
fi
# the quiet lane: tests of time that the other simulators' load makes late, run alone once the shards are done
QUIET="testEdgeKeysAnswerAtOnce test7StoreWanted testMenuGoes testLetGo testLetGoSameKind testCandidateMenu testExpanded"
TESTS=$(for t in $ALL; do case " $QUIET " in (*" $t "*) ;; (*) echo "$t" ;; esac; done)
# `if`, not `&&`: a quiet test missing from ONLY's list would end the loop false and, under pipefail, the script
QUIET_LIST=$(for t in $QUIET; do if grep -qx "$t" <<<"$ALL"; then echo "$t"; fi; done | paste -sd, -)
[ -z "$RETRY" ] || QUIET_LIST=""

# longest first, each to the shard with the least so far; `unit` is the unit tests, testNoFullAccess has a reboot
# more. One list a line, by commas.
mkdir -p "$IOS/build"
[ -z "$RETRY" ] || N=0
python3 - "$N" "$DURATIONS" "$IOS/build/uitest.log" $TESTS $UNIT > "$IOS/build/par-lists.txt" <<'PY'
import os, re, statistics, sys
n, durations, serial_log, tests = int(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4:]
if n == 0:
    sys.exit()
known = {}
if os.path.exists(durations):
    for line in open(durations):
        name, secs = line.split()
        known[name] = float(secs)
elif os.path.exists(serial_log):
    unit = 0.0
    for m in re.finditer(r"Test Case '-\[(\w+)\.(\w+) (\w+)\]' \w+ \(([0-9.]+) seconds\)", open(serial_log, errors="replace").read()):
        if m[2] == "TypingUITests":
            known[m[3]] = float(m[4])
        else:
            unit += float(m[4])
    if unit:
        known["unit"] = unit
median = statistics.median(known.values()) if known else 60.0
cost = {t: known.get(t, median) + (60 if t == "testNoFullAccess" else 0) for t in tests}
shards = [[0.0, []] for _ in range(n)]
for t in sorted(tests, key=lambda t: -cost[t]):
    s = min(shards, key=lambda s: s[0])
    s[0] += cost[t]
    s[1].append(t)
for total, names in shards:
    if not names:
        continue
    print(",".join(sorted(names)))
    print(f"  shard: {len(names)} tests, ~{total / 60:.0f} min", file=sys.stderr)
PY
LISTS=()
[ -n "$RETRY" ] || while IFS= read -r line; do LISTS+=("$line"); done < "$IOS/build/par-lists.txt"
N=${#LISTS[@]}
# only quiet ones asked: they are the one shard
if [ "$N" -eq 0 ] && [ -n "$QUIET_LIST" ]; then LISTS=("$QUIET_LIST"); QUIET_LIST=""; N=1; fi

UDIDS=()
PIDS=()
# a process and all it started
kill_tree() {
  local c
  for c in $(pgrep -P "$1" 2>/dev/null); do kill_tree "$c"; done
  kill "$1" 2>/dev/null || true
}
cleanup() {
  trap - EXIT INT TERM
  local p u
  for p in ${PIDS[@]+"${PIDS[@]}"}; do kill_tree "$p"; done
  for u in ${UDIDS[@]+"${UDIDS[@]}"}; do
    xcrun simctl shutdown "$u" 2>/dev/null || true
    xcrun simctl delete "$u" 2>/dev/null || echo "not deleted: simulator $u" >&2
  done
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

RUNTIME=$(xcrun simctl list runtimes available | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9-]*\)$/\1/p' | tail -1)
rm -rf "$OUT"
for ((k = 0; k < N; k++)); do
  UDIDS+=("$(xcrun simctl create "youmo-par-$$-$k" "iPhone 17" "$RUNTIME")")
done
for ((k = 0; k < N; k++)); do
  d=$OUT/$k
  mkdir -p "$d"
  echo "${LISTS[$k]}" | tr , '\n' > "$d/tests.txt"
  SIM_UDID=${UDIDS[$k]} OUT_DIR=$d SHOTS=$d/shots "$IOS/tools/sim-test.sh" "$PACK" "${LISTS[$k]}" > "$d/run.log" 2>&1 &
  PIDS+=($!)
  echo "shard $k: simulator ${UDIDS[$k]}, $(wc -l < "$d/tests.txt" | tr -d ' ') tests, $d/run.log"
  [ "$k" -eq $((N - 1)) ] || sleep "${STAGGER_S:-45}"
done
for ((k = 0; k < N; k++)); do
  s=0
  wait "${PIDS[$k]}" || s=$?
  echo "$s" > "$OUT/$k/status"
  echo "shard $k done ($s) at $(( ($(date +%s) - began) / 60 )) min"
done
# the quiet lane on the first shard's simulator, nothing else running; par-results.py reads it as one more shard
if [ -n "$QUIET_LIST" ]; then
  d=$OUT/$N
  mkdir -p "$d"
  echo "$QUIET_LIST" | tr , '\n' > "$d/tests.txt"
  echo "quiet lane: $QUIET_LIST"
  SIM_UDID=${UDIDS[0]} OUT_DIR=$d SHOTS=$d/shots "$IOS/tools/sim-test.sh" "$PACK" "$QUIET_LIST" > "$d/run.log" 2>&1 &
  PIDS+=($!)
  s=0
  wait $! || s=$?
  echo "$s" > "$d/status"
  echo "quiet lane done ($s) at $(( ($(date +%s) - began) / 60 )) min"
  N=$((N + 1))
fi

# the shards' screenshots and footprints where the serial run puts them
mkdir -p "$SHOTS"
: > "$SHOTS/footprint.txt"
for ((k = 0; k < N; k++)); do
  d=$OUT/$k/shots
  [ -d "$d" ] || continue
  find "$d" -maxdepth 1 -name '*.png' -exec mv -f {} "$SHOTS/" \;
  cat "$d/footprint.txt" >> "$SHOTS/footprint.txt" 2>/dev/null || true
done

[ -n "$RETRY" ] || RETRY=$(python3 "$IOS/tools/par-results.py" retry "$OUT" "$N")
if [ -n "$RETRY" ]; then
  d=$OUT/retry
  mkdir -p "$d"
  echo "$RETRY" | tr , '\n' > "$d/tests.txt"
  UDIDS+=("$(xcrun simctl create "youmo-par-$$-retry" "iPhone 17" "$RUNTIME")")
  echo "retrying alone: $RETRY"
  SIM_UDID=${UDIDS[${#UDIDS[@]}-1]} OUT_DIR=$d SHOTS=$d/shots "$IOS/tools/sim-test.sh" "$PACK" "$RETRY" > "$d/run.log" 2>&1 &
  PIDS+=($!)
  s=0
  wait $! || s=$?
  echo "$s" > "$d/status"
  find "$d/shots" -maxdepth 1 -name '*.png' -exec mv -f {} "$SHOTS/" \; 2>/dev/null || true
  cat "$d/shots/footprint.txt" >> "$SHOTS/footprint.txt" 2>/dev/null || true
fi
python3 "$IOS/tools/par-results.py" summary "$OUT" "$N" "$DURATIONS" "$(( $(date +%s) - began ))"

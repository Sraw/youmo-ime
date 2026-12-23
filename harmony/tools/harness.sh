#!/bin/sh
# The keyboard's test harness (entry/src/ohosTest/ets/harness and test/*Harness.test.ets) on an emulator, strictly: what a
# case needs and lacks fails it, and the run passes only when every case expected logged both its HARNESS-RAN and its
# HARNESS-DONE (hypium has no "skipped": a case returning early passes). No case run is a failure, nor may the app or the
# keyboard crash or freeze meanwhile.
# harness.sh [unit|<Class>/<case>]: all the harness's cases, or one, which must be among them.
# HDC_SERIAL: the device (default hdc's only one); HARNESS_NO_BUILD=1 installs the HAPs as last built; the rest as for
# build-hap.sh (TEXT_PACK, YOUMO_ORT_DIR). Each case's outcome goes to entry/build/harness-results.tsv, which
# uat.py harmony-unit records against the cases' // @Uat.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
# the test HAP is signed by the default profile: an app HAP signed by another would not install beside it
[ -z "${YOUMO_OHOS_PROFILE:-}" ] || { echo "YOUMO_OHOS_PROFILE is build-hap.sh's alone, not harness.sh's (unset it)" >&2; exit 1; }
deveco="${DEVECO:-/Applications/DevEco-Studio.app/Contents}"
hdc="$deveco/sdk/default/openharmony/toolchains/hdc${HDC_SERIAL:+ -t $HDC_SERIAL}"
bundle=io.github.sraw.youmo
export DEVECO_SDK_HOME="$deveco/sdk"
export PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH"
tests="$here/../entry/src/ohosTest/ets"
sources="$(ls "$tests"/harness/*.test.ets "$tests"/test/*Harness.test.ets 2>/dev/null || true)"
# harnessCase('<Class>/<case>', ...) is how every harness case starts
expected="$(cat $sources | grep -o "harnessCase('[A-Za-z0-9]*/[A-Za-z0-9]*'" | sed "s/harnessCase('//; s/'//" | sort)"
[ -n "$expected" ] || { echo "harness: no case found in $tests" >&2; exit 1; }
# hypium's failure lines name the case without its class: a name twice would be read against the wrong one
twice="$(echo "$expected" | sed 's#.*/##' | sort | uniq -d)"
[ -z "$twice" ] || { echo "harness: case names used twice: $twice" >&2; exit 1; }
case "${1:-unit}" in
  unit)
    classes="$(echo "$expected" | cut -d/ -f1 | sort -u | paste -sd, -)" ;;
  */*)
    echo "$expected" | grep -qx "$1" || { echo "harness: no case $1 (harness.sh lists them in its failure)" >&2; echo "$expected" >&2; exit 1; }
    expected="$1"
    classes="$(echo "$1" | tr / '#')" ;;
  *)
    echo "usage: harness.sh [unit|<Class>/<case>]" >&2; exit 2 ;;
esac
if [ "${HARNESS_NO_BUILD:-}" != 1 ]; then
  "$here/build-hap.sh"
  (cd "$here/.." && "$deveco/tools/hvigor/bin/hvigorw" --mode module -p module=entry@ohosTest -p isOhosTest=true \
    -p product=default -p buildMode=test assembleHap --no-daemon)
fi
out="$here/../entry/build/default/outputs"
# the text pack, installed with the app
pack_hsp="$here/../textpack/build/default/outputs/default/textpack-default-signed.hsp"
[ -f "$pack_hsp" ] || { echo "no text pack beside the HAP: build with TEXT_PACK" >&2; exit 1; }
put_all() {
  $hdc install -r "$out/default/entry-default-signed.hap" "$out/ohosTest/entry-ohosTest-signed.hap"
  # after them: hdc sends one at a time, in its own order, and a module does not go on an app of another version
  $hdc install -r "$pack_hsp"
}
installed="$(put_all)"
# a HAP signed otherwise (another build's, uat.py's) is in the way: taken off, its data with it
if echo "$installed" | grep -q 'sign info inconsistent'; then
  $hdc uninstall $bundle >/dev/null
  installed="$(put_all)"
fi
echo "$installed" | grep -q 'failed to install' && { echo "$installed" >&2; exit 1; }
# our own crashes and freezes: the system brings the keyboard back by itself, so a case after one may still pass
faults() {
  # hdc's status says nothing of the shell's: the last word does
  listed="$($hdc shell 'ls /data/log/faultlog/faultlogger/ && echo listed' | tr -d '\r')"
  [ "$(echo "$listed" | tail -1)" = listed ] || { echo "harness: the fault logs cannot be read: $listed" >&2; return 1; }
  echo "$listed" | tr ' ' '\n' | grep -E "^(jscrash|cppcrash|appfreeze|sysfreeze|rustpanic)-$bundle[-:]" | sort || true
}
faulted="$(faults)" || exit 1
# the emulator's screen reader starts by itself at times, and changes what the keyboard does
$hdc shell aa force-stop com.huawei.hmos.screenreader >/dev/null 2>&1 || true
# the default 256 KB drops the first cases' HARNESS lines of a whole run
$hdc shell hilog -G 16M >/dev/null
$hdc shell hilog -r >/dev/null
report="$($hdc shell aa test -b $bundle -m entry_test -s unittest OpenHarmonyTestRunner -s class "$classes" \
  -s youmoStrict 1 -s timeout 300000)"
echo "$report" | grep -E 'stream=|Tests run' | grep -v 'stream=$' || true
log="$($hdc shell hilog -x -D 0x5970 | grep -o 'HARNESS-[A-Z]* [A-Za-z0-9/]*' || true)"
ran="$(echo "$log" | sed -n 's/^HARNESS-RAN //p' | sort)"
done_="$(echo "$log" | sed -n 's/^HARNESS-DONE //p' | sort)"
count="$(echo "$expected" | wc -l | tr -d ' ')"
fail=0
# each case's outcome for uat.py harmony-unit: <Class>/<case>, 通过/失败/阻塞, why
results="$here/../entry/build/harness-results.tsv"
# the commit the outcomes are of, which uat.py harmony-unit holds to the one it records: built from uncommitted
# changes, new files among them, they are no commit's, and -dirty makes it refuse them
dirty=""
{ git -C "$here" diff --quiet HEAD && [ -z "$(git -C "$here" ls-files --others --exclude-standard -- :/harmony :/lib)" ]; } ||
  dirty="-dirty"
echo "# $(git -C "$here" rev-parse HEAD)$dirty" > "$results"
for c in $expected; do
  echo "$ran" | grep -qx "$c" || { echo "harness: $c did not run" >&2; fail=1; printf '%s\t阻塞\t没有跑\n' "$c" >> "$results"; continue; }
  why="$(echo "$report" | grep -o "stream=[A-Za-z]* in ${c#*/},.*" | head -1 | sed 's/^stream=//' | tr '\t' ' ' || true)"
  if ! echo "$done_" | grep -qx "$c"; then
    echo "harness: $c ran but did not reach its end" >&2; fail=1
    printf '%s\t失败\t%s\n' "$c" "${why:-没有跑到底}" >> "$results"
  elif [ -n "$why" ]; then
    fail=1; printf '%s\t失败\t%s\n' "$c" "$why" >> "$results"
  else
    printf '%s\t通过\t\n' "$c" >> "$results"
  fi
done
echo "$report" | grep -q "Tests run: $count, Failure: 0, Error: 0, Pass: $count" ||
  { echo "harness: hypium did not pass all $count" >&2; fail=1; }
# one at the very end is logged a moment after, a freeze, which leaves cases not run, some seconds more
sleep 3
for _ in 1 2 3 4; do
  [ "$fail" = 0 ] || [ "$(faults)" != "$faulted" ] || sleep 3
done
now="$(faults)" || { now=""; fail=1; }
for f in $now; do
  echo "$faulted" | grep -qxF "$f" && continue
  echo "harness: crashed or froze: $f" >&2; fail=1
  $hdc shell "head -40 /data/log/faultlog/faultlogger/$f" >&2
done
[ "$fail" = 0 ] && echo "harness: $count of $count ran and passed"
exit $fail

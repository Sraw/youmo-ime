#!/usr/bin/env bash
# Runs an evaluation set through the engine the debug APK ships (the own engine, since libime
# left the app) on a connected emulator, via EngineEvalRunner, and pulls the result, ready for
#   youmo-eval score lib/ime-eval/data/<set>.tsv <result.tsv> [<baseline.tsv>]
# Needs an emulator (uat.py up; uat.py packs installs the debug APK and imports the text pack); INSTALL=0 runs
# on the APKs installed by a run before, for several sets in a row.
#   lib/ime-eval/run-on-device.sh [set=pinyin] [ime=engine-pinyin] [out-dir=build/eval]
# A set tapped with a place (youmo-eval's pinyin --touch … --touched lib/ime-eval/data/<name>.tsv, not committed) types
# each key with its touch, as a finger's tap carries it (061-neighbour-correction), and with GROUPED=14 or 18 each key's
# place across it where the set has one (a sixth column), as those keys send it (061-neighbour-18key). NINE=1 types a set of digits (youmo-eval's
# nine-key sets) as pinyin's nine keys send them, codes of their own, with ime=engine-pinyin (with ime=keyboard-us, as
# English's nine keys send them); GROUPED=14 or 18 a set of
# pinyin's 14 or 18 keys' codes (--scheme g14/g18) as those keys send them; sp18, sp14 or sp9 双拼's 18, 14 or nine
# keys' (shuangpin --keys 18|14|nine, ime=engine-shuangpin), zy9 or zy 注音九键's or 大千's (zhuyin --keys nine|full,
# ime=engine-pinyin, which hands them on), each as its keyboard sends them. HISTORY=<words.txt> types on that history,
# words typed before the run as youmo-eval's --history reads them (`youmo-eval history <pinyin.data> <n> <words.txt>` makes
# one of the dictionary's likeliest n): EVAL=<youmo-eval> DATA=<pinyin.data> make it a learning record, which replaces
# the app's (EngineEvalRunner).
# LEVEL=low|medium|high types at that 性能档位 with no emoji (the app's put back after it) into <set>-<ime>-<level>.tsv. A set given as a
# path to a .tsv (one youmo-eval made, as tier-guard.sh --device does) is pushed to the eval dir and typed from there.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO="$(cd "$HERE/../.." && pwd)"
SET=${1:-pinyin}
IME=${2:-engine-pinyin}
PKG=${FCITX_PKG:-io.github.sraw.youmo.debug}
OUT=${3:-$HERE/build/eval}
SET_FILE=
if [[ $SET == *.tsv ]]; then
    [ -f "$SET" ] || { echo "$SET: no such set" >&2; exit 1; }
    SET_FILE="$(cd "$(dirname "$SET")" && pwd)/$(basename "$SET")"
    SET=$(basename "$SET" .tsv)
fi
case "${LEVEL:-}" in ''|low|medium|high) ;; *) echo "LEVEL=$LEVEL: one of low, medium, high" >&2; exit 1 ;; esac

# a history named from where the script was called, before it moves to the repo
if [ -n "${HISTORY:-}" ]; then
    [ -f "$HISTORY" ] || { echo "HISTORY=$HISTORY: no such file" >&2; exit 1; }
    HISTORY="$(cd "$(dirname "$HISTORY")" && pwd)/$(basename "$HISTORY")"
fi
cd "$REPO"
# the runner starts its own engine in the app's process; if fcitx were the active keyboard, its
# service would hold a second engine there, on the same data files. So another enabled keyboard
# takes over for the run, and the user's is put back after it: the one before the install, which
# makes this one the keyboard (uat.py packs: ime set)
keyboard() { adb shell settings get secure default_input_method | tr -d '\r'; }
KEYBOARD=$(keyboard)
restore() {
    local status=$?
    # none chosen before (a new emulator answers "null"): nothing to put back. Else set before the install,
    # which makes this one the keyboard first: an install or an import that fails after it put back too
    if [[ -n $KEYBOARD && $KEYBOARD != null && $(keyboard) != "$KEYBOARD" ]]; then
        adb shell ime set "$KEYBOARD" >/dev/null 2>&1 || true
        # by what is set, not by adb's status: adb shell passes on no exit status before Android 7.0
        [[ $(keyboard) == "$KEYBOARD" ]] || echo "the keyboard was not put back: adb shell ime set $KEYBOARD" >&2
    fi
    exit "$status"
}
trap restore EXIT
if [ "${INSTALL:-1}" != 0 ]; then
    ./gradlew :app:assembleDebug :app:installDebugAndroidTest :app:packTextPack --offline -q
    # the APK and the text pack as a UAT run has them: uat.py installs the debug APK and imports the pack,
    # skipping one already there (the same version and the same file); one importer, one rule for "there"
    serial=$(adb get-serialno | tr -d '\r')
    [[ $serial == emulator-* ]] || { echo "$serial: uat.py packs takes an emulator; on a phone import the text pack in Settings" >&2; exit 1; }
    python3 "$REPO/uat/tools/uat.py" packs --port "${serial#emulator-}" --no-voice
fi
if [[ $(keyboard) == "$PKG/"* ]]; then
    OTHER=$(adb shell ime list -s | tr -d '\r' | grep -v -m 1 "^$PKG/" || true)
    [ -z "$OTHER" ] || adb shell ime set "$OTHER" >/dev/null 2>&1 || true
    if [[ $(keyboard) == "$PKG/"* ]]; then
        echo "$PKG is still the keyboard: enable another (adb shell ime enable <id>) and run again" >&2
        exit 1
    fi
fi
EVAL_DIR="/sdcard/Android/data/$PKG/files/eval"
REMOTE="$EVAL_DIR/$SET-$IME${LEVEL:+-$LEVEL}.tsv"
# a failed run must not leave the previous result behind to be pulled as this one
adb shell rm -f "$REMOTE"
if [ -n "$SET_FILE" ]; then
    adb shell mkdir -p "$EVAL_DIR"
    adb push "$SET_FILE" "$EVAL_DIR/$SET.tsv" >/dev/null
fi
HISTORY_NAME=
if [ -n "${HISTORY:-}" ]; then
    : "${EVAL:?EVAL: youmo-eval (cargo build --release -p youmo-eval), to make HISTORY a learning record}" "${DATA:?DATA: the pinyin data}"
    HISTORY_NAME=$(basename "$HISTORY" .txt)
    HISTORY_LOG=$(mktemp -d)/learn.log
    "$EVAL" history-log "$DATA" "$HISTORY" "$HISTORY_LOG"
    adb shell mkdir -p "$EVAL_DIR"
    adb push "$HISTORY_LOG" "$EVAL_DIR/$HISTORY_NAME.log" >/dev/null
    rm -r "$(dirname "$HISTORY_LOG")"
fi
# NINE=1 alone types the nine keys: NINE=0 is off, as INSTALL=0 is (review F8208)
[ "${NINE:-0}" = 1 ] || NINE=
# am instrument exits 0 even when the run fails; its report is what tells
REPORT=$(adb shell am instrument -w -e class org.fcitx.fcitx5.android.EngineEvalRunner \
    -e evalSet "$SET" -e evalIme "$IME" ${NINE:+-e evalNine true} ${GROUPED:+-e evalGrouped "$GROUPED"} \
    ${HISTORY_NAME:+-e evalHistory "$HISTORY_NAME"} ${LEVEL:+-e evalLevel "$LEVEL"} "$PKG.test/androidx.test.runner.AndroidJUnitRunner")
# not left to be read by a later run that names the same history or set in the assets
[ -z "$HISTORY_NAME" ] || adb shell rm -f "$EVAL_DIR/$HISTORY_NAME.log"
[ -z "$SET_FILE" ] || adb shell rm -f "$EVAL_DIR/$SET.tsv"
if ! grep -q "^OK (1 test)" <<<"$REPORT"; then
    echo "$REPORT" >&2
    exit 1
fi
mkdir -p "$OUT"
adb pull "$REMOTE" "$OUT/" >/dev/null
echo "$OUT/$SET-$IME${LEVEL:+-$LEVEL}.tsv"

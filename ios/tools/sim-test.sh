#!/bin/bash
# The keyboard on a simulator, end to end: boots one (headless), installs the app built by build.sh, puts the text
# pack in Files' 我的 iPhone (where a user would have it), enables the keyboard with 完全访问 (TCC), runs the UI tests
# (the first imports the pack through the document picker); then, 完全访问 taken away, the test of a keyboard without
# it. At each step the tests stop for a screenshot (simctl io) and the keyboard process's footprint; a step named
# `*-restart-keyboard` also kills the keyboard process. Shuts the simulator down at the end.
#   ios/tools/sim-test.sh <text.youmopack> [test]   test: one of TypingUITests' (test1Import, test2Nihao, test3Cursor,
#                                                    test4Learning, test5Levels, test6HostEnded, test7StoreWanted,
#                                                    testNoFullAccess), or all (default)
# SIM_NAME: the simulator, made if missing (default youmo-ios-test); another name for a run beside another worktree's.
# SHOTS: where the screenshots and footprint.txt go (default dev/design/port-ios-shots).
# LEVEL_LIMIT_MB: test5Levels fails the run when a level's peak footprint passes it (default 46: the ~48 MB said
# of a keyboard's limit, less a margin; a Debug build on the simulator).
# IMPORT=path: the tests import with `-importPack <file>` (the import past the picker) instead of the picker.
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
PACK=${1:?usage: sim-test.sh <text.youmopack> [test|all]}
TEST=${2:-all}
IMPORT=${IMPORT:-picker}
SHOTS=${SHOTS:-$IOS/../dev/design/port-ios-shots}
LEVEL_LIMIT_MB=${LEVEL_LIMIT_MB:-46}
STEPS=$IOS/build/steps
APP=$IOS/build/dd/Build/Products/Debug-iphonesimulator/Youmo.app
NAME=${SIM_NAME:-youmo-ios-test}
BUNDLE=io.github.sraw.youmo
mkdir -p "$SHOTS"
rm -rf "$STEPS" && mkdir -p "$STEPS"
: > "$SHOTS/footprint.txt"
[ -d "$APP" ] || { echo "build first: ios/tools/build.sh" >&2; exit 1; }

UDID=$(xcrun simctl list devices available | sed -n "s/^ *$NAME (\([0-9A-F-]*\)).*/\1/p" | head -1)
if [ -z "$UDID" ]; then
  RUNTIME=$(xcrun simctl list runtimes available | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9-]*\)$/\1/p' | tail -1)
  UDID=$(xcrun simctl create "$NAME" "iPhone 17" "$RUNTIME")
fi
echo "simulator $UDID"
trap 'xcrun simctl shutdown "$UDID" 2>/dev/null || true' EXIT

sim() { xcrun simctl spawn "$UDID" "$@"; }
DATA=$HOME/Library/Developer/CoreSimulator/Devices/$UDID/data

# a shared container by its group (simctl names an app's groups alone)
group_dir() {
  local m
  for m in "$DATA"/Containers/Shared/AppGroup/*/.com.apple.mobile_container_manager.metadata.plist; do
    if [ "$(plutil -extract MCMMetadataIdentifier raw "$m" 2>/dev/null)" = "$1" ]; then dirname "$m"; return; fi
  done
}

# 允许完全访问 is TCC's KeyboardNetwork service, granted to the keyboard and its app both (as the Settings switch
# writes it, seen by toggling it there); written with the simulator shut down
full_access() {
  local db=$DATA/Library/TCC/TCC.db c
  for c in "$BUNDLE" "$BUNDLE.keyboard"; do
    if [ "$1" = on ]; then
      sqlite3 "$db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags)
        values ('kTCCServiceKeyboardNetwork', '$c', 0, 2, 4, 1, 0)"
    else
      sqlite3 "$db" "delete from access where service = 'kTCCServiceKeyboardNetwork' and client = '$c'"
    fi
  done
}

xcrun simctl boot "$UDID" 2>/dev/null || true
xcrun simctl bootstatus "$UDID" -b >/dev/null
# installed before it is listed: SpringBoard crashed (PlugInKit) on a keyboard listed but not there
xcrun simctl install "$UDID" "$APP"
# the keyboard enabled and first, the system's English after it (the globe reaches it); Chinese UI
sim defaults write .GlobalPreferences AppleKeyboards -array "$BUNDLE.keyboard" "en_US@sw=QWERTY;hw=Automatic"
sim defaults write .GlobalPreferences AppleKeyboardsExpanded -int 1
sim defaults write .GlobalPreferences AppleLanguages -array zh-Hans en
sim defaults write .GlobalPreferences AppleLocale zh_CN
sim defaults write com.apple.keyboard.preferences DidShowContinuousPathIntroduction -bool true
sim defaults write com.apple.keyboard.preferences KeyboardLastUsed "$BUNDLE.keyboard"

GROUP=$(xcrun simctl get_app_container "$UDID" "$BUNDLE" group.io.github.sraw.youmo)
# a first run: no pack, nothing learned, the settings' defaults
rm -rf "$GROUP/text.youmopack" "$GROUP/engine" "$GROUP/engine.lock" "$GROUP/Library/Preferences/group.io.github.sraw.youmo.plist"
FILES=$(group_dir group.com.apple.FileProvider.LocalStorage)/"File Provider Storage"
mkdir -p "$FILES"
# a clone where the file system has them (APFS): the pack is 300 MB
cp -c "$PACK" "$FILES/text.youmopack" 2>/dev/null || cp "$PACK" "$FILES/text.youmopack"
echo "pack in Files: $FILES"

# the preferences are read at start: a reboot makes the keyboard list take, and TCC is written while it is down
reboot_with() {
  xcrun simctl shutdown "$UDID"
  full_access "$1"
  xcrun simctl boot "$UDID"
  xcrun simctl bootstatus "$UDID" -b >/dev/null
}

LOG=$IOS/build/uitest.log
: > "$LOG"
footprint_of() {
  local pid
  pid=$(pgrep -f 'YoumoKeyboard.appex/YoumoKeyboard' | head -1 || true)
  [ -n "$pid" ] || { echo "no keyboard process"; return; }
  vmmap -summary "$pid" 2>/dev/null | grep -E '^Physical footprint' | tr -s ' ' | paste -sd ';' -
}

# the UI tests in [@], each step's screenshot and footprint taken as the tests reach it
run_tests() {
  local pack_path=""
  [ "$IMPORT" = path ] && pack_path="$FILES/text.youmopack"
  TEST_RUNNER_SHOTS_DIR="$STEPS" TEST_RUNNER_PACK_PATH="$pack_path" xcodebuild test-without-building \
    -project "$IOS/Youmo.xcodeproj" -scheme Youmo -derivedDataPath "$IOS/build/dd" -destination "id=$UDID" "$@" \
    >>"$LOG" 2>&1 &
  local tests=$! ready step
  while kill -0 "$tests" 2>/dev/null; do
    for ready in "$STEPS"/*.ready; do
      [ -e "$ready" ] || continue
      step=$(basename "$ready" .ready)
      [ -e "$STEPS/$step.done" ] && continue
      sleep 0.5
      xcrun simctl io "$UDID" screenshot "$SHOTS/$step.png" >/dev/null 2>&1
      fp=$(footprint_of)
      echo "$step: $fp" | tee -a "$SHOTS/footprint.txt"
      case $step in level-LOW-restart-keyboard|level-MEDIUM-restart-keyboard|level-HIGH-restart-keyboard)
        peak=$(echo "$fp" | sed -n 's/.*(peak): *\([0-9.]*\)M.*/\1/p')
        if [ -z "$peak" ] || awk -v p="$peak" -v l="$LEVEL_LIMIT_MB" 'BEGIN { exit !(p > l) }'; then
          echo "$step: peak ${peak:-unread} MB over $LEVEL_LIMIT_MB" | tee -a "$STEPS/over-limit"
        fi ;;
      esac
      case $step in *-restart-keyboard) pkill -f 'YoumoKeyboard.appex/YoumoKeyboard' || true ;; esac
      touch "$STEPS/$step.done"
    done
    sleep 0.3
  done
  wait "$tests"
}

status=0
T=YoumoUITests/TypingUITests
if [ "$TEST" != testNoFullAccess ]; then
  reboot_with on
  only=(-only-testing:$T/$TEST)
  [ "$TEST" = all ] && only=(-only-testing:$T -skip-testing:$T/testNoFullAccess)
  run_tests "${only[@]}" || status=$?
fi
if [ "$TEST" = all ] || [ "$TEST" = testNoFullAccess ]; then
  reboot_with off
  # nothing learned before, so the word page's emptiness is this test's
  rm -rf "$GROUP/engine" "$GROUP/engine.lock"
  run_tests -only-testing:$T/testNoFullAccess || status=$?
fi
grep -E 'Test Case|error:|passed|failed' "$LOG" | tail -30
if [ -s "$STEPS/over-limit" ]; then cat "$STEPS/over-limit"; status=1; fi
# the keyboard's own figures (task_info), from the unified log
sim log show --last 15m --style compact --predicate 'subsystem == "io.github.sraw.youmo"' 2>/dev/null \
  | grep -E 'footprint|engine opened|failed|busy|outlasted' | tail -20 > "$IOS/build/keyboard-log.txt" || true
tail -5 "$IOS/build/keyboard-log.txt"
exit $status

#!/bin/bash
# The keyboard on a simulator, end to end: boots one (headless), installs the app built by build.sh, puts the text
# pack in Files' 我的 iPhone (where a user would have it), enables the keyboard with 完全访问 (TCC), runs the unit tests
# (YoumoTests, YoumoKeyboardTests; with all) and the UI tests (the first imports the pack through the app's document
# picker); then, 完全访问 taken away, the test of the keyboard without it. At each step the tests stop for a
# screenshot (simctl io) and the keyboard process's footprint; a step named `*-restart-keyboard` also kills the keyboard
# process, `*-kill-keyboard` kills it with SIGKILL while it is up (as jetsam does), `*-open-words` opens a word list in Files, `*-open-pack` the pack
# with the app, `*-open-backup` a backup (as 用其他应用打开 does: the system's copy in the app's Documents/Inbox, which the run fails on if it is
# left; the test says yes to its question); `*-dark`, `*-light` first switch the system's appearance (it starts light), `*-text-huge`, `*-text-normal` the
# text size (Dynamic Type's largest, and back). The unit and harness tests get a tiny full volume (YOUMO_FULL_VOLUME:
# its root's `filler` fills it; a test shortens it to set up, then fills it again). Shuts the simulator down at the end.
#   ios/tools/sim-test.sh <text.youmopack> [unit|smoke|full|fresh|test,…]
#     fresh: a build as the App Store has it (CONFIGURATION=Release, build.sh's RELEASE_HOOKS=off and TEXT_PACK), installed
#     anew each time: a sentence typed without 完全访问 (the App Group read-only, as a device has it then), which writes
#     nothing there, and with it, which learns; unit: YoumoTests, YoumoKeyboardTests and YoumoHarnessTests (the keyboard in the test's own process, minutes);
#     smoke: SMOKE's UI tests, the harness's fakes held to the real proxy and what only a real host shows; full (all, the
#     default): every test but testStoreScreens, the App Store's pictures; both on several simulators by sim-test-par.sh (SERIAL=1: on this one); test,…: TypingUITests' (its extensions' too) by
#     name, a unit or harness class as a class or Class/testName (TypingHarnessTests/testFilterBar, ToolbarExtrasHarnessTests/testCursorArrows;
#     harness: all of them), units for the unit tests in the same boot. Under this script a harness test without the pack
#     or an engine file fails rather than skips (YOUMO_HARNESS_STRICT).
# SIM_NAME: the simulator, made if missing (default youmo-ios-test); another name for a run beside another worktree's.
# UNIT=1: the unit tests too, in the same boot (always with all).
# CONFIGURATION: the build tested, as given to build.sh (default Debug; Release for memory to compare).
# SHOTS: where the screenshots and footprint.txt go (default ios/build/shots).
# LEVEL_LIMIT_MB: the test5Levels… tests, testShowings and the clipboard's (its search and a long paste too) fail the run when the
# keyboard's dirty + swapped memory at a level's end passes it (default 60: the 77 MB an iPhone 11 on iOS 26.4 allows, less a margin). Not the footprint, whose peak
# was 32 to 45 MB for the same code by how much of the process the Mac had swapped out. XCTest's accessibility is in it:
# about 3 MB of heap a keyboard used without VoiceOver does not have.
# TEST_TIMEOUT_S: a UI test still running after it fails (default 900; a hung one waited for the app to idle an hour).
# THEME_DIR: a theme's directory (theme.xml and its files) the Debug keyboard draws instead of the chosen one, put in
# the App Group's theme/.
# UNIT=1: the unit tests too, in the one boot, where not all.
# IMPORT=path: the tests import with `-importPack <file>` (the import past the picker) instead of the picker.
# all: on several simulators at once, by sim-test-par.sh (SIMS, at most; SERIAL=1: on this one, one test after another).
# SIM_UDID: the simulator to run on instead of SIM_NAME's. OUT_DIR: where uitest.log, steps/, the result bundles and
# keyboard-log.txt go (default ios/build), and unit.status, what the unit bundles ended with (none: they never ran), and
# finished, made once the checks after the tests (crash reports, inboxes) are done.
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
PACK=${1:?usage: sim-test.sh <text.youmopack> [unit|smoke|full|test,…]}
# absolute: the harness's tests read it from the simulator
PACK=$(cd "$(dirname "$PACK")" && pwd)/$(basename "$PACK")
TEST=${2:-all}
# the smoke tier: what the harness fakes held to the real thing, and the edges it does not reach
SMOKE=testProxySmoke,test1Import,testFieldNews,testSettings,test4Learning,testDelete,testEditSecure,testSwitchKey,testEnglishFullWebField,testNoFullAccess,testCandidateMenu
case $TEST in
  smoke) [ -n "${SERIAL:-}" ] || ONLY=$SMOKE exec "$IOS/tools/sim-test-par.sh" "$PACK"; TEST=$SMOKE ;;
  full) TEST=all ;;
esac
if [ "$TEST" = all ] && [ -z "${SERIAL:-}" ]; then exec "$IOS/tools/sim-test-par.sh" "$PACK"; fi
# each name asked for is a test there is: a wrong one beside others runs nothing and xcodebuild says nothing of it
has_test() { grep -qsE "func $1\(" "${@:2}"; }
UI_FILES=()
while IFS= read -r f; do UI_FILES+=("$f"); done < <(grep -lE '^(final )?(class|extension) TypingUITests\b' "$IOS"/UITests/*.swift)
unknown=""
for t in ${TEST//,/ }; do
  case $t in
    all|fresh|unit|units|harness) continue ;;
    */*) has_test "${t#*/}" "$IOS"/{Tests,UnitTests,HarnessTests}/"${t%%/*}.swift" && continue ;;
    test*) has_test "$t" "${UI_FILES[@]}" && continue ;;
    *) grep -qsE "class $t\b" "$IOS"/{Tests,UnitTests,HarnessTests}/"$t.swift" && continue ;;
  esac
  unknown="$unknown $t"
done
[ -z "$unknown" ] || { echo "no such test:$unknown" >&2; exit 1; }
IMPORT=${IMPORT:-picker}
SHOTS=${SHOTS:-$IOS/build/shots}
LEVEL_LIMIT_MB=${LEVEL_LIMIT_MB:-60}
OUT_DIR=${OUT_DIR:-$IOS/build}
STEPS=$OUT_DIR/steps
CONFIGURATION=${CONFIGURATION:-Debug}
APP=$IOS/build/dd/Build/Products/$CONFIGURATION-iphonesimulator/Youmo.app
NAME=${SIM_NAME:-youmo-ios-test}
BUNDLE=io.github.sraw.youmo
mkdir -p "$SHOTS"
rm -rf "$STEPS" "$OUT_DIR/unit.status" "$OUT_DIR/finished" && mkdir -p "$STEPS"
: > "$SHOTS/footprint.txt"
[ -d "$APP" ] || { echo "build first: ios/tools/build.sh" >&2; exit 1; }

UDID=${SIM_UDID:-$(xcrun simctl list devices available | sed -n "s/^ *$NAME (\([0-9A-F-]*\)).*/\1/p" | head -1)}
if [ -z "$UDID" ]; then
  RUNTIME=$(xcrun simctl list runtimes available | sed -n 's/^iOS .* - \(com\.apple\.CoreSimulator\.SimRuntime\.iOS-[0-9-]*\)$/\1/p' | tail -1)
  UDID=$(xcrun simctl create "$NAME" "iPhone 17" "$RUNTIME")
fi
echo "simulator $UDID"
# a volume with no room, for the tests of a full disk: made without root, on its own dmg per run
FULL_DMG=$OUT_DIR/full.dmg
FULL_VOLUME=$OUT_DIR/full-volume
hdiutil detach -force "$FULL_VOLUME" >/dev/null 2>&1 || true
mkdir -p "$FULL_VOLUME"
# not made, the tests that want it fail (strict) and the rest run
if hdiutil create -size 16m -fs HFS+ -volname youmo-full -ov "$FULL_DMG" >/dev/null &&
  hdiutil attach -nobrowse -mountpoint "$FULL_VOLUME" "$FULL_DMG" >/dev/null; then
  dd if=/dev/zero of="$FULL_VOLUME/filler" bs=1k count=100000 2>/dev/null || true
else
  echo "no full volume" >&2
  FULL_VOLUME=  # an unmounted folder is on the Mac's own disk, which the tests would fill
fi
trap 'xcrun simctl ui "$UDID" content_size large 2>/dev/null || true; xcrun simctl shutdown "$UDID" 2>/dev/null || true
  [ -z "$FULL_VOLUME" ] || hdiutil detach -force "$FULL_VOLUME" >/dev/null 2>&1 || true; rm -f "$FULL_DMG"' EXIT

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

# the App Group the build was given (project.yml's YOUMO_APP_GROUP), as the app reads it
APP_GROUP=$(plutil -extract YoumoAppGroup raw "$APP/Info.plist")
GROUP=$(xcrun simctl get_app_container "$UDID" "$BUNDLE" "$APP_GROUP")
# testStoreShut or `fresh` cut short leaves it read-only
chmod -R u+w "$GROUP" 2>/dev/null || true
# a first run: no pack, nothing learned, the settings' defaults
rm -rf "${GROUP:?}/text.youmopack" "$GROUP/engine" "$GROUP/engine.lock" "$GROUP/Library/Preferences/$APP_GROUP.plist" \
  "$GROUP/host" "$GROUP/config" "$GROUP/.youmo-"* "$GROUP/words" "$GROUP/theme" "$GROUP/test-themes" "$GROUP/themes" "$GROUP/theme-drawing" "$GROUP/theme-stopped" \
  "$GROUP/layouts" "$GROUP/layout-drawing" "$GROUP/layout-stopped" "$GROUP/clipboard"
# themes the UI tests ask for: drawn as they are (`-testTheme picture`), or as files to import
mkdir -p "$GROUP/test-themes"
cp -R "$IOS/../web/theme-maker/examples/picture" "$GROUP/test-themes/picture"
cp "$IOS"/../web/theme-maker/examples/layouts/*.layout "$GROUP/test-themes/"
(cd "$GROUP/test-themes/picture" && zip -q ../picture.theme ./*)
python3 "$IOS/tools/fx-theme.py" "$IOS/../uat/fixtures/theme-sounds-icons" "$GROUP/test-themes"
python3 "$IOS/tools/heavy-theme.py" "$IOS/../app/src/main/res/raw/builtin_theme_keycap.theme" "$GROUP/test-themes/heavy.theme"
if [ -n "${THEME_DIR:-}" ]; then cp -R "$THEME_DIR" "$GROUP/theme"; fi
APPDATA=$(xcrun simctl get_app_container "$UDID" "$BUNDLE" data)
# the system's copies of opened files (Documents/Inbox, a scene's tmp/<id>-Inbox), each to be removed once read
inbox_copies() { find "$APPDATA/Documents/Inbox" "$APPDATA/tmp" -path '*Inbox/*' -type f 2>/dev/null || true; }
inbox_copies | while read -r f; do rm -f "$f"; done
FILES=$(group_dir group.com.apple.FileProvider.LocalStorage)/"File Provider Storage"
mkdir -p "$FILES"
# a clone where the file system has them (APFS): the pack is 300 MB
cp -c "$PACK" "$FILES/text.youmopack" 2>/dev/null || cp "$PACK" "$FILES/text.youmopack"
echo "pack in Files: $FILES"

# the preferences are read at start: a reboot makes the keyboard list take, and TCC is written while it is down
reboot_with() {
  xcrun simctl shutdown "$UDID"
  full_access "$1"
  # said three times at most (FullAccess.says): the last runs' do not count
  local own
  for own in "$DATA"/Containers/Data/PluginKitPlugin/*/Library/Preferences/"$BUNDLE.keyboard.plist"; do
    plutil -remove full_access_said "$own" >/dev/null 2>&1 || true
  done
  # 从其他 App 粘贴 at 允许: the simulator cannot show the question (its pasted may not: no CFUserNotification
  # entitlement) and refuses the read instead
  sqlite3 "$DATA/Library/TCC/TCC.db" "insert or replace into access (service, client, client_type, auth_value, auth_reason, auth_version, flags)
    values ('kTCCServicePasteboard', '$BUNDLE', 0, 2, 4, 1, 0)"
  xcrun simctl boot "$UDID"
  xcrun simctl bootstatus "$UDID" -b >/dev/null
  xcrun simctl ui "$UDID" appearance light
  xcrun simctl ui "$UDID" content_size large
}

LOG=$OUT_DIR/uitest.log
RUNS=0
: > "$LOG"
# this simulator's alone: another worktree's may run beside it
keyboard_pid() { pgrep -f "Devices/$UDID/.*YoumoKeyboard.appex/YoumoKeyboard" | head -1 || true; }
footprint_of() {
  local pid
  pid=$(keyboard_pid)
  [ -n "$pid" ] || { echo "no keyboard process"; return; }
  vmmap -summary "$pid" 2>/dev/null | awk '
    function mb(s) { return s * (s ~ /G$/ ? 1024 : s ~ /K$/ ? 1 / 1024 : s ~ /M$/ ? 1 : 1 / 1048576) }
    /^Physical footprint/ { gsub(/ +/, " "); printf "%s;", $0 }
    /^TOTAL / && !n++ { printf "dirty+swapped: %.1fM\n", mb($4) + mb($5) }'
}

# the UI tests in [@], each step's screenshot and footprint taken as the tests reach it
run_tests() {
  local pack_path=""
  [ "$IMPORT" = path ] && pack_path="$FILES/text.youmopack"
  # its own bundle: another simulator's run may end in the same second
  RUNS=$((RUNS + 1))
  rm -rf "$OUT_DIR/tests-$RUNS.xcresult"
  # the commit this run is of, beside its bundle, for uat.py ios-unit: with uncommitted changes (new files too) it is
  # none, and -dirty makes it refuse the run, as harness.sh's
  { git -C "$IOS" rev-parse HEAD | tr -d '\n'
    { git -C "$IOS" diff --quiet HEAD && [ -z "$(git -C "$IOS" ls-files --others --exclude-standard -- :/ios :/lib)" ]; } ||
      printf -- -dirty
    echo; } >"$OUT_DIR/tests-$RUNS.commit"
  TEST_RUNNER_SHOTS_DIR="$STEPS" TEST_RUNNER_THEMES_DIR="$GROUP/test-themes" TEST_RUNNER_PACK_PATH="$pack_path" \
    TEST_RUNNER_YOUMO_GROUP="$GROUP" TEST_RUNNER_YOUMO_TEST_PACK="$PACK" TEST_RUNNER_YOUMO_HARNESS_STRICT=1 TEST_RUNNER_YOUMO_THEMES="$GROUP/test-themes" \
    TEST_RUNNER_YOUMO_FULL_VOLUME="$FULL_VOLUME" \
    TEST_RUNNER_ENGINE_FILES="$(ls "$APP/PlugIns/YoumoKeyboard.appex/engine" | tr '\n' ' ')" xcodebuild test-without-building \
    -project "$IOS/Youmo.xcodeproj" -scheme "${SCHEME:-Youmo}" -configuration "$CONFIGURATION" -derivedDataPath "$IOS/build/dd" -destination "id=$UDID" \
    -test-timeouts-enabled YES -default-test-execution-time-allowance "${TEST_TIMEOUT_S:-900}" \
    -maximum-test-execution-time-allowance "${TEST_TIMEOUT_S:-900}" -resultBundlePath "$OUT_DIR/tests-$RUNS.xcresult" \
    "$@" >>"$LOG" 2>&1 &
  local tests=$! ready step
  while kill -0 "$tests" 2>/dev/null; do
    for ready in "$STEPS"/*.ready; do
      [ -e "$ready" ] || continue
      step=$(basename "$ready" .ready)
      [ -e "$STEPS/$step.done" ] && continue
      case $step in
        *-dark) xcrun simctl ui "$UDID" appearance dark; sleep 2 ;;
        *-light) xcrun simctl ui "$UDID" appearance light; sleep 2 ;;
        *-text-huge) xcrun simctl ui "$UDID" content_size accessibility-extra-extra-extra-large; sleep 2 ;;
        *-text-normal) xcrun simctl ui "$UDID" content_size large; sleep 2 ;;
        # a copy made outside the app
        *-copy) printf '我在北京 hello' | LC_ALL=en_US.UTF-8 xcrun simctl pbcopy "$UDID" ;;
        # 99 characters 3000 times, 891 KB
        *-copy-long) python3 -c 'print(("长文的头" + "字" * 91 + "长文的尾") * 3000, end="")' | LC_ALL=en_US.UTF-8 xcrun simctl pbcopy "$UDID" ;;
        *-copy-huge) head -c 20000000 /dev/zero | tr '\0' x | xcrun simctl pbcopy "$UDID" ;;
        *-memory-warning) sim notifyutil -p UISimulatedMemoryWarningNotification ;;
        *-copy-again) printf '再来' | LC_ALL=en_US.UTF-8 xcrun simctl pbcopy "$UDID" ;;
      esac
      sleep 0.5
      xcrun simctl io "$UDID" screenshot "$SHOTS/$step.png" >/dev/null 2>&1
      fp=$(footprint_of)
      echo "$step: $fp" | tee -a "$SHOTS/footprint.txt"
      case $step in level-*LOW-restart-keyboard|level-*MEDIUM-restart-keyboard|level-*HIGH-restart-keyboard|level-emoji-HIGH-*|level-*HIGH*-search|level-long-paste-HIGH|level-million-words-HIGH|29-showings|29-showings-heavy|29-showings-heavy-dark)
        used=$(echo "$fp" | sed -n 's/.*dirty+swapped: *\([0-9.]*\)M.*/\1/p')
        if [ -z "$used" ] || awk -v p="$used" -v l="$LEVEL_LIMIT_MB" 'BEGIN { exit !(p > l) }'; then
          echo "$step: ${used:-unread} MB dirty + swapped, over $LEVEL_LIMIT_MB" | tee -a "$STEPS/over-limit"
        fi ;;
      esac
      # a user's theme that was drawn, or given up on, is marked no more (youmo_themes::guard)
      case $step in *-no-mark*) if [ -e "$GROUP/theme-drawing" ]; then echo "$step: theme-drawing is there" | tee -a "$STEPS/over-limit"; fi ;; esac
      case $step in *-restart-keyboard) pid=$(keyboard_pid); [ -z "$pid" ] || kill "$pid" || true ;; esac
      case $step in *-kill-keyboard) pid=$(keyboard_pid); [ -z "$pid" ] || kill -9 "$pid" || true ;; esac
      case $step in *-open-words)
        printf '莫猴饼\tmo hou bing\t10\n' > "$FILES/$step.txt"
        xcrun simctl openurl "$UDID" "file://$FILES/$step.txt" ;; esac
      case $step in *-open-backup)
        cp "$IOS/../uat/fixtures/upgrade/v0.4.0/backup.zip" "$FILES/$step.youmobackup"
        xcrun simctl openurl "$UDID" "file://$FILES/$step.youmobackup" ;; esac
      case $step in *-open-pack) xcrun simctl openurl "$UDID" "file://$FILES/text.youmopack" ;; esac
      touch "$STEPS/$step.done"
    done
    sleep 0.3
  done
  local code=0
  wait "$tests" || code=$?
  # a name routed wrong runs nothing and passes: none run is a failure
  local ran
  ran=$(xcrun xcresulttool get test-results summary --path "$OUT_DIR/tests-$RUNS.xcresult" 2>/dev/null |
    python3 -c 'import json, sys; print(json.load(sys.stdin).get("totalTestCount", 0))' 2>/dev/null || echo 0)
  if [ "$ran" = 0 ]; then echo "no test ran for: $*" | tee -a "$LOG" >&2; return 1; fi
  return $code
}

status=0
# the system brings a crashed keyboard back unseen by the tests: its report is the only trace
REPORTS=$HOME/Library/Logs/DiagnosticReports
touch "$STEPS/start"
T=YoumoUITests/TypingUITests
if [ "$TEST" = fresh ]; then
  SCHEME=YoumoFresh
  rm -f "$FILES/text.youmopack" "$FILES"/*-open-words.txt "$FILES"/*-open-backup.youmobackup
  store=$GROUP/engine/learn.log
  # 开始使用 as on a new phone
  rm -f "$APPDATA/Library/Preferences/$BUNDLE.plist"
  reboot_with off
  chmod -R a-w "$GROUP"
  # the app still writes its settings there on a device: that the guide was left
  prefs=$GROUP/Library/Preferences
  chmod -R u+w "$prefs"
  run_tests -only-testing:YoumoUITests/FreshInstallUITests/testWithoutFullAccess || status=$?
  chmod -R u+w "$GROUP"
  if [ -e "$store" ]; then echo "learned without 完全访问: $store" | tee -a "$STEPS/over-limit"; fi
  reboot_with on
  run_tests -only-testing:YoumoUITests/FreshInstallUITests/testWithFullAccess || status=$?
  if [ ! -s "$store" ]; then echo "nothing learned with 完全访问" | tee -a "$STEPS/over-limit"; fi
elif [ "$TEST" != testNoFullAccess ]; then
  reboot_with on
  if [[ "$TEST" = all || ",$TEST," = *,unit,* || -n "${UNIT:-}" ]]; then
    unit=0
    run_tests -only-testing:YoumoTests -only-testing:YoumoKeyboardTests -only-testing:YoumoHarnessTests || unit=$?
    echo "$unit" > "$OUT_DIR/unit.status"
    [ "$unit" -eq 0 ] || status=$unit
  fi
  only=()
  for t in ${TEST//,/ }; do
    case $t in
      unit|testNoFullAccess) ;;
      units) only+=(-only-testing:YoumoTests -only-testing:YoumoKeyboardTests -only-testing:YoumoHarnessTests) ;;
      harness) only+=(-only-testing:YoumoHarnessTests) ;;
      # a unit or harness class, or one test of it by Class/testName (the class is its file's name); else TypingUITests'
      *)
        c=${t%%/*}
        if [ -f "$IOS/Tests/$c.swift" ]; then only+=("-only-testing:YoumoTests/$t")
        elif [ -f "$IOS/UnitTests/$c.swift" ]; then only+=("-only-testing:YoumoKeyboardTests/$t")
        elif [ -f "$IOS/HarnessTests/$c.swift" ]; then only+=("-only-testing:YoumoHarnessTests/$t")
        else only+=("-only-testing:$T/$t"); fi ;;
    esac
  done
  [ "$TEST" = all ] && only=(-only-testing:$T -skip-testing:$T/testNoFullAccess -skip-testing:$T/testStoreScreens)
  if [ ${#only[@]} -gt 0 ]; then run_tests "${only[@]}" || status=$?; fi
fi
# in a list too: last, after a reboot without 完全访问
if [[ "$TEST" = all || ",$TEST," = *,testNoFullAccess,* ]]; then
  reboot_with off
  run_tests -only-testing:$T/testNoFullAccess || status=$?
fi
grep -E 'Test Case|error:|passed|failed' "$LOG" | tail -30
if [ -s "$STEPS/over-limit" ]; then cat "$STEPS/over-limit"; status=1; fi
left=$(inbox_copies)
if [ -n "$left" ]; then echo "the system's copies left in the inboxes:"; echo "$left"; status=1; fi
# this simulator's (its path is in the report): another's may crash beside it
crashes=$(find "$REPORTS" -maxdepth 1 -name 'YoumoKeyboard-*.ips' -newer "$STEPS/start" -exec grep -l "$UDID" {} + 2>/dev/null || true)
if [ -n "$crashes" ]; then echo "the keyboard crashed:"; echo "$crashes"; status=1; fi
touch "$OUT_DIR/finished"
# the keyboard's own figures (task_info), from the unified log
sim log show --last 15m --style compact --predicate 'subsystem == "io.github.sraw.youmo"' 2>/dev/null \
  | grep -E 'footprint|engine opened|failed|busy|outlasted' | tail -20 > "$OUT_DIR/keyboard-log.txt" || true
tail -5 "$OUT_DIR/keyboard-log.txt"
exit $status

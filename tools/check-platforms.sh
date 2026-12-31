#!/bin/bash
# Do the three platforms, and macOS's shell, compile, their tests' sources too? For a branch before it is merged: git merges what no compiler has
# read together, and neither CI nor `./gradlew verify` builds ArkTS or Swift. Nothing is installed.
#   tools/check-platforms.sh [rust] [android] [harmony] [ios] [mac]     default: all five, in this order
#     rust      cargo check of the bindings for the machines they run on: ffi (Android, and this one), ffi-ios, ffi-ohos; about a minute
#     android   the debug app, its unit tests' and its device tests' sources
#     harmony   the app's HAP and its test HAP (entry/src/ohosTest)
#     ios       the app, the keyboard and every test bundle, for the simulator
#     mac       the input method and the settings program, and their tests, which take seconds and are run
# One line a part with its time and OK, FAILED with the end of its log, or SKIPPED with what this machine lacks. Exit 1 where one
# failed, 3 where none did but one was skipped: that platform is not known to compile.
# YOUMO_ORT_DIR as for harmony/tools/build-hap.sh; GRADLE: how Gradle is run (default ./gradlew). LOGS: where the logs go
# (default build/check-platforms).
set -uo pipefail
repo=$(cd "$(dirname "$0")/.." && pwd)
cd "$repo"
LOGS=${LOGS:-$repo/build/check-platforms}
mkdir -p "$LOGS"
# every part builds the engine: without the pinned Rust none can
if rust_missing=$(. "$repo/tools/rust.sh" 2>&1); then
  rust_missing=""
  . "$repo/tools/rust.sh"
fi
rust_missing=$(echo "$rust_missing" | paste -sd' ' -)
# <target>...: what rust.sh says of those not there
targets_lack() { (rust_targets "$@") 2>&1 || true; }
gradle() { ${GRADLE:-./gradlew} -Pcargo="$(command -v "$CARGO")" "$@"; }
# where Android Studio puts it, which Gradle does not look at
if [ -z "${ANDROID_HOME:-}" ] && [ -d "$HOME/Library/Android/sdk" ]; then export ANDROID_HOME=$HOME/Library/Android/sdk; fi
deveco=${DEVECO:-/Applications/DevEco-Studio.app/Contents}

rust_lacks() { targets_lack aarch64-linux-android aarch64-apple-ios aarch64-unknown-linux-ohos; }
rust() (
  set -e
  cd lib/engine-rs
  # only names where a link would look, and nothing is linked
  export OHOS_NDK_HOME=/nonexistent
  check() { "$CARGO" check --locked "$@"; }
  check --all-targets -p youmo-engine-ffi -p youmo-engine-ios -p youmo-engine-ohos
  check -p youmo-engine-ffi --target aarch64-linux-android
  # without Android's binding, as the desktops take it
  check -p youmo-engine-ffi --no-default-features
  check -p youmo-engine-ios --target aarch64-apple-ios
  check -p youmo-engine-ohos --target aarch64-unknown-linux-ohos
)
android_lacks() {
  [ -n "${ANDROID_HOME:-${ANDROID_SDK_ROOT:-}}" ] || grep -qs '^sdk.dir=' local.properties ||
    echo "no Android SDK (ANDROID_HOME)"
}
android() { gradle :app:compileDebugKotlin :app:compileDebugUnitTestKotlin :app:compileDebugAndroidTestKotlin; }

# the engine's data that Android's build makes and the other two's apps carry
data() {
  gradle :app:compileEmojiData :app:compileChaiziData :app:compileAuxCode :app:compileCharInfo :app:compileCharLevels :app:compileOpenccData
}
harmony_lacks() {
  if [ -d "$deveco" ]; then targets_lack aarch64-unknown-linux-ohos; else echo "no DevEco Studio at $deveco (DEVECO)"; fi
}
harmony() (
  set -e
  data
  # unsigned is enough to compile
  export BUILD_MODE=debug YOUMO_OHOS_SIGNING=/nonexistent DEVECO_SDK_HOME="$deveco/sdk"
  harmony/tools/build-hap.sh
  cd harmony
  PATH="$deveco/tools/node/bin:$deveco/tools/ohpm/bin:$PATH" "$deveco/tools/hvigor/bin/hvigorw" --mode module \
    -p module=entry@ohosTest -p isOhosTest=true -p product=default -p buildMode=test assembleHap --no-daemon
)
ios_lacks() {
  xcodebuild -version >/dev/null 2>&1 || { echo "no Xcode"; return; }
  xcrun --sdk iphonesimulator --show-sdk-path >/dev/null 2>&1 || { echo "no iPhone simulator SDK in Xcode"; return; }
  command -v xcodegen >/dev/null || { echo "no xcodegen (brew install xcodegen)"; return; }
  targets_lack aarch64-apple-ios aarch64-apple-ios-sim
}
ios() { data && ios/tools/build.sh; }
mac_lacks() { xcodebuild -version >/dev/null 2>&1 || echo "no Xcode"; }
mac() { mac/tools/build.sh rust && mac/tools/build.sh test && mac/tools/build.sh settings-test; }

[ $# -gt 0 ] || set -- rust android harmony ios mac
for part; do
  case $part in rust | android | harmony | ios | mac) ;; *) echo "usage: $0 [rust] [android] [harmony] [ios] [mac]" >&2; exit 2 ;; esac
done
failed=0 skipped=0
for part; do
  lacks=${rust_missing:-$("${part}_lacks")}
  if [ -n "$lacks" ]; then
    printf '%-8s SKIPPED        %s\n' "$part" "$lacks"
    skipped=1
    continue
  fi
  from=$SECONDS
  # apart: set -e does nothing in what an if runs
  "$part" > "$LOGS/$part.log" 2>&1 < /dev/null &
  if wait $!; then said=OK; else said=FAILED failed=1; fi
  took=$((SECONDS - from))
  printf '%-8s %-7s %3d:%02d  %s\n' "$part" "$said" $((took / 60)) $((took % 60)) "$LOGS/$part.log"
  if [ "$said" = FAILED ]; then
    { grep -aE -A2 '(^|[^a-z])(error|ERROR|e:)([: []|$)|What went wrong' "$LOGS/$part.log" | head -20; echo "..."; tail -5 "$LOGS/$part.log"; } | sed 's/^/    /'
  fi
done
[ $failed = 0 ] || exit 1
[ $skipped = 0 ] || exit 3

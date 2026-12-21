#!/bin/bash
# The Rust engine as an XCFramework (device + simulator static libraries, UniFFI's Swift and header), the Xcode
# project from project.yml (xcodegen), and the app with its keyboard for the simulator. Run from anywhere.
#   ios/tools/build.sh           everything
#   ios/tools/build.sh rust      the XCFramework and Swift bindings alone
#   ios/tools/build.sh app       the project and the simulator build alone (the XCFramework already built)
#   ios/tools/build.sh project   the project alone, with the files put in the apps (release.sh archives from it)
# CONFIGURATION: Debug (default) or Release, which is optimized and keeps the tests' hooks (#if DEBUG).
# ENGINE_FILES: the engine's files put in the keyboard that are not in the text pack (default "emoji chaizi charinfo auxcode"; empty
# for none).
# 生僻字屏蔽's charlevels (28 KB) is always put in where there is one; without it the app has no page for it.
# ENGINE_DATA: the Android build's generated directory they are taken from (default app/build/generated; a worktree
# without an Android build gives another's).
# TEXT_PACK: the text pack put in the keyboard (`./gradlew :app:packTextIosPack`), what a user has from the App Store;
# default none: the tests import one. RELEASE_HOOKS=off: built without the tests' hooks, as release.sh's.
# The version: version.sh. CARGO: cargo to use (default: the one on the PATH, then ~/.cargo/bin, then rustup's stable toolchain).
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
RS=$IOS/../lib/engine-rs
OUT=$IOS/build
# rustup's proxies may be missing (this Mac has the toolchain's own bin alone)
export PATH=$PATH:$HOME/.cargo/bin:$(echo "$HOME"/.rustup/toolchains/stable-*/bin | tr ' ' :)
CARGO=${CARGO:-cargo}
CONFIGURATION=${CONFIGURATION:-Debug}
# the Xcode targets' minimum: the libraries are built for it, so the link does not warn about newer objects
export IPHONEOS_DEPLOYMENT_TARGET=15.0
what=${1:-all}
. "$IOS/tools/version.sh"
# absolute: read from another directory
[ -z "${TEXT_PACK:-}" ] || TEXT_PACK=$(cd "$(dirname "$TEXT_PACK")" && pwd)/$(basename "$TEXT_PACK")

rust() {
  for t in aarch64-apple-ios aarch64-apple-ios-sim; do
    rustup target list --installed 2>/dev/null | grep -qx "$t" || { echo "missing: rustup target add $t" >&2; exit 1; }
  done
  cd "$RS"
  # a panic's place names its source file: no path of this Mac in what is shipped
  local home_cargo=${CARGO_HOME:-$HOME/.cargo} repo
  repo=$(cd "$IOS/.." && pwd)
  export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$home_cargo=/cargo --remap-path-prefix=$repo=/youmo --remap-path-prefix=${RUSTUP_HOME:-$HOME/.rustup}=/rustup"
  export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$home_cargo=/cargo -ffile-prefix-map=$repo=/youmo"
  # the static library alone: the crate's cdylib is only for the generator below. The simulator's also trusts the
  # committed test key (debug packs); a device library never does
  "$CARGO" rustc --locked --release -p youmo-engine-ios --target aarch64-apple-ios --crate-type staticlib
  "$CARGO" rustc --locked --release -p youmo-engine-ios --target aarch64-apple-ios-sim --features test-key \
    --crate-type staticlib
  unset RUSTFLAGS CFLAGS
  # UniFFI reads the interface from a host build of the same crate
  "$CARGO" build --locked -p youmo-engine-ios -p youmo-uniffi-bindgen
  rm -rf "$OUT/generated" "$OUT/headers" "$OUT/YoumoEngine.xcframework"
  mkdir -p "$OUT/generated" "$OUT/headers"
  target/debug/uniffi-bindgen generate target/debug/libyoumo_ios.dylib --language swift --crate youmo_ios \
    -o "$OUT/generated"
  cp "$OUT/generated/youmo_iosFFI.h" "$OUT/headers/"
  cp "$OUT/generated/youmo_iosFFI.modulemap" "$OUT/headers/module.modulemap"
  xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libyoumo_ios.a -headers "$OUT/headers" \
    -library target/aarch64-apple-ios-sim/release/libyoumo_ios.a -headers "$OUT/headers" \
    -output "$OUT/YoumoEngine.xcframework"
  ls -l target/aarch64-apple-ios/release/libyoumo_ios.a target/aarch64-apple-ios-sim/release/libyoumo_ios.a
}

project() {
  command -v xcodegen >/dev/null || { echo "missing: brew install xcodegen" >&2; exit 1; }
  cd "$IOS"
  # the engine's files that Android's APK holds rather than the text pack, mapped by the keyboard as they are
  local generated=${ENGINE_DATA:-$IOS/../app/build/generated} name
  rm -rf "$OUT/engine"
  mkdir -p "$OUT/engine"
  for name in ${ENGINE_FILES-emoji chaizi charinfo auxcode}; do
    cp "$generated/engine-$name/engine/$name.data" "$OUT/engine/" ||
      { echo "./gradlew :app:assembleDebug makes it, or set ENGINE_DATA" >&2; exit 1; }
  done
  # the built-in themes that are packs, by their ids
  rm -rf "$OUT/themes"; mkdir -p "$OUT/themes"
  for name in "$IOS"/../app/src/main/res/raw/builtin_theme_*.theme; do
    name=$(basename "$name" .theme)
    unzip -q "$IOS/../app/src/main/res/raw/$name.theme" -d "$OUT/themes/$(echo "${name#builtin_theme_}" | tr _ -)"
  done
  # Unicode input's names (Android's host-assets), under the name the engine asks
  mkdir -p "$OUT/engine/unicode"
  cp "$IOS/../app/src/main/host-assets/pkgdata/unicode/charselectdata" "$OUT/engine/unicode/"
  cp "$generated/engine-charlevels/engine/charlevels.data" "$OUT/engine/" 2>/dev/null ||
    echo "no charlevels.data in $generated: built without 生僻字屏蔽" >&2
  # the background pictures no keyboard here shows: what a <picture> or its cuts name; the sounds stay, ThemeSounds plays them
  python3 - "$OUT/themes" <<'PY'
import pathlib, sys
import xml.etree.ElementTree as ET
for xml in pathlib.Path(sys.argv[1]).glob("*/theme.xml"):
    root = ET.parse(xml).getroot()
    names = {e.get("src") for e in root.iter("picture")} | {e.get("file") for e in root.iter("cut")}
    text = xml.read_text(encoding="utf-8")
    for n in names - {None}:
        if f"image({n}" not in text:
            (xml.parent / n).unlink(missing_ok=True)
PY
  rm -rf "$OUT/pack"; mkdir -p "$OUT/pack"
  if [ -n "${TEXT_PACK:-}" ]; then
    # a clone where the file system has them (APFS): the pack is some 285 MB
    cp -c "$TEXT_PACK" "$OUT/pack/text.youmopack" 2>/dev/null || cp "$TEXT_PACK" "$OUT/pack/text.youmopack"
  fi
  # the licences page's list, with the texts
  CARGO=$CARGO "$IOS/../app/licenses/licenses.py" ios "$OUT/licenses.json"
  xcodegen generate --quiet
}

app() {
  project
  local hooks=DEBUG scheme=Youmo
  if [ "${RELEASE_HOOKS:-on}" = off ]; then hooks= scheme=YoumoFresh; fi
  # simulator builds are signed ad hoc (the entitlements, the App Group among them, embedded); no team needed
  xcodebuild -project Youmo.xcodeproj -scheme "$scheme" -configuration "$CONFIGURATION" \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$OUT/dd" build-for-testing -quiet \
    ENABLE_TESTABILITY=YES SWIFT_ACTIVE_COMPILATION_CONDITIONS=$hooks
  ls -d "$OUT/dd/Build/Products/$CONFIGURATION"-iphonesimulator/*.app
}

case $what in
  rust) rust ;;
  app) app ;;
  project) project ;;
  all) rust; app ;;
  *) echo "usage: $0 [rust|app|project|all]" >&2; exit 2 ;;
esac

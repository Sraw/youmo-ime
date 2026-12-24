#!/bin/bash
# The macOS input method: its Rust as a static library with UniFFI's Swift, the app of swiftc's, signed ad hoc, its tests,
# and the self-test, which types with the real engine and pack on fields of its own.
# Nothing is installed, registered or opened, and no window is put up: all of it runs over ssh. Run from anywhere.
#   mac/tools/build.sh         everything
#   mac/tools/build.sh rust    the library and its Swift alone
#   mac/tools/build.sh app     mac/build/幽默输入法.app, on the library already built
#   mac/tools/build.sh settings   mac/build/幽默输入法设置.app, the settings program (desktop/settings)
#   mac/tools/build.sh test    the tests, on the library already built
#   mac/tools/build.sh settings-test   all of the settings program compiled, and its tests
#   mac/tools/build.sh self <text pack> [case]...   the self-test, with a library of its own that can be broken on purpose
# ENGINE_DATA: the app/build/generated of another checkout, where this one's has not been made (:app:assembleDebug).
# PROFILE: cargo's (android-dev is built in a minute, and the numbers of the self-test are then not the app's).
# Launch Services is not told of the app either, so xcodebuild is not used, which tells it; starting the app from its
# bundle does too (lsregister -u <app> takes it out). The version: ios/tools/version.sh.
set -euo pipefail
MAC=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$MAC/.." && pwd)
OUT=$MAC/build
RS=$repo/lib/engine-rs
. "$repo/ios/tools/version.sh"
# Info.plist's LSMinimumSystemVersion
export MACOSX_DEPLOYMENT_TARGET=14.0
TARGET=arm64-apple-macos$MACOSX_DEPLOYMENT_TARGET
what=${1:-all}
PROFILE=${PROFILE:-release}
GENERATED=$OUT/generated

# <folder> [cargo flag]...: libyoumo_mac.a and its Swift
library() {
  local to=$OUT/$1
  shift
  . "$repo/tools/rust.sh"
  rust_targets aarch64-apple-darwin
  (
    no_paths
    cd "$RS"
    "$CARGO" rustc --locked --profile "$PROFILE" -p youmo-engine-mac --crate-type staticlib "$@"
    unset CARGO_ENCODED_RUSTFLAGS CFLAGS
    "$CARGO" build --locked -p youmo-engine-mac "$@"
    "$CARGO" build --locked -p youmo-uniffi-bindgen
    rm -rf "$to"
    mkdir -p "$to"
    target/debug/uniffi-bindgen generate target/debug/libyoumo_mac.dylib --language swift --crate youmo_mac -o "$to"
    mv "$to/youmo_macFFI.modulemap" "$to/module.modulemap"
    cp "target/$PROFILE/libyoumo_mac.a" "$to/"
  )
}

# <output> <flag>...: the app's sources but main.swift, and what is given
compile() {
  local to=$1
  shift
  [ -f "$GENERATED/libyoumo_mac.a" ] || { echo "no library: mac/tools/build.sh rust" >&2; exit 1; }
  local sources=()
  for f in "$MAC"/App/*.swift; do [ "$(basename "$f")" = main.swift ] || sources+=("$f"); done
  xcrun --sdk macosx swiftc -target "$TARGET" -swift-version 5 -warnings-as-errors -I "$GENERATED" \
    "${sources[@]}" "$repo/ios/Keyboard/Scene/SceneBytes.swift" "$repo/ios/Keyboard/Scene/ScenePainterShapes.swift" \
    "$GENERATED/youmo_mac.swift" "$GENERATED/libyoumo_mac.a" -o "$to" "$@"
}

# <folder>: what the engine has from the app and the pack lacks
lend() {
  local name data=${ENGINE_DATA:-$repo/app/build/generated}
  for name in emoji chaizi charinfo charlevels opencc auxcode; do
    cp "$data/engine-$name/engine/"*.data "$1/" || { echo "./gradlew :app:assembleDebug makes it, or set ENGINE_DATA" >&2; exit 1; }
  done
  cp "$repo/app/src/main/host-assets/pkgdata/unicode/charselectdata" "$repo/app/src/main/res/raw/"builtin_theme_*.theme "$1/"
}

app() {
  local to=$OUT/幽默输入法.app
  rm -rf "$to"
  mkdir -p "$to/Contents/MacOS" "$to/Contents/Resources"
  compile "$to/Contents/MacOS/Youmo" -O -module-name Youmo "$MAC/App/main.swift"
  sed -e "s/@VERSION@/$YOUMO_VERSION/" -e "s/@BUILD@/$YOUMO_BUILD/" "$MAC/App/Info.plist" > "$to/Contents/Info.plist"
  lend "$to/Contents/Resources"
  cp "$MAC"/App/Resources/* "$to/Contents/Resources/"
  plutil -lint "$to/Contents/Info.plist" >&2
  codesign --force --sign - --options runtime "$to"
  codesign --verify --strict "$to"
  echo "$to"
}

# <cargo command> <flag>...: the settings program is of the desktops' workspace, win/
desktop() {
  . "$repo/tools/rust.sh"
  rust_targets aarch64-apple-darwin
  (
    no_paths
    cd "$repo/win"
    "$CARGO" "$1" --locked -p youmo-settings-win "${@:2}"
  )
}

settings() {
  local to=$OUT/幽默输入法设置.app icons=$OUT/icon.iconset size
  desktop build --release --bin youmo-settings
  rm -rf "$to" "$icons"
  mkdir -p "$to/Contents/MacOS" "$to/Contents/Resources" "$icons"
  cp "$repo/win/target/release/youmo-settings" "$to/Contents/MacOS/"
  sed -e "s/@VERSION@/$YOUMO_VERSION/" -e "s/@BUILD@/$YOUMO_BUILD/" "$MAC/App/Settings.plist" > "$to/Contents/Info.plist"
  for size in 16 32 128 256 512; do
    sips -z $size $size "$repo/ios/App/Assets.xcassets/AppIcon.appiconset/icon.png" --out "$icons/icon_${size}x$size.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$repo/ios/App/Assets.xcassets/AppIcon.appiconset/icon.png" \
      --out "$icons/icon_${size}x$size@2x.png" >/dev/null
  done
  iconutil -c icns "$icons" -o "$to/Contents/Resources/icon.icns"
  rm -rf "$icons"
  plutil -lint "$to/Contents/Info.plist" >&2
  codesign --force --sign - --options runtime "$to"
  codesign --verify --strict "$to"
  echo "$to"
}

tests() {
  local to=$OUT/YoumoTests.xctest frameworks
  frameworks=$(xcrun --sdk macosx --show-sdk-platform-path)/Developer
  rm -rf "$to"
  mkdir -p "$to/Contents/MacOS" "$to/Contents/Resources"
  compile "$to/Contents/MacOS/YoumoTests" -g -Onone -module-name YoumoTests -emit-library -Xlinker -bundle \
    -F "$frameworks/Library/Frameworks" -I "$frameworks/usr/lib" -L "$frameworks/usr/lib" \
    -Xlinker -rpath -Xlinker "$frameworks/Library/Frameworks" -Xlinker -rpath -Xlinker "$frameworks/usr/lib" "$MAC"/Tests/*.swift
  cp "$MAC"/Tests/Fixtures/* "$MAC/App/Info.plist" "$to/Contents/Resources/"
  sed -e 's/YOUMO/io.github.sraw.youmo.tests/' > "$to/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>YOUMO</string>
<key>CFBundleExecutable</key><string>YoumoTests</string>
<key>CFBundlePackageType</key><string>BNDL</string>
</dict></plist>
PLIST
  codesign --force --sign - "$to"
  xcrun xctest "$to"
}

self() {
  [ $# -gt 0 ] && [ -f "$1" ] || { echo "usage: $0 self <text pack> [case]..." >&2; exit 2; }
  local pack=$1
  shift
  library faults --features faults
  GENERATED=$OUT/faults compile "$OUT/SelfTest" -O -module-name SelfTest "$MAC/Tests/Fakes.swift" "$MAC"/SelfTest/*.swift
  desktop build --example ask
  cp "$repo/win/target/debug/examples/ask" "$OUT/"
  rm -rf "$OUT/lent"
  mkdir -p "$OUT/lent"
  lend "$OUT/lent"
  "$OUT/SelfTest" "$pack" "$OUT/lent" "$@"
}

case $what in
  all) library generated; app; tests; settings ;;
  rust) library generated ;;
  app) app ;;
  settings) settings ;;
  test) tests ;;
  settings-test) desktop test --all-targets ;;
  self) shift; self "$@" ;;
  *) echo "usage: $0 [rust|app|settings|test|settings-test|self]" >&2; exit 2 ;;
esac

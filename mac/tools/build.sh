#!/bin/bash
# The macOS input method: its Rust as a static library with UniFFI's Swift, the app of swiftc's, signed ad hoc, and its tests.
# Nothing is installed, registered or opened, and no window is put up: all of it runs over ssh. Run from anywhere.
#   mac/tools/build.sh         everything
#   mac/tools/build.sh rust    the library and its Swift alone
#   mac/tools/build.sh app     mac/build/幽默输入法.app, on the library already built
#   mac/tools/build.sh test    the tests, on the library already built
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

rust() {
  . "$repo/tools/rust.sh"
  rust_targets aarch64-apple-darwin
  no_paths
  cd "$RS"
  "$CARGO" rustc --locked --release -p youmo-engine-mac --crate-type staticlib
  unset CARGO_ENCODED_RUSTFLAGS CFLAGS
  "$CARGO" build --locked -p youmo-engine-mac -p youmo-uniffi-bindgen
  rm -rf "$OUT/generated"
  mkdir -p "$OUT/generated"
  target/debug/uniffi-bindgen generate target/debug/libyoumo_mac.dylib --language swift --crate youmo_mac -o "$OUT/generated"
  mv "$OUT/generated/youmo_macFFI.modulemap" "$OUT/generated/module.modulemap"
  cp target/release/libyoumo_mac.a "$OUT/generated/"
}

# <output> <flag>...: the app's sources but main.swift, and what is given
compile() {
  local to=$1
  shift
  [ -f "$OUT/generated/libyoumo_mac.a" ] || { echo "no library: mac/tools/build.sh rust" >&2; exit 1; }
  local sources=()
  for f in "$MAC"/App/*.swift; do [ "$(basename "$f")" = main.swift ] || sources+=("$f"); done
  xcrun --sdk macosx swiftc -target "$TARGET" -swift-version 5 -warnings-as-errors -I "$OUT/generated" \
    "${sources[@]}" "$repo/ios/Keyboard/Scene/SceneBytes.swift" "$repo/ios/Keyboard/Scene/ScenePainterShapes.swift" \
    "$OUT/generated/youmo_mac.swift" "$OUT/generated/libyoumo_mac.a" -o "$to" "$@"
}

app() {
  local to=$OUT/幽默输入法.app
  rm -rf "$to"
  mkdir -p "$to/Contents/MacOS" "$to/Contents/Resources"
  compile "$to/Contents/MacOS/Youmo" -O -module-name Youmo "$MAC/App/main.swift"
  sed -e "s/@VERSION@/$YOUMO_VERSION/" -e "s/@BUILD@/$YOUMO_BUILD/" "$MAC/App/Info.plist" > "$to/Contents/Info.plist"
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

case $what in
  all) rust; app; tests ;;
  rust) rust ;;
  app) app ;;
  test) tests ;;
  *) echo "usage: $0 [rust|app|test]" >&2; exit 2 ;;
esac

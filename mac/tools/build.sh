#!/bin/bash
# The macOS input method: its Rust as a static library with UniFFI's Swift, the app of swiftc's, signed ad hoc, its tests,
# and the self-test, which types with the real engine and pack on fields of its own.
# Nothing is installed, registered or opened, and no window is put up: all of it runs over ssh. Run from anywhere.
#   mac/tools/build.sh         everything
#   mac/tools/build.sh rust    the library and its Swift alone
#   mac/tools/build.sh app     mac/build/幽默输入法.app, on the library already built
#   mac/tools/build.sh settings   mac/build/幽默输入法设置.app, the settings program (desktop/settings)
#   mac/tools/build.sh scripts <folder>   what the installer runs (mac/Installer), made there
#   mac/tools/build.sh test    the tests, on the library already built
#   mac/tools/build.sh settings-test   all of the settings program compiled, and its tests
#   mac/tools/build.sh self <text pack> [case]...   the self-test, with a library of its own that can be broken on purpose
# ENGINE_DATA: the app/build/generated of another checkout, where this one's has not been made (:app:assembleDebug).
# VOICE=real: with the process that listens and what build-voice.sh made for it; VOICE=fake: the process alone, which says
# made-up words. For trying alone: package.sh takes neither but as --untried.
# PROFILE: cargo's (android-dev is built in a minute, and the numbers of the self-test are then not the app's).
# Launch Services is not told of the app either, so xcodebuild is not used, which tells it; starting the app from its
# bundle does too (lsregister -u <app> takes it out). TEST, BETA and the version: mac/tools/version.sh; the installer: package.sh.
set -euo pipefail
MAC=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$MAC/.." && pwd)
OUT=$MAC/build
RS=$repo/lib/engine-rs
. "$MAC/tools/version.sh"
export MACOSX_DEPLOYMENT_TARGET=$YOUMO_LEAST_MACOS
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
    case ${VOICE:-} in
      '') ;;
      fake) set -- "$@" --features fake-voice ;;
      *) set -- "$@" --features voice ;;
    esac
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

info() { sed -e "s/@VERSION@/$YOUMO_VERSION/" -e "s/@BUILD@/$YOUMO_BUILD/" -e "s/@SHOWN@/$YOUMO_SHOWN/" "$MAC/App/$1"; }

# <folder>: the process that listens; with YOUMO_VOICE_NATIVE it can recognize
voice() {
  . "$repo/tools/rust.sh"
  (
    no_paths
    cd "$RS"
    "$CARGO" build --locked --release -p youmo-desk-voice
  )
  cp "$RS/target/release/youmo-voice" "$1/"
  strip -S "$1/youmo-voice"
  codesign --force --sign - --options runtime "$1/youmo-voice"
}

app() {
  local to=$OUT/幽默输入法.app
  rm -rf "$to"
  mkdir -p "$to/Contents/MacOS" "$to/Contents/Resources"
  compile "$to/Contents/MacOS/Youmo" -O -module-name Youmo "$MAC/App/main.swift"
  case ${VOICE:-} in
    '') ;;
    fake) voice "$to/Contents/MacOS" ;;
    real)
      [ -f "$OUT/voice/libyoumo_voice.a" ] || { echo "no recognizers: mac/tools/build-voice.sh" >&2; exit 1; }
      # apart, or its failing would go unseen
      local sources
      sources=$("$MAC/tools/build-voice.sh" --sources) || exit 1
      [ "$(cat "$OUT/voice/made-from" 2>/dev/null)" = "$sources" ] ||
        { echo "the recognizers are older than their sources: mac/tools/build-voice.sh" >&2; exit 1; }
      YOUMO_VOICE_NATIVE=$OUT/voice voice "$to/Contents/MacOS"
      cp "$OUT/voice/silero_vad.ort" "$to/Contents/Resources/"
      # the promise in PRIVACY.md: what listens reaches no network
      if otool -L "$to/Contents/MacOS/youmo-voice" | grep -i network ||
        nm -u "$to/Contents/MacOS/youmo-voice" | grep -E '_(socket|connect|bind|sendto|getaddrinfo|CFSocket.*|CFStreamCreate.*)$' ||
        strings "$to/Contents/MacOS/youmo-voice" | grep -i "events.data.microsoft"; then
        echo "youmo-voice could reach the network" >&2
        exit 1
      fi
      codesign --force --sign - --options runtime --entitlements "$MAC/App/Voice.entitlements" "$to/Contents/MacOS/youmo-voice"
      ;;
    *) echo "VOICE is real or fake" >&2; exit 2 ;;
  esac
  # the linker names every object file by its path on this Mac, for a debugger
  strip -S "$to/Contents/MacOS/Youmo"
  info Info.plist > "$to/Contents/Info.plist"
  lend "$to/Contents/Resources"
  cp "$MAC"/App/Resources/* "$to/Contents/Resources/"
  plutil -lint "$to/Contents/Info.plist" >&2
  if [ "${VOICE:-}" = real ]; then
    plutil -insert NSMicrophoneUsageDescription -string '语音输入时用。识别在这台电脑上完成，录音不保存、不上传。' "$to/Contents/Info.plist"
    codesign --force --sign - --options runtime --entitlements "$MAC/App/Voice.entitlements" "$to"
  else
    codesign --force --sign - --options runtime "$to"
  fi
  codesign --verify --strict "$to"
  echo "$to"
}

scripts() {
  mkdir -p "$1"
  xcrun --sdk macosx swiftc -O -target "$TARGET" -file-prefix-map "$repo=/youmo" "$MAC/Installer/place.swift" -o "$1/place"
  strip -S "$1/place"
  cp "$MAC/Installer/preinstall" "$MAC/Installer/postinstall" "$1/"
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
  strip -S "$to/Contents/MacOS/youmo-settings"
  info Settings.plist > "$to/Contents/Info.plist"
  # the input method's too: this one is where the user finds it
  CARGO=$CARGO python3 "$repo/app/licenses/licenses.py" macos "$to/Contents/Resources/licenses.txt"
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
  library faults --features faults --features fake-voice
  GENERATED=$OUT/faults compile "$OUT/SelfTest" -O -module-name SelfTest "$MAC/Tests/Fakes.swift" "$MAC"/SelfTest/*.swift
  desktop build --example ask
  cp "$repo/win/target/debug/examples/ask" "$OUT/"
  voice "$OUT"
  rm -rf "$OUT/lent"
  mkdir -p "$OUT/lent"
  lend "$OUT/lent"
  scripts "$OUT/scripts"
  "$OUT/SelfTest" "$pack" "$OUT/lent" "$@"
}

case $what in
  all) library generated; app; tests; settings ;;
  rust) library generated ;;
  app) app ;;
  settings) settings ;;
  scripts) scripts "$2" ;;
  test) tests ;;
  settings-test) desktop test --all-targets ;;
  self) shift; self "$@" ;;
  *) echo "usage: $0 [rust|app|settings|scripts|test|settings-test|self]" >&2; exit 2 ;;
esac

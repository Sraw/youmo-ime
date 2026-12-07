#!/bin/bash
# The Rust engine as an XCFramework (device + simulator static libraries, UniFFI's Swift and header), the Xcode
# project from project.yml (xcodegen), and the app with its keyboard for the simulator. Run from anywhere.
#   ios/tools/build.sh           everything
#   ios/tools/build.sh rust      the XCFramework and Swift bindings alone
#   ios/tools/build.sh app       the project and the simulator build alone (the XCFramework already built)
# CARGO: cargo to use (default: the one on the PATH, then ~/.cargo/bin, then rustup's stable toolchain).
set -euo pipefail
IOS=$(cd "$(dirname "$0")/.." && pwd)
RS=$IOS/../lib/engine-rs
OUT=$IOS/build
# rustup's proxies may be missing (this Mac has the toolchain's own bin alone)
export PATH=$PATH:$HOME/.cargo/bin:$(echo "$HOME"/.rustup/toolchains/stable-*/bin | tr ' ' :)
CARGO=${CARGO:-cargo}
# the Xcode targets' minimum: the libraries are built for it, so the link does not warn about newer objects
export IPHONEOS_DEPLOYMENT_TARGET=17.0
what=${1:-all}

rust() {
  for t in aarch64-apple-ios aarch64-apple-ios-sim; do
    rustup target list --installed 2>/dev/null | grep -qx "$t" || { echo "missing: rustup target add $t" >&2; exit 1; }
  done
  cd "$RS"
  # the static library alone: the crate's cdylib is only for the generator below. The simulator's also trusts the
  # committed test key (debug packs); a device library never does
  "$CARGO" rustc --locked --release -p youmo-engine-ios --target aarch64-apple-ios --crate-type staticlib
  "$CARGO" rustc --locked --release -p youmo-engine-ios --target aarch64-apple-ios-sim --features test-key \
    --crate-type staticlib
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

app() {
  command -v xcodegen >/dev/null || { echo "missing: brew install xcodegen" >&2; exit 1; }
  cd "$IOS"
  xcodegen generate --quiet
  # simulator builds are signed ad hoc (the entitlements, the App Group among them, embedded); no team needed
  xcodebuild -project Youmo.xcodeproj -scheme Youmo -configuration Debug \
    -destination 'generic/platform=iOS Simulator' -derivedDataPath "$OUT/dd" build-for-testing -quiet
  ls -d "$OUT"/dd/Build/Products/Debug-iphonesimulator/*.app
}

case $what in
  rust) rust ;;
  app) app ;;
  all) rust; app ;;
  *) echo "usage: $0 [rust|app|all]" >&2; exit 2 ;;
esac

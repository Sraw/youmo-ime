#!/bin/bash
# The backup through the Swift binding, on this Mac: no simulator, no Xcode project. Run from anywhere.
# CARGO: as build.sh's.
set -euo pipefail
TOOLS=$(cd "$(dirname "$0")" && pwd)
export PATH=$PATH:$HOME/.cargo/bin:$(echo "$HOME"/.rustup/toolchains/stable-*/bin | tr ' ' :)
CARGO=${CARGO:-cargo}
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
cd "$TOOLS/../../lib/engine-rs"
"$CARGO" build -q --locked -p youmo-engine-ios -p youmo-uniffi-bindgen -p youmo-backup
target/debug/uniffi-bindgen generate target/debug/libyoumo_ios.dylib --language swift --crate youmo_ios -o "$tmp/swift"
# swiftc takes top-level code from main.swift alone
cp "$TOOLS/backup-test.swift" "$tmp/main.swift"
mkdir "$tmp/run"
swiftc -o "$tmp/backup-test" "$tmp/main.swift" "$tmp/swift/youmo_ios.swift" \
  -Xcc "-fmodule-map-file=$tmp/swift/youmo_iosFFI.modulemap" -I "$tmp/swift" target/debug/libyoumo_ios.dylib
DYLD_LIBRARY_PATH=target/debug "$tmp/backup-test" backup/tests/handed-round.zip "$PWD/target/debug/youmo-backup" "$tmp/run"

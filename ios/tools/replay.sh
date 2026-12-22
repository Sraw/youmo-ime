#!/bin/bash
# youmo-replay's cases through the Swift binding on this Mac: ffi-ios built for the host with its `replay` feature,
# UniFFI's Swift, and a command-line runner calling replayCheck. Fails unless every case answers as `cargo test`
# does; prints the doors (youmo_replay::doors) iOS has not connected yet, and fails if they are not those named here. No simulator: the same Swift and Rust, compiled for macOS.
# CARGO: cargo to use (default: the one on the PATH, then ~/.cargo/bin, then rustup's stable toolchain).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RS=$ROOT/lib/engine-rs
OUT=$RS/target/replay-swift
# rustup's proxies may be missing (this Mac has the toolchain's own bin alone)
export PATH=$PATH:$HOME/.cargo/bin:$(echo "$HOME"/.rustup/toolchains/stable-*/bin | tr ' ' :)
CARGO=${CARGO:-cargo}

cd "$RS"
"$CARGO" build --locked -q -p youmo-engine-ios -p youmo-uniffi-bindgen --features youmo-engine-ios/replay
rm -rf "$OUT"
mkdir -p "$OUT"
target/debug/uniffi-bindgen generate target/debug/libyoumo_ios.dylib --language swift --crate youmo_ios -o "$OUT"
cat > "$OUT/main.swift" <<'SWIFT'
import Foundation

let report = replayCheck(root: CommandLine.arguments[1])
for line in report.split(separator: "\n") where !line.hasSuffix("\tok") {
    print(line)
}
// connected in ffi-ios/src/replay_door.rs, a door leaves this list
// "0 cases" passes nothing: no golden files found
// its last line: "replay <n> cases, …"
let ran = report.split(separator: "\n").last.map { $0.split(separator: " ") }.flatMap { $0.count > 1 ? Int($0[1]) : nil } ?? 0
exit(ran > 0 && report.hasSuffix(" cases, 0 failed, not connected: bar") ? 0 : 1)
SWIFT
swiftc -module-name ReplaySwift -I "$OUT" -Xcc -fmodule-map-file="$OUT/youmo_iosFFI.modulemap" \
  "$OUT/youmo_ios.swift" "$OUT/main.swift" -L target/debug -lyoumo_ios -Xlinker -rpath -Xlinker "$RS/target/debug" \
  -o "$OUT/replay"
"$OUT/replay" "$ROOT"

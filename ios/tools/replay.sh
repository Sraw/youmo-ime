#!/bin/bash
# youmo-replay's cases through the Swift binding on this Mac: ffi-ios built for the host with its `replay` feature,
# UniFFI's Swift, and a command-line runner calling replayCheck. Fails unless every case answers as `cargo test`
# does; prints the doors (youmo_replay::doors) iOS has not connected yet, and fails if they are not those named here. No simulator: the same Swift and Rust, compiled for macOS.
# The Rust: tools/rust.sh, the pinned one alone (CARGO as there).
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/../.." && pwd)
RS=$ROOT/lib/engine-rs
OUT=$RS/target/replay-swift
repo=$ROOT
. "$repo/tools/rust.sh"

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
let words: [Substring] = (report.split(separator: "\n").last ?? "").split(separator: " ")
let ran: Int = words.count > 1 ? Int(words[1]) ?? 0 : 0
exit(ran > 0 && report.hasSuffix(" cases, 0 failed, not connected: bar") ? 0 : 1)
SWIFT
swiftc -module-name ReplaySwift -I "$OUT" -Xcc -fmodule-map-file="$OUT/youmo_iosFFI.modulemap" \
  "$OUT/youmo_ios.swift" "$OUT/main.swift" -L target/debug -lyoumo_ios -Xlinker -rpath -Xlinker "$RS/target/debug" \
  -o "$OUT/replay"
"$OUT/replay" "$ROOT"

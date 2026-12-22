#!/bin/sh
# The handwriting runtime (ink/, with build-ort.sh's onnxruntime linked in), stripped, into entry/libs/arm64-v8a, with
# its symbols in harmony/.symbols.
# DEVECO_SDK_HOME as for ohos-cc.sh; YOUMO_ORT_DIR as for build-ort.sh.
set -e
here="$(cd "$(dirname "$0")" && pwd)"
ort="${YOUMO_ORT_DIR:-$here/../.ort}"
if [ "$(cat "$ort/key" 2>/dev/null)" != "$("$here/build-ort.sh" --key)" ]; then
  if [ -f "$ort/key" ]; then
    echo "the onnxruntime in $ort is not this source's (its version, patch, operators or script changed)" >&2
  else
    echo "no onnxruntime for handwriting in $ort" >&2
  fi
  echo "run harmony/tools/build-ort.sh (once, some 10 minutes), or set YOUMO_ORT_DIR to where one is built" >&2
  exit 1
fi
ort="$(cd "$ort" && pwd)"
out="$here/../entry/libs/arm64-v8a"
symbols="$here/../.symbols"
mkdir -p "$out" "$symbols"
symbols="$(cd "$symbols" && pwd)"
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
cd "$here/../ink"
"$here/ohos-cc.sh" --driver-mode=g++ -std=c++17 -Os -fPIC -ffunction-sections -fdata-sections \
  -fstack-protector-strong -Wall -Wextra -Werror -gline-tables-only -isystem "$ort/include" -shared \
  -o "$symbols/libyoumo_ink.so" ink.cpp \
  "$ort/libonnxruntime.a" -static-libstdc++ --rtlib=compiler-rt -fuse-ld=lld -lunwind -Wl,--gc-sections \
  -Wl,--no-undefined -Wl,-z,noexecstack,-z,relro,-z,now,-z,start-stop-visibility=hidden \
  -Wl,-soname,libyoumo_ink.so -Wl,--version-script=exports.map
"$sdk/native/llvm/bin/llvm-strip" -o "$out/libyoumo_ink.so" "$symbols/libyoumo_ink.so"
ls -l "$out/libyoumo_ink.so"

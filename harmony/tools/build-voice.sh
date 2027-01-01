#!/bin/sh
# Voice input's native library for HarmonyOS, libyoumo_voice.so (lib/engine-rs/voice-ohos), stripped, into
# entry/libs/arm64-v8a, with its symbols in harmony/.symbols; and silero v6.3, the VAD Android's APK carries, in ORT format (this onnxruntime reads no other)
# as .voice/silero_vad.ort, which build-hap.sh puts in rawfile/voice. sherpa-onnx with its C door and Fun-ASR's runtime
# on llama.cpp are built static by the SDK's CMake on build-ort.sh's onnxruntime; their downloads are checked by their
# own CMake files. The work stays in harmony/.voice (git-ignored) between runs, a few minutes the first time.
# DEVECO_SDK_HOME as for ohos-cc.sh; YOUMO_ORT_DIR as for build-ort.sh; JOBS: compiles at once (default 6); CARGO
# as for build-so.sh.
set -e
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
. "$repo/tools/rust.sh"
rust_targets aarch64-unknown-linux-ohos
ort="${YOUMO_ORT_DIR:-$here/../.ort}"
if [ "$(cat "$ort/key" 2>/dev/null)" != "$("$here/build-ort.sh" --key)" ]; then
  echo "no onnxruntime of this source in $ort: run harmony/tools/build-ort.sh, or set YOUMO_ORT_DIR" >&2
  exit 1
fi
ort="$(cd "$ort" && pwd)"
sdk="${DEVECO_SDK_HOME:-/Applications/DevEco-Studio.app/Contents/sdk}/default/openharmony"
native="$sdk/native"
work="$here/../.voice"
mkdir -p "$work/lib"
work="$(cd "$work" && pwd)"
jobs="${JOBS:-6}"
cmake="$native/build-tools/cmake/bin/cmake"
# sections apart so that the link keeps only what the library reaches
no_paths
flags="-ffunction-sections -fdata-sections -gline-tables-only$NO_PATHS_C"
configure() {
  "$cmake" -G Ninja -DCMAKE_MAKE_PROGRAM="$native/build-tools/cmake/bin/ninja" \
    -DCMAKE_TOOLCHAIN_FILE="$native/build/cmake/ohos.toolchain.cmake" -DOHOS_ARCH=arm64-v8a -DOHOS_STL=c++_static \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags" "$@" >"$work/cmake.log" 2>&1 ||
    { tail -30 "$work/cmake.log" >&2; exit 1; }
}

# sherpa-onnx: the recognizer, the VAD and the C door, on the onnxruntime above (its headers; the library is linked last)
SHERPA_ONNXRUNTIME_INCLUDE_DIR="$ort/include" SHERPA_ONNXRUNTIME_LIB_DIR="$ort" \
  configure -S "$repo/lib/sherpa-onnx/src/main/cpp" -B "$work/sherpa" -DBUILD_SHARED_LIBS=OFF \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=ON -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF
"$cmake" --build "$work/sherpa" --target sherpa-onnx-c-api -j "$jobs" >"$work/build.log" ||
  { tail -30 "$work/build.log" >&2; exit 1; }
cp "$work"/sherpa/lib/*.a "$work/lib/"

# Fun-ASR's runtime with llama.cpp and one ggml CPU backend (lib/funasr's CMake, its OHOS branch)
configure -S "$repo/lib/funasr/src/main/cpp" -B "$work/funasr"
"$cmake" --build "$work/funasr" --target funasr-core -j "$jobs" >"$work/build.log" ||
  { tail -30 "$work/build.log" >&2; exit 1; }
cp "$work/funasr/libfunasr-core.a" "$work"/funasr/_deps/llama_cpp-build/src/libllama.a \
  "$work"/funasr/_deps/llama_cpp-build/ggml/src/libggml*.a "$work/lib/"
cp "$ort/libonnxruntime.a" "$work/lib/"

# the door's table and the polish tagger (harmony/voice/door.cpp), on the same onnxruntime
mkdir -p "$work/door"
"$here/ohos-cc.sh" --driver-mode=g++ -std=c++17 -Os -fPIC $flags -fvisibility=hidden -fstack-protector-strong -Wall \
  -Wextra -Werror -isystem "$ort/include" -I"$repo/lib/sherpa-onnx/src/main/cpp" -I"$repo/lib/funasr/src/main/cpp" \
  -c "$here/../voice/door.cpp" -o "$work/door/door.o"
rm -f "$work/lib/libyoumo-voice-door.a"
"$native/llvm/bin/llvm-ar" rcs "$work/lib/libyoumo-voice-door.a" "$work/door/door.o"

# the library
export OHOS_NDK_HOME="$sdk"
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_OHOS_LINKER="$here/ohos-cc.sh"
export YOUMO_VOICE_NATIVE="$work/lib"
(cd "$repo/lib/engine-rs" &&
  "$CARGO" build --locked -p youmo-voice-ohos --target aarch64-unknown-linux-ohos --release)
out="$here/../entry/libs/arm64-v8a"
mkdir -p "$out" "$here/../.symbols"
cp "$repo/lib/engine-rs/target/aarch64-unknown-linux-ohos/release/libyoumo_voice.so" "$here/../.symbols/"
"$native/llvm/bin/llvm-strip" -o "$out/libyoumo_voice.so" \
  "$repo/lib/engine-rs/target/aarch64-unknown-linux-ohos/release/libyoumo_voice.so"
ls -l "$out/libyoumo_voice.so"

PYTHON="$(dirname "$sdk")/../../plugins/app-analyzer/lib/python/bin/python3" "$here/silero.sh" "$work"

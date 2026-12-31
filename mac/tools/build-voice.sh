#!/bin/bash
# What youmo-voice recognizes with on macOS, mac/build/voice/libyoumo_voice.a, linked into it:
# sherpa-onnx's C door, Fun-ASR's runtime and the polish tagger behind harmony/voice/door.h's one table, on an
# onnxruntime of the same source and operators as HarmonyOS's (harmony/tools/build-ort.sh). Some 5 minutes from nothing;
# a second run builds what changed. The work stays in mac/build/voice (3 GB).
# SILERO: silero_vad.ort as harmony/tools/build-voice.sh makes it (default: harmony/.voice's).
# CMAKE: a cmake with ninja beside it (default: the Android SDK's). JOBS: compiles at once (default 6).
set -euo pipefail
MAC=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$MAC/.." && pwd)
. "$MAC/tools/version.sh"
export MACOSX_DEPLOYMENT_TARGET=$YOUMO_LEAST_MACOS
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
work=$MAC/build/voice
jobs=${JOBS:-6}
cmake=${CMAKE:-$(command ls -d "$HOME"/Library/Android/sdk/cmake/*/bin/cmake 2>/dev/null | tail -1)}
[ -x "$cmake" ] || { echo "no cmake: set CMAKE" >&2; exit 1; }
python=$(command -v python3)
# only these tools: what Homebrew has must not change the result
export PATH="$(dirname "$cmake"):/usr/bin:/bin:/usr/sbin:/sbin"
mkdir -p "$work"
# --sources: what the library is made from, for build.sh to know an old one by
made_from() {
  local sum
  # apart, or its failing would go unseen
  sum=$("$repo/tools/made-from.sh" lib/sherpa-onnx/src/main/cpp lib/funasr/src/main/cpp \
    harmony/voice/door.{h,cpp} harmony/ort/operators.config harmony/tools/build-ort.sh mac/tools/build-voice.sh) || return
  echo "macOS $YOUMO_LEAST_MACOS $sum"
}
if [ "${1:-}" = --sources ]; then made_from; exit; fi
silero=${SILERO:-$repo/harmony/.voice/silero_vad.ort}
[ -f "$silero" ] || { echo "no $silero: set SILERO" >&2; exit 1; }
echo "6a2a61b5ef69eb40179821f5f49818161266dfc3cf2593f93afa4a1299c09a81  $silero" | shasum -a 256 -c -s ||
  { echo "$silero: not the pinned SHA-256" >&2; exit 1; }
# no build info of this repository's git commit in it
export GIT_CEILING_DIRECTORIES=$work

pin() { sed -n "s/^$1=//p" "$repo/harmony/tools/build-ort.sh"; }
version=$(pin version)
# as it is now: changed while this runs, the library is an old one
sources=$(made_from)
rm -f "$work/made-from"
fetch() { # <url> <sha256> <file>
  [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
  echo "$2  $3" | shasum -a 256 -c -s || { rm -f "$3"; echo "$1: not the pinned SHA-256" >&2; exit 1; }
}
flags="-ffunction-sections -fdata-sections -ffile-prefix-map=$repo=/youmo -ffile-prefix-map=$HOME=/build"
# <name> <source> [flag]...
configure() {
  local name=$1 source=$2
  shift 2
  "$cmake" -G Ninja -S "$source" -B "$work/$name" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64 \
    -DCMAKE_POLICY_VERSION_MINIMUM=3.5 -DCMAKE_C_FLAGS="$flags" -DCMAKE_CXX_FLAGS="$flags ${CXX_MORE:-}" \
    "$@" >"$work/$name.log" 2>&1 || { tail -30 "$work/$name.log" >&2; exit 1; }
}
# <name> <target>
make() {
  nice "$cmake" --build "$work/$1" --target "$2" -j "$jobs" >"$work/$1.log" 2>&1 ||
    { grep -m5 -A8 error "$work/$1.log" >&2; exit 1; }
}

source=$work/onnxruntime-$version
if [ ! -d "$source" ]; then
  fetch "https://codeload.github.com/microsoft/onnxruntime/tar.gz/refs/tags/v$version" "$(pin sha256)" "$work/ort.tar.gz"
  rm -rf "$source.part"
  mkdir "$source.part"
  top=onnxruntime-$version
  tar xzf "$work/ort.tar.gz" -C "$source.part" --strip-components 1 --exclude "$top/onnxruntime/test" \
    "$top/cmake" "$top/include" "$top/onnxruntime" "$top/orttraining" "$top/tools" "$top/VERSION_NUMBER" "$top/LICENSE"
  mv "$source.part" "$source"
  rm "$work/ort.tar.gz"
fi
fetch "$(pin flatbuffers)" "$(pin flatbuffers_sha256)" "$work/flatbuffers.whl"
mkdir -p "$work/ort"
PYTHONPATH=$work/flatbuffers.whl PYTHONDONTWRITEBYTECODE=1 "$python" "$source/tools/ci_build/reduce_op_kernels.py" \
  "$repo/harmony/ort/operators.config" --cmake_build_dir "$work/ort" >"$work/reduce.log" 2>&1 ||
  { tail -20 "$work/reduce.log" >&2; exit 1; }
# exceptions stay: without them a damaged model ends the process instead of failing to open
configure ort "$source/cmake" --compile-no-warning-as-error -DFETCHCONTENT_TRY_FIND_PACKAGE_MODE=NEVER \
  -DPython_EXECUTABLE="$python" -DPython3_EXECUTABLE="$python" \
  -Donnxruntime_BUILD_SHARED_LIB=OFF -Donnxruntime_BUILD_UNIT_TESTS=OFF -Donnxruntime_MINIMAL_BUILD=ON \
  -Donnxruntime_REDUCED_OPS_BUILD=ON -Donnxruntime_ENABLE_REDUCED_OPERATOR_TYPE_SUPPORT=ON \
  -Donnxruntime_DISABLE_ML_OPS=ON -Donnxruntime_DISABLE_EXCEPTIONS=OFF -Donnxruntime_DISABLE_RTTI=OFF \
  -Donnxruntime_GENERATE_TEST_REPORTS=OFF -Donnxruntime_USE_TELEMETRY=OFF
make ort all
rm -rf "$work/lib"
mkdir -p "$work/lib/include"
cp "$source"/include/onnxruntime/core/session/onnxruntime_*.h "$work/lib/include/"
find "$work/ort" -name '*.a' -print0 | sort -z | xargs -0 libtool -static -no_warning_for_no_symbols -o "$work/lib/libonnxruntime.a"

CXX_MORE=-DSHERPA_ONNX_DISABLE_COREML SHERPA_ONNXRUNTIME_INCLUDE_DIR=$work/lib/include SHERPA_ONNXRUNTIME_LIB_DIR=$work/lib \
  configure sherpa "$repo/lib/sherpa-onnx/src/main/cpp" -DBUILD_SHARED_LIBS=OFF \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=ON -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF
make sherpa sherpa-onnx-c-api

# its CMakeLists.txt builds for what an M1 can run; built for a newer one it takes 250 MB more and is no faster (082-desktop-voice.md §8)
configure funasr "$repo/lib/funasr/src/main/cpp"
make funasr funasr-core

clang++ -std=c++17 -Os -arch arm64 $flags -Wall -Wextra -Werror -isystem "$work/lib/include" \
  -I"$repo/lib/sherpa-onnx/src/main/cpp" -I"$repo/lib/funasr/src/main/cpp" -c "$repo/harmony/voice/door.cpp" -o "$work/door.o"
llama=$work/funasr/_deps/llama_cpp-build
libtool -static -no_warning_for_no_symbols -o "$work/libyoumo_voice.a" "$work/door.o" "$work"/sherpa/lib/*.a \
  "$work/funasr/libfunasr-core.a" "$llama/src/libllama.a" "$llama"/ggml/src/libggml*.a "$work/lib/libonnxruntime.a"
command ls -l "$work/libyoumo_voice.a"
cp "$silero" "$work/silero_vad.ort"
echo "$sources" >"$work/made-from"

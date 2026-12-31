#!/bin/bash
# What youmo-voice recognizes with on Windows x64, win/target/voice-native/youmo_voice.lib, linked into it, made on a Mac:
# sherpa-onnx's C door, Fun-ASR's runtime and the polish tagger behind harmony/voice/door.h's one table, on an onnxruntime
# of the same source and operators as HarmonyOS's (harmony/tools/build-ort.sh). A second run builds what changed. The
# work stays in win/target/voice-native.
# SILERO: silero_vad.ort as harmony/tools/build-voice.sh makes it (default: harmony/.voice's).
# LLVM: the bin folder of an LLVM 22.1.0 (default: fetched, 1.5 GB). XWIN: the Windows SDK (default: cargo-xwin's, there
# after any build of win/). CMAKE: a cmake with ninja beside it (default: the Android SDK's). JOBS: compiles at once (6).
set -euo pipefail
win=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "$win/.." && pwd)
# onnxruntime's official builds send usage records to Microsoft unless told not to
export ORT_DISABLE_TELEMETRY=1
work=$win/target/voice-native
jobs=${JOBS:-6}
cmake=${CMAKE:-$(command ls -d "$HOME"/Library/Android/sdk/cmake/*/bin/cmake 2>/dev/null | tail -1)}
[ -x "$cmake" ] || { echo "no cmake: set CMAKE" >&2; exit 1; }
export XWIN=${XWIN:-$HOME/Library/Caches/cargo-xwin/xwin}
[ -d "$XWIN/sdk/include" ] || { echo "no $XWIN: build win/ once, or set XWIN" >&2; exit 1; }
python=$(command -v python3)
# only these tools: what Homebrew has must not change the result
PATH="$(dirname "$cmake"):/usr/bin:/bin:/usr/sbin:/sbin"
export PATH
silero=${SILERO:-$repo/harmony/.voice/silero_vad.ort}
[ -f "$silero" ] || { echo "no $silero: set SILERO" >&2; exit 1; }
mkdir -p "$work"
# no build info of this repository's git commit in it
export GIT_CEILING_DIRECTORIES=$work

pin() { sed -n "s/^$1=//p" "$repo/harmony/tools/build-ort.sh"; }
version=$(pin version)
fetch() { # <url> <sha256> <file>
  [ -f "$3" ] || curl -fsSL --retry 3 -o "$3" "$1"
  echo "$2  $3" | shasum -a 256 -c -s || { mv -f "$3" "$3.bad"; echo "$1: not the pinned SHA-256" >&2; exit 1; }
}
# a folder to unpack into, empty
fresh() { rm -rf "${work:?}/$1"; mkdir -p "${work:?}/$1"; }

if [ -z "${LLVM:-}" ]; then
  LLVM=$work/llvm/bin
  if [ ! -d "$LLVM" ]; then
    name=LLVM-22.1.0-macOS-ARM64
    fetch "https://github.com/llvm/llvm-project/releases/download/llvmorg-22.1.0/$name.tar.xz" \
      cd5e615f4dab23d0239359cd343202c5f6ceeaf072c245a3c685d73afac09646 "$work/llvm.tar.xz"
    fresh llvm.part
    tools=()
    for tool in clang clang-22 clang-cl lld lld-link llvm-ar llvm-lib llvm-ml llvm-mt llvm-rc llvm-readobj; do
      tools+=("$name/bin/$tool")
    done
    tar xJf "$work/llvm.tar.xz" -C "$work/llvm.part" --strip-components 1 "${tools[@]}" "$name/lib/clang/22/include"
    mv "$work/llvm.part" "$work/llvm"
    rm "${work:?}/llvm.tar.xz"
  fi
fi
export LLVM

# Microsoft's assembler runs on Windows alone, and LLVM's does not know all of onnxruntime's assembly. What this one makes
# of it was held against ml64's own objects of the same files.
export UASM=$work/uasm
if [ ! -x "$UASM/uasm" ]; then
  fetch https://codeload.github.com/Terraspace/UASM/legacy.tar.gz/77cb377e067a2078ed1dee9e15d24685771a7b98 \
    4dc8111a7b129da16746d858f101456672ca45b9cec12324adcb94df27779f91 "$work/uasm.tar.gz"
  fresh uasm
  fresh uasm.src
  tar xzf "$work/uasm.tar.gz" -C "$work/uasm.src" --strip-components 1
  (cd "$work/uasm.src" && make -f Makefile-Linux-Clang-64.mak CC=clang CFLAGS="-w -fwritable-strings") >"$work/uasm.log" 2>&1 ||
    { tail -20 "$work/uasm.log" >&2; exit 1; }
  # it wants to be told of the wider registers, and lacks one directive, which only marks where a function's end begins
  echo 'option evex:1' >"$UASM/evex.inc"
  sed 's/^\( *\)\.beginepilog/\1; .beginepilog/' "$XWIN/sdk/include/shared/macamd64.inc" >"$UASM/macamd64.inc"
  cp "$(find "$work/uasm.src" -type f -name uasm -perm +111 | head -1)" "$UASM/uasm"
  rm -rf "${work:?}/uasm.src" "${work:?}/uasm.tar.gz"
fi

flags="/clang:-ffile-prefix-map=$repo=/youmo /clang:-ffile-prefix-map=$HOME=/build"
# <name> <source> [flag]...
configure() {
  local name=$1 source=$2
  shift 2
  CFLAGS="$flags" CXXFLAGS="$flags ${more:-}" "$cmake" -G Ninja -S "$source" -B "$work/$name" \
    -DCMAKE_BUILD_TYPE=Release -DCMAKE_TOOLCHAIN_FILE="$win/tools/voice/windows.cmake" -DCMAKE_POLICY_VERSION_MINIMUM=3.5 \
    "$@" >"$work/$name.log" 2>&1 || { tail -30 "$work/$name.log" >&2; exit 1; }
}
# <name> <target>
compile() {
  nice "$cmake" --build "$work/$1" --target "$2" -j "$jobs" >"$work/$1.log" 2>&1 ||
    { grep -m5 -A8 error "$work/$1.log" >&2; exit 1; }
}

source=$work/onnxruntime-$version
if [ ! -d "$source" ]; then
  fetch "https://codeload.github.com/microsoft/onnxruntime/tar.gz/refs/tags/v$version" "$(pin sha256)" "$work/ort.tar.gz"
  fresh ort.part
  top=onnxruntime-$version
  tar xzf "$work/ort.tar.gz" -C "$work/ort.part" --strip-components 1 --exclude "$top/onnxruntime/test" \
    "$top/cmake" "$top/include" "$top/onnxruntime" "$top/orttraining" "$top/tools" "$top/VERSION_NUMBER" "$top/LICENSE"
  patch -s -p1 -d "$work/ort.part" <"$win/tools/voice/onnxruntime.patch"
  mv "$work/ort.part" "$source"
  rm "${work:?}/ort.tar.gz"
fi
fetch "$(pin flatbuffers)" "$(pin flatbuffers_sha256)" "$work/flatbuffers.whl"
mkdir -p "$work/ort"
PYTHONPATH=$work/flatbuffers.whl PYTHONDONTWRITEBYTECODE=1 "$python" "$source/tools/ci_build/reduce_op_kernels.py" \
  "$repo/harmony/ort/operators.config" --cmake_build_dir "$work/ort" >"$work/reduce.log" 2>&1 ||
  { tail -20 "$work/reduce.log" >&2; exit 1; }
# exceptions stay: without them a damaged model ends the process instead of failing to open
more="-I$win/tools/voice/no-etw" configure ort "$source/cmake" --compile-no-warning-as-error \
  -DFETCHCONTENT_TRY_FIND_PACKAGE_MODE=NEVER -DPython_EXECUTABLE="$python" -DPython3_EXECUTABLE="$python" \
  -Donnxruntime_BUILD_SHARED_LIB=OFF -Donnxruntime_BUILD_UNIT_TESTS=OFF -Donnxruntime_MINIMAL_BUILD=ON \
  -Donnxruntime_REDUCED_OPS_BUILD=ON -Donnxruntime_ENABLE_REDUCED_OPERATOR_TYPE_SUPPORT=ON \
  -Donnxruntime_DISABLE_ML_OPS=ON -Donnxruntime_DISABLE_EXCEPTIONS=OFF -Donnxruntime_DISABLE_RTTI=OFF \
  -Donnxruntime_GENERATE_TEST_REPORTS=OFF -Donnxruntime_USE_TELEMETRY=OFF
compile ort all
fresh lib
mkdir "$work/lib/include"
cp "$source"/include/onnxruntime/core/session/onnxruntime_*.h "$work/lib/include/"
find "$work/ort" -name '*.lib' | sort >"$work/ort.rsp"
"$LLVM/llvm-lib" /nologo "/out:$work/lib/onnxruntime.lib" "@$work/ort.rsp"

unix="-D_USE_MATH_DEFINES -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_CRT_NONSTDC_NO_DEPRECATE"
unix+=" /imsvc $win/tools/voice/unix"
more=$unix SHERPA_ONNXRUNTIME_INCLUDE_DIR=$work/lib/include SHERPA_ONNXRUNTIME_LIB_DIR=$work/lib \
  configure sherpa "$repo/lib/sherpa-onnx/src/main/cpp" -DBUILD_SHARED_LIBS=OFF \
  -Dlocation_onnxruntime_lib2="$work/lib/onnxruntime.lib" \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=ON -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF
compile sherpa sherpa-onnx-c-api

more=$unix configure funasr "$repo/lib/funasr/src/main/cpp"
compile funasr funasr-core

include=()
for name in crt/include sdk/include/ucrt sdk/include/um sdk/include/shared; do include+=(/imsvc "$XWIN/$name"); done
# shellcheck disable=SC2086
"$LLVM/clang-cl" --target=x86_64-pc-windows-msvc /nologo /std:c++17 /O2 /MT /EHsc $flags $unix "${include[@]}" \
  /imsvc "$work/lib/include" "-I$repo/lib/sherpa-onnx/src/main/cpp" "-I$repo/lib/funasr/src/main/cpp" \
  /c "/Fo$work/door.obj" -- "$repo/harmony/voice/door.cpp"
llama=$work/funasr/_deps/llama_cpp-build
"$LLVM/llvm-lib" /nologo "/out:$work/youmo_voice.lib" "$work/door.obj" "$work"/sherpa/lib/*.lib "$work/funasr/funasr-core.lib" \
  "$llama/src/llama.lib" "$llama"/ggml/src/*.lib "$work/lib/onnxruntime.lib"
# what is recognized is told to nobody: not to Windows' event tracing, and nothing in it reaches the network
"$LLVM/llvm-readobj" --symbols "$work/youmo_voice.lib" >"$work/symbols.txt" 2>/dev/null
if grep -E 'Name: __imp_(Event(Write|Register)|WinHttp|Internet(Open|Connect)|WSA|socket|connect|send)' "$work/symbols.txt" | sort -u; then
  echo "the library tells something, by the above" >&2
  exit 1
fi
rm "${work:?}/symbols.txt"
command ls -l "$work/youmo_voice.lib"
cp "$silero" "$work/silero_vad.ort"

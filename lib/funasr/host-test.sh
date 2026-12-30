#!/usr/bin/env bash
# The C++ unit tests of the runtime's own logic (loop cut, UTF-8, token caps and the context's budget, draft
# verification against a fake model, a tick's and a block's tokens around the call against a fake vocabulary, the weights
# read on several threads), on this machine, no model needed:
# googletest 1.13.0 and llama.cpp's headers and ggml (the archive the build pins), SHA-256 checked, compiled with the
# host's g++; then an encoder's weight on a CPU ggml has no layout for; then no-sve.cmake against its fixtures with the host's cmake (CMAKE=<path>, else PATH's, else the Android
# SDK's). Usage: lib/funasr/host-test.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
src=$here/src/main/cpp/funasr
work=$here/build/host-test
mkdir -p "$work"
cd "$work"

# url, SHA-256, directory[, members]: the archive checked and unpacked, the directory used only once unpacked whole
fetch() {
  local url=$1 sum=$2 dir=$3
  shift 3
  [ -f "$dir/.unpacked" ] && return
  rm -rf "$dir"
  curl -fsSL --retry 3 -o "$dir.tar.gz" "$url"
  echo "$sum  $dir.tar.gz" | shasum -a 256 -c -s
  tar xzf "$dir.tar.gz" ${@+"$@"}
  touch "$dir/.unpacked"
}

gtest=googletest-1.13.0
fetch https://github.com/google/googletest/archive/refs/tags/v1.13.0.tar.gz \
  ad7fdba11ea011c1d925b3289cf4af2c66a352e18d4c7264392fead75e919363 $gtest
[ -f libgtest.a ] || {
  g++ -std=c++17 -O1 -c -I $gtest/googletest/include -I $gtest/googletest $gtest/googletest/src/gtest-all.cc -o gtest-all.o
  g++ -std=c++17 -O1 -c -I $gtest/googletest/include $gtest/googletest/src/gtest_main.cc -o gtest_main.o
  ar rcs libgtest.a gtest-all.o gtest_main.o
}

# the commit and hash of src/main/cpp/cmake/llama-cpp.cmake
llama=llama.cpp-8086439a4cea94c71a5dfb8fe4ad1546aebd640f
[ -f $llama/ggml/CMakeLists.txt ] || rm -rf $llama  # of a run that took the headers alone
fetch https://github.com/ggml-org/llama.cpp/archive/8086439a4cea94c71a5dfb8fe4ad1546aebd640f.tar.gz \
  1984103666eb25bd45110a40cba22b9d4286116f26e51bbc76f6f41dc86bc7b5 $llama $llama/include $llama/ggml

g++ -std=c++17 -O1 -I "$src" -I $llama/include -I $llama/ggml/include -I $gtest/googletest/include \
  "$src/fa-test.cpp" "$src/fa-loop.cpp" "$src/fa-text.cpp" "$src/fa-draft.cpp" "$src/fa-load.cpp" "$src/fa-part.cpp" \
  libgtest.a -lpthread -o fa-test
./fa-test

cmake=${CMAKE:-$(command -v cmake || ls -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/cmake/*/bin/cmake 2>/dev/null | tail -1 || true)}
[ -n "$cmake" ] || { echo "host-test.sh: no cmake (CMAKE=<path>)" >&2; exit 1; }

# ggml for the plainest CPU of this kind: no Q8_0 layout, as on every x86 (Apple's compiler has dotprod by itself)
touch $llama/ggml/ggml.pc.in  # not in llama.cpp's archive, wanted where ggml is built alone
"$cmake" -S $llama/ggml -B ggml-plain -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DGGML_NATIVE=OFF -DGGML_CPU_ARM_ARCH=armv8-a \
  -DGGML_OPENMP=OFF -DGGML_METAL=OFF -DGGML_BLAS=OFF -DGGML_ACCELERATE=OFF -DGGML_BUILD_TESTS=OFF -DGGML_BUILD_EXAMPLES=OFF > ggml.log 2>&1 &&
  "$cmake" --build ggml-plain -j 4 --target ggml ggml-cpu ggml-base >> ggml.log 2>&1 || { tail -30 ggml.log >&2; exit 1; }
g++ -std=c++17 -O1 -I "$src" -I $llama/include -I $llama/ggml/include -I $gtest/googletest/include \
  "$src/fa-encoder-test.cpp" "$src/fa-encoder.cpp" "$src/fa-load.cpp" libgtest.a ggml-plain/src/libggml.a \
  ggml-plain/src/libggml-cpu.a ggml-plain/src/libggml-base.a -lpthread -ldl -o fa-encoder-test
./fa-encoder-test

# contract: llvm-objdump -d --no-show-raw-insn's line format, as the NDK's prints it (the fixtures copy it).
# no-sve.cmake's patterns: every SVE/SME form of the fixture caught on its own line, the NEON ones and calls passed, and
# a disassembly whose lines read otherwise refused rather than passed unchecked
nosve=$here/src/main/cpp/cmake/no-sve.cmake
fixtures=$here/src/test/no-sve
check() { "$cmake" -DLISTING="$1" -P "$nosve" > check.log 2>&1; }
check "$fixtures/clean.txt" || { cat check.log >&2; echo "no-sve: a clean listing refused" >&2; exit 1; }
n=0
while IFS= read -r line; do
  printf '%s\n' "$line" > one.txt
  if check one.txt; then echo "no-sve: not caught: $line" >&2; exit 1; fi
  n=$((n + 1))
done < <(grep -E $'^ *[0-9a-f]+: *\t' "$fixtures/sve.txt")
[ "$n" -ge 30 ] || { echo "no-sve: only $n fixture lines read" >&2; exit 1; }
tr '\t' ' ' < "$fixtures/sve.txt" > untabbed.txt
if check untabbed.txt || ! grep -q "no instruction line" check.log; then echo "no-sve: a listing without tabs passed" >&2; exit 1; fi
echo "no-sve: $n SVE/SME lines caught, the clean listing passed"

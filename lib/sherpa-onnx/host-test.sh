#!/usr/bin/env bash
# The C++ unit tests of what we changed in sherpa-onnx, run on this machine rather than a phone:
# googletest 1.13.0 (what upstream's cmake/googletest.cmake, deleted here, pinned) and simple-sentencepiece
# and utf8proc (as cmake/*.cmake pin them), SHA-256 checked and the few sources they need,
# compiled with the host's g++. Usage: lib/sherpa-onnx/host-test.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
src=$here/src/main/cpp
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

# utils.h includes its header, utils.cc calls its encoder
ssp=simple-sentencepiece-0.7
fetch https://github.com/pkufool/simple-sentencepiece/archive/refs/tags/v0.7.tar.gz \
  1748a822060a35baa9f6609f84efc8eb54dc0e74b9ece3d82367b7119fdc75af $ssp

# text-utils.cc's letters and cases
u8p=utf8proc-2.12.0
fetch https://github.com/JuliaStrings/utf8proc/archive/refs/tags/v2.12.0.tar.gz \
  f564011d38b2888d583d510b08e69ffa15aa117155db1b9b49ef1dfe1fa25111 $u8p
[ -f utf8proc.o ] || cc -O1 -DUTF8PROC_STATIC -c $u8p/utf8proc.c -o utf8proc.o

csrc=$src/sherpa-onnx/csrc
g++ -std=c++17 -O1 -I "$src" -I $gtest/googletest/include \
  "$csrc/context-graph-test.cc" "$csrc/context-graph.cc" "$csrc/log.cc" \
  libgtest.a -lpthread -o context-graph-test
./context-graph-test --gtest_filter='-ContextGraph.Benchmark'

g++ -std=c++17 -O1 -DUTF8PROC_STATIC -I "$src" -I $u8p -I $ssp -I $gtest/googletest/include \
  "$csrc/utils-test.cc" "$csrc/utils.cc" "$csrc/symbol-table.cc" "$csrc/text-utils.cc" \
  "$csrc/bbpe.cc" "$csrc/base64-decode.cc" "$csrc/file-utils.cc" "$csrc/log.cc" \
  $ssp/ssentencepiece/csrc/ssentencepiece.cc utf8proc.o libgtest.a -lpthread -o utils-test
./utils-test

g++ -std=c++17 -O1 -DUTF8PROC_STATIC -I "$src" -I $u8p -I $ssp -I $gtest/googletest/include \
  "$csrc/blocked-phrases-test.cc" "$csrc/utils.cc" "$csrc/symbol-table.cc" "$csrc/text-utils.cc" \
  "$csrc/bbpe.cc" "$csrc/base64-decode.cc" "$csrc/file-utils.cc" "$csrc/log.cc" \
  $ssp/ssentencepiece/csrc/ssentencepiece.cc utf8proc.o libgtest.a -lpthread -o blocked-phrases-test
./blocked-phrases-test

g++ -std=c++17 -O1 -DUTF8PROC_STATIC -I "$src" -I $u8p -I $gtest/googletest/include \
  "$csrc/text-utils-test.cc" "$csrc/text-utils.cc" "$csrc/log.cc" utf8proc.o libgtest.a -lpthread -o text-utils-test
./text-utils-test

g++ -std=c++17 -O1 -I "$src" -I $gtest/googletest/include \
  "$csrc/mapped-file-test.cc" "$csrc/mapped-file.cc" libgtest.a -lpthread -o mapped-file-test
./mapped-file-test

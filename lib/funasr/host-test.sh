#!/usr/bin/env bash
# The C++ unit tests of the runtime's own logic (loop cut, UTF-8, token caps, draft verification against a fake
# model, the weights read on several threads), on this machine, no model needed: googletest 1.13.0 and llama.cpp's
# headers (the archive the build pins), SHA-256 checked, compiled with the host's g++. Usage: lib/funasr/host-test.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
src=$here/src/main/cpp/funasr
work=$here/build/host-test
mkdir -p "$work"
cd "$work"

gtest=googletest-1.13.0
if [ ! -d $gtest ]; then
  curl -sSL -o $gtest.tar.gz https://github.com/google/googletest/archive/refs/tags/v1.13.0.tar.gz
  echo "ad7fdba11ea011c1d925b3289cf4af2c66a352e18d4c7264392fead75e919363  $gtest.tar.gz" | shasum -a 256 -c -s
  tar xzf $gtest.tar.gz
fi
[ -f libgtest.a ] || {
  g++ -std=c++17 -O1 -c -I $gtest/googletest/include -I $gtest/googletest $gtest/googletest/src/gtest-all.cc -o gtest-all.o
  g++ -std=c++17 -O1 -c -I $gtest/googletest/include $gtest/googletest/src/gtest_main.cc -o gtest_main.o
  ar rcs libgtest.a gtest-all.o gtest_main.o
}

# the commit and hash of src/main/cpp/cmake/llama-cpp.cmake
llama=llama.cpp-8086439a4cea94c71a5dfb8fe4ad1546aebd640f
if [ ! -d $llama ]; then
  curl -sSL -o $llama.tar.gz https://github.com/ggml-org/llama.cpp/archive/8086439a4cea94c71a5dfb8fe4ad1546aebd640f.tar.gz
  echo "1984103666eb25bd45110a40cba22b9d4286116f26e51bbc76f6f41dc86bc7b5  $llama.tar.gz" | shasum -a 256 -c -s
  tar xzf $llama.tar.gz $llama/include $llama/ggml/include
fi

g++ -std=c++17 -O1 -I "$src" -I $llama/include -I $llama/ggml/include -I $gtest/googletest/include \
  "$src/fa-test.cpp" "$src/fa-loop.cpp" "$src/fa-text.cpp" "$src/fa-draft.cpp" "$src/fa-load.cpp" \
  libgtest.a -lpthread -o fa-test
./fa-test

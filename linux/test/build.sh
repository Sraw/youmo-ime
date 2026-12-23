#!/usr/bin/env bash
# Inside a container, linux/ in the current directory: the addon with the stand-in's engine, installed where this
# system's fcitx5 looks. With an archive: that build instead, compiled elsewhere.
set -euo pipefail
if [ $# = 1 ]; then
  mkdir -p /tmp/built && tar -C /tmp/built -xf "$1"
else
  cmake -S addon -B /tmp/build -DYOUMO_STAND_IN=ON -DCMAKE_BUILD_TYPE=RelWithDebInfo >/tmp/cmake.log || { cat /tmp/cmake.log; exit 1; }
  cmake --build /tmp/build -j4 >/tmp/make.log 2>&1 || { cat /tmp/make.log; exit 1; }
  grep -i warning /tmp/make.log || true
  mkdir -p /tmp/built && cp -r addon/data /tmp/build/youmo.so /tmp/build/youmo-echo /tmp/built
fi
beside=$(find /usr/lib* -path '*fcitx5/*' -name 'libdbus.so' -o -path '*fcitx5/*' -name 'dbus.so' | head -1)
cp /tmp/built/youmo.so "$(dirname "$beside")/"
cp /tmp/built/youmo-echo /usr/bin/
mkdir -p /usr/share/fcitx5/inputmethod
cp /tmp/built/data/addon.conf /usr/share/fcitx5/addon/youmo.conf
cp /tmp/built/data/inputmethod.conf /usr/share/fcitx5/inputmethod/youmo.conf

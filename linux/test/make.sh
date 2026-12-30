#!/usr/bin/env bash
# Inside the deb12 container, by compile.sh: the checkout this is in compiled into <folder>/built.tar.
set -euo pipefail
out=$1
work=$(cd "$(dirname "$0")/../.." && pwd)
export CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target/cargo CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never
"$work/linux/test/webkit.sh" dev
cd "$work/linux"
if [ -n "${CHECK:-}" ]; then
  cargo clippy -q --locked --all-targets --all-features -- -D warnings
  cargo test -q --locked --all-features >/tmp/tests.log 2>&1 || { tail -40 /tmp/tests.log; exit 1; }
  grep -E '^test result' /tmp/tests.log
fi
# with the log the tests read the times from
cargo build -q --locked --release -p youmo-door -p youmo-engine-linux --features youmo-engine-linux/log
cargo build -q --locked --release -p youmo-door --example direct
cargo build -q --locked --release -p youmo-settings-linux --bin youmo-settings --example ask
# what a backup has in it, line by line
cargo build -q --locked --release --manifest-path ../lib/engine-rs/Cargo.toml -p youmo-backup
made=$CARGO_TARGET_DIR/release
cmake -S addon -B /tmp/build -DYOUMO_DOOR="$made/libyoumo_door.a" -DCMAKE_BUILD_TYPE=RelWithDebInfo >/tmp/cmake.log ||
  { cat /tmp/cmake.log; exit 1; }
cmake --build /tmp/build -j4 >/tmp/make.log 2>&1 || { cat /tmp/make.log; exit 1; }
grep -i warning /tmp/make.log || true
tree=/tmp/tree
install -D "$made/youmo-engine" -t $tree/usr/libexec/youmo
install -D "$made/youmo-settings" -t $tree/usr/bin
install -D "$made/examples/direct" "$made/examples/ask" "$made/youmo-backup" -t $tree/tests
install -Dm644 engine/data/*.Engine.service -t $tree/usr/share/dbus-1/services
install -Dm644 engine/data/youmo-engine.service -t $tree/usr/lib/systemd/user
install -Dm644 "$work"/share/* -t $tree/usr/share/youmo
install -Dm644 addon/data/addon.conf $tree/usr/share/fcitx5/addon/youmo.conf
install -Dm644 addon/data/inputmethod.conf $tree/usr/share/fcitx5/inputmethod/youmo.conf
install -Dm644 addon/data/icons/*.svg -t $tree/usr/share/icons/hicolor/scalable/apps
install -Dm644 /tmp/build/youmo.so -t $tree/addon
strip --strip-debug $tree/addon/youmo.so
for f in $tree/usr/libexec/youmo/youmo-engine $tree/usr/bin/youmo-settings $tree/addon/youmo.so; do
  echo "$(basename $f): $(stat -c %s $f) bytes, needs $(objdump -T $f | grep -oE '(GLIBC|GLIBCXX|CXXABI)_[0-9.]+' | sort -Vu |
    awk -F_ '{v[$1] = $2} END {for (n in v) printf "%s %s ", n, v[n]}')"
done
tar -C $tree -cf "$out/built.tar" .

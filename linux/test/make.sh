#!/usr/bin/env bash
# Inside the deb12 container, by compile.sh: the checkout this is in compiled into <folder>/built.tar.
# PACKAGES=1: the packages too, in <folder>/packages, and later ones for the tests.
set -euo pipefail
out=$1
work=$(cd "$(dirname "$0")/../.." && pwd)
export CARGO_HOME=/cache/cargo CARGO_TARGET_DIR=/cache/target/cargo CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_TERM_COLOR=never
[ -z "${PACKAGES:-}" ] || rm -rf "$CARGO_TARGET_DIR"
"$work/linux/test/webkit.sh" dev
cd "$work/linux"
if [ -n "${CHECK:-}" ]; then
  cargo clippy -q --locked --all-targets --all-features -- -D warnings
  cargo test -q --locked --all-features >/tmp/tests.log 2>&1 || { tail -40 /tmp/tests.log; exit 1; }
  grep -E '^test result' /tmp/tests.log
  # gigabytes, and nothing below is made of it
  rm -rf "$CARGO_TARGET_DIR/debug"
fi
made=$CARGO_TARGET_DIR/release

# <the linux folder compiled> <where its packages' files go> [<cargo's further words>]
programs() {
  cd "$1"
  cargo build -q --locked --release -p youmo-door -p youmo-engine-linux -p youmo-ibus "${@:3}"
  cargo build -q --locked --release -p youmo-settings-linux --bin youmo-settings --example ask
  cmake -S addon -B "/tmp/build$1" -DYOUMO_DOOR="$made/libyoumo_door.a" -DCMAKE_BUILD_TYPE=RelWithDebInfo >/tmp/cmake.log ||
    { cat /tmp/cmake.log; exit 1; }
  cmake --build "/tmp/build$1" -j2 >/tmp/make.log 2>&1 || { cat /tmp/make.log; exit 1; }
  grep -i warning /tmp/make.log || true
  packaging/lay.sh "$made" "/tmp/build$1/youmo.so" "$work/share" "$2"
}

# with the log the tests read the times from
log=(--features youmo-engine-linux/log)
programs "$work/linux" /tmp/laid "${log[@]}"
cargo build -q --locked --release -p youmo-door --example direct
# what a backup has in it, line by line
cargo build -q --locked --release --manifest-path ../lib/engine-rs/Cargo.toml -p youmo-backup
tree=/tmp/tree
mkdir $tree
cp -a /tmp/laid/youmo-ime/. /tmp/laid/youmo-ime-fcitx5/. /tmp/laid/youmo-ime-ibus/. $tree
install -D "$made/examples/direct" "$made/examples/ask" "$made/youmo-backup" -t $tree/tests
for f in $tree/usr/libexec/youmo/youmo-engine $tree/usr/libexec/youmo/ibus-engine-youmo $tree/usr/bin/youmo-settings $tree/addon/youmo.so; do
  needs=$(objdump -T $f | grep -oE '(GLIBC|GLIBCXX|CXXABI)_[0-9.]+' | sort -Vu |
    awk -F_ '{v[$1] = $2} END {for (n in v) printf "%s %s ", n, v[n]}')
  echo "$(basename $f): $(stat -c %s $f) bytes, needs $needs"
  oldest=$(grep -oE 'GLIBC [0-9.]+' <<<"$needs" | cut -d' ' -f2)
  [ "$(printf '%s\n' "$oldest" 2.36 | sort -V | tail -1)" = 2.36 ] || { echo "$f needs a newer glibc than 2.36"; exit 1; }
done
tar -C $tree -cf "$out/built.tar" .
[ -n "${PACKAGES:-}" ] || exit 0

# <what was laid> <version> <folder>
packages() {
  mkdir -p "$3"
  echo "$2" >"$3/version"
  tar --owner 0 --group 0 -C "$1" -cf "$3/laid.tar" .
  "$work/linux/packaging/deb.sh" "$1" "$2" "$3"
}

version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$work/linux/Cargo.toml" | head -1)
later() { case $version in *-*) echo "$version.$1" ;; *) echo "${version%.*}.$1" ;; esac; }
# a log is a test version's
case $version in *-test*) ;; *) log=() && programs "$work/linux" /tmp/laid ;; esac
packages /tmp/laid "$version" "$out/packages/first"
# for the tests: the same programs as another version, and a version whose engine and addon speak anew
packages /tmp/laid "$(later 50)" "$out/packages/again"
next=/work/next
rm -rf $next
mkdir $next
tar -C "$work" --exclude ./share -cf - . | tar -C $next -xmf -
proto=$next/lib/engine-rs/wire/src/lib.rs
now=$(sed -n 's/^pub const PROTO: u16 = \([0-9]*\);/\1/p' $proto)
sed -i "s/^pub const PROTO: u16 = $now;/pub const PROTO: u16 = $((now + 1));/" $proto
# and hears no older one, as an engine else does
sed -i -E "s/^((pub )?const OLDEST: u16) = [0-9]+;/\1 = $((now + 1));/" $proto
[ "$(grep -cE "^(pub )?const (PROTO|OLDEST): u16 = $((now + 1));" $proto)" = 2 ]
# Windows' too, whose crate the settings have: of the same version, it is changed in the lock file with the others
sed -i "s/^version = \"$version\"/version = \"$(later 99)\"/" $next/linux/Cargo.toml $next/win/Cargo.toml
# ours alone: another's crate may be of the same version
sed -i "/^name = \"youmo-/{n;s/^version = \"$version\"/version = \"$(later 99)\"/}" $next/linux/Cargo.lock
# by which the settings and the engine know each other
scene=$next/lib/engine-rs/scene/src/lib.rs
sed -i 's/^\(pub const APP_VERSION: &str = "[0-9]*\.[0-9]*\)\.[0-9]*";/\1.99";/' $scene
grep -q '^pub const APP_VERSION: &str = ".*\.99";' $scene
programs $next/linux /tmp/laid-next ${log[@]+"${log[@]}"}
packages /tmp/laid-next "$(later 99)" "$out/packages/next"
cp "$made/examples/ask" "$out/packages/next/"

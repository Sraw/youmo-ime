#!/usr/bin/env bash
# What compile.sh made installed in a container, and a command run in this directory there, with no network but for NET=bridge.
#   in-box.sh <image> <seconds> <results' directory> <command>
# BUILT: the archive (default <results>/built.tar). EXTRA=<directory>: sent along, as linux/extra/<its name>. What the
# command puts into /out comes back too.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1 seconds=$2 out=$3
shift 3
mkdir -p "$out"
send=$(mktemp -d)
trap 'rm -rf "$send"' EXIT
mkdir "$send/linux"
cp -R "$here" "$send/linux/test"
cp "$here/../../lib/engine-rs/parity/keys/hardware-keys-in.txt" "$send/linux/test/"
cp "$here/../../lib/engine-rs/backup/tests/from-0.8.0.zip" "$send/linux/test/backup-0.8.0.zip"
cp "${BUILT:-$out/built.tar}" "$send/linux/built.tar"
[ -n "${EXTRA:-}" ] && mkdir "$send/linux/extra" && cp -R "$EXTRA" "$send/linux/extra/"
command=$(printf '%q ' "$@")
COPYFILE_DISABLE=1 tar --no-xattrs -C "$send" -cf - linux | CACHE=ro "$here/box.sh" run "$image" "$seconds" bash -c "
  command -v tar >/dev/null || { dnf install -y tar || zypper --non-interactive install tar; } </dev/null >/dev/null 2>&1
  mkdir -p /out && tar -xf - && cd linux && {
    test/install.sh built.tar && cd test && $command; echo \"exit \$?\"; } >/out/said 2>&1
  tar -C /out -cf - ." | tar -C "$out" -xf -
grep -v "^dbus-daemon" "$out/said"
# a desktop's helpers may complain after it that the bus is gone
[ "$(grep -xE 'exit [0-9]+' "$out/said" | tail -1)" = "exit 0" ]

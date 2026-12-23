#!/usr/bin/env bash
# This directory sent into a container, the addon installed there, and a command run beside it.
#   in-box.sh <image> <seconds> <results' directory> <command>
# BUILT=<archive>: that build of the addon instead of the container's own compiler; one is left in the results as
# built.tar. EXTRA=<directory>: sent along, as linux/extra/<its name>. What the command puts into /out comes back too.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1 seconds=$2 out=$3
shift 3
mkdir -p "$out"
send=$(mktemp -d)
trap 'rm -rf "$send"' EXIT
cp -R "$here/.." "$send/linux"
[ -n "${BUILT:-}" ] && cp "$BUILT" "$send/linux/built.tar"
[ -n "${EXTRA:-}" ] && mkdir "$send/linux/extra" && cp -R "$EXTRA" "$send/linux/extra/"
command=$(printf '%q ' "$@")
COPYFILE_DISABLE=1 tar --no-xattrs -C "$send" -cf - linux | "$here/box.sh" run "$image" "$seconds" bash -c "
  mkdir -p /out && tar -xf - && cd linux && {
    test/build.sh \$([ -f built.tar ] && echo built.tar) && cd test && $command; echo \"exit \$?\"; } >/out/said 2>&1
  tar -C /tmp/built -cf /out/built.tar . ; tar -C /out -cf - ." | tar -C "$out" -xf -
cat "$out/said"
tail -1 "$out/said" | grep -qx 'exit 0'

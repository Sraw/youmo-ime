#!/usr/bin/env bash
# In place of ../box.sh for ../compile.sh (BOX=): a command run in the Debian 12 that guest.sh made in the machine, so that
# what is compiled there for arm64 runs on every system the packages are for.
#   box.sh run deb12 <seconds> <command>     standard input is the command's
set -euo pipefail
[ "$1 $2" = "run deb12" ] || { echo "run deb12, and no other" >&2; exit 2; }
seconds=$3
shift 3
command=$(printf '%q ' "$@")
root=/srv/deb12
# as new each time, but for what cargo fetched and made
"$(dirname "$0")/vm.sh" ssh "sudo rm -rf $root/work $root/out $root/tmp && sudo mkdir -m 1777 $root/tmp &&
  sudo timeout -k 5 $seconds chroot $root /usr/bin/env -i HOME=/root RUSTUP_HOME=/opt/rustup \
    PATH=/opt/cargo/bin:/usr/sbin:/usr/bin:/sbin:/bin $command"

#!/usr/bin/env bash
# All of it for one system of systems/, from no machine to the pictures of cases.py: the packages for arm64, made by the
# first machine there is and kept for the others, then the desktops, then the cases. The machine stays, for what is looked at
# again; vm.sh down and vm.sh delete end it, before which there is no other.
#   all.sh <system> <text pack> <results> [<what cases.py is told>…]     <results>/<system> is this one's
# IMAGES: vm.sh fetch's folder. ENGINE_DATA as for ../compile.sh. PYTHON: one with Pillow. FROM=compile, desktops or cases:
# from there on. UNTIL=compile: no further, for the tests of ../../README.md in its containers.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
system=$1 pack=$2 results=$3
out=$results/$system made=$results/made
mkdir -p "$out" "$made"
shift 3
# shellcheck source=/dev/null disable=SC2154
. "$here/systems/$system.sh"
# shellcheck disable=SC2154
[ $# -gt 0 ] || set -- first "${sessions[@]}"
vm=$here/vm.sh from=${FROM:-create}
inside() { cat "$here/systems/$system.sh" "$here/guest.sh" | "$vm" ssh "sudo bash -s $*"; }
send() { COPYFILE_DISABLE=1 tar --no-xattrs -C "$1" -cf - "${@:2}" | "$vm" ssh 'mkdir -p work && tar -C work -xf -'; }

if [ "$from" = create ]; then
  "$vm" create "$system"
  "$vm" up
  [ ! -f "${YOUMO_VM:-$HOME/.cache/youmo-linux-vm}/installer" ] || exit 0
  # shellcheck disable=SC2154
  if [ -n "${files:-}" ]; then
    of=$(basename "$files")
    for x in "" .sig; do "$vm" ssh "cat >$of$x" <"$IMAGES/$of$x"; done
    # it is gone before it can say so
    inside to-arch "/home/test/$of" || true
    sleep 20
    "$vm" up
    "$vm" ssh 'grep -q "^ID=archarm" /etc/os-release'
  fi
  from=compile
fi
if [ "$from" = compile ]; then
  # there last of all it makes
  if [ ! -f "$made/compiled" ]; then
    "$vm" containers
    if ! "$vm" ssh 'docker image inspect youmo-linux:archarm' >/dev/null 2>&1; then
      # shellcheck source=/dev/null
      of=$(. "$here/systems/arch.sh" && basename "$files")
      for x in "" .sig; do "$vm" ssh "cat >$of$x" <"$IMAGES/$of$x"; done
      inside arch-files "/home/test/$of"
    fi
    export YOUMO_LINUX_HOST=vm
    for image in deb12 fedora44 arch; do
      "$here/../box.sh" build $image
      "$here/../../packaging/packages.sh" fetch $image
    done
    PACK=$pack "$here/../../packaging/packages.sh" build "$made"
    touch "$made/compiled"
  fi
  from=desktops
fi
[ "${UNTIL:-}" != compile ] || exit 0
if [ "$from" = desktops ]; then
  # their room is wanted
  inside containers-away
  inside desktops
  # the tests' tools alone: the packages are put in by the cases
  "$vm" ssh 'sudo tar --no-same-owner -C / -xf - ./tests' <"$made/built.tar"
  "$vm" ssh 'mkdir -p Downloads && cat >Downloads/text.youmopack' <"$pack"
  "$vm" down
  "$vm" up
fi
# they may have been made anew since
"$vm" ssh 'rm -rf work/packages Downloads/*.deb Downloads/*.rpm Downloads/*.pkg.*'
send "$made" packages
"$vm" ssh 'mkdir -p Downloads && cp work/packages/first/*.* Downloads/ && rm -f Downloads/*.tar'
send "$here" inside.py windows.py guest.sh
# shellcheck disable=SC2154
ROW=$row "${PYTHON:-python3}" "$here/cases.py" "$out" "$@"

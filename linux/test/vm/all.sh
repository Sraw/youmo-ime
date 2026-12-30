#!/usr/bin/env bash
# All of it, from no machine to the cases' pictures: packages for arm64 made in the machine's Debian 12, then the desktops,
# then cases.py. The machine stays, for what is looked at again; vm.sh down and vm.sh delete end it.
#   all.sh <Ubuntu's cloud image, arm64> <text pack> <results> [<what cases.py is told>…]    Plasma only if it is told of it
# ENGINE_DATA as for ../compile.sh. PYTHON: one with Pillow. FROM=compile, desktops or cases: from there on. MADE=<results
# of another machine>: the packages made there, and nothing compiled.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
image=$1 pack=$2
mkdir -p "$3"
out=$(cd "$3" && pwd)
shift 3
[ $# -gt 0 ] || set -- first gnome plasma plasmax11
vm=$here/vm.sh from=${FROM:-create}
inside() { "$vm" ssh "sudo bash -s $*" <"$here/guest.sh"; }

made=${MADE:-$out}

if [ "$from" = create ]; then
  "$vm" create "$image"
  "$vm" up
  from=desktops
  if [ -z "${MADE:-}" ]; then
    inside compiler "$(sed -n 's/^channel = "\(.*\)"/\1/p' "$here/../../rust-toolchain.toml")"
    from=compile
  fi
fi
if [ "$from" = compile ]; then
  BOX=$here/box.sh PACKAGES=1 "$here/../compile.sh" "$out"
  from=desktops
fi
if [ "$from" = desktops ]; then
  # its room is wanted
  inside compiler-away
  case " $* " in *" plasma"*) inside desktops plasma ;; *) inside desktops ;; esac
  COPYFILE_DISABLE=1 tar --no-xattrs -C "$made" --exclude '*.tar' -cf - packages | "$vm" ssh 'tar -xf - && mkdir -p Downloads &&
    cp packages/first/*.deb Downloads/'
  "$vm" ssh 'cat >Downloads/text.youmopack' <"$pack"
  # the tests' tools alone: the packages are put in by the cases
  "$vm" ssh 'sudo tar --no-same-owner -C / -xf - ./tests' <"$made/built.tar"
  "$vm" down
  "$vm" up
fi
COPYFILE_DISABLE=1 tar --no-xattrs -C "$here" -cf - inside.py windows.py | "$vm" ssh 'mkdir -p vm && tar -C vm -xf -'
"${PYTHON:-python3}" "$here/cases.py" "$out/pictures" "$@"

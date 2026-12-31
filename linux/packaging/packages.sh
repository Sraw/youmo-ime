#!/usr/bin/env bash
# The packages, from this checkout, in containers (../README.md): what is to be given out is in <results>/packages/first.
#   packages.sh build <results>             Debian's, Fedora's and Arch's, and SHA256SUMS; ENGINE_DATA as for compile.sh
#   packages.sh compile <results>           of it the programs and Debian's
#   packages.sh others <results> [<image>…] of it Fedora's and Arch's, of what compile left there; Fedora's may be for
#                                           another processor than this one's
#   packages.sh check <results> [<image>…]  put in, typed with, changed for later ones and taken out (test/packages.py)
#   packages.sh told <results> [<system>…]  put in by the commands of docs/linux.md, over the network, where no fcitx5 is: in the vm alone
#   packages.sh fetch [<image>…]            once: what each system lacks for that; in the vm alone
# default: every image; told: systems as they are given out, one of each family and those near them.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
test=$here/../test
what=$1
shift
results=
[ "$what" = fetch ] || { results=$(mkdir -p "$1" && cd "$1" && pwd) && shift; }
images=("$@")
if [ $# -eq 0 ]; then
  images=(deb12 debian13 ubuntu2404 ubuntu2604 deepin25 fedora44 arch)
  # deepin has no image for arm64
  [ "${YOUMO_LINUX_HOST:-}" != vm ] || images=(deb12 debian13 ubuntu2404 ubuntu2604 ibus fedora44 arch)
  # Manjaro's for arm64 stands where it was two years ago: the settings' window stays away there
  [ "$what" != told ] || images=(debian:12 debian:13 ubuntu:24.04 ubuntu:26.04 fedora:44 fedora:45 youmo-linux:archarm
    opensuse/tumbleweed:latest)
  [ "$what" != others ] || images=(fedora44 arch)
fi
send=$(mktemp -d)
trap 'rm -rf "$send"' EXIT

# <image> <what of each version> <seconds> <where to> <command>: with those files, in linux/extra/packages
inside() {
  local image=$1 seconds=$3 to=$4 of
  rm -rf "$send/packages"
  for of in first again next; do
    mkdir -p "$send/packages/$of"
    # shellcheck disable=SC2086
    (cd "$results/packages/$of" && cp $2 "$send/packages/$of/")
  done
  cp "$here"/others.sh "$here"/youmo.spec "$here"/PKGBUILD.in "$here/../../docs/linux.md" "$send/packages/"
  cp "$results/packages/next/ask" "$send/packages/next/"
  BUILT=$results/built.tar EXTRA=$send/packages "$test/in-box.sh" "$image" "$seconds" "$to" "${@:5}"
}

case $what in
  fetch)
    for image in "${images[@]}"; do
      [ "$image" = deb12 ] || CACHE=rw "$test/box.sh" run "$image" 900 bash -s fetch <"$test/webkit.sh"
    done
    ;;
  build)
    "$0" compile "$results"
    "$0" others "$results"
    ;;
  compile)
    rm -rf "$results/packages"
    PACKAGES=1 "$test/compile.sh" "$results"
    ;;
  others)
    for image in "${images[@]}"; do
      inside "$image" "version laid.tar *.deb" 900 "$results/$image" \
        bash -c './webkit.sh run && ../extra/packages/others.sh ../extra/packages'
      cp -R "$results/$image/packages/." "$results/packages/"
    done
    cd "$results/packages/first"
    shopt -s nullglob
    shasum -a 256 *.deb *.rpm *.pkg.tar.* | tee SHA256SUMS
    ;;
  check | told)
    bad=0
    command=(dbus-run-session -- python3 packages.py)
    [ "$what" = check ] || { command=(./told.sh) && export ONLINE=1; }
    for image in "${images[@]}"; do
      case $image in *fedora* | opensuse*) kind='*.rpm' ;; *arch* | manjaro*) kind='*.pkg.tar.*' ;; *) kind='*.deb' ;; esac
      echo "== $image"
      name=$(basename "${image%:latest}")
      inside "$image" "$kind" 1800 "$results/$what-${name/:/-}" "${command[@]}" || { bad=1 && echo "$image: FAILED"; }
      [ "$what" = told ] || continue
      inside "$image" "$kind" 1800 "$results/$what-ibus-${name/:/-}" ./told.sh ibus || { bad=1 && echo "$image with IBus: FAILED"; }
    done
    exit $bad
    ;;
  *) echo "fetch, build, check or told" >&2; exit 2 ;;
esac

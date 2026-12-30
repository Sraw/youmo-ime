#!/usr/bin/env bash
# Inside a container: WebKitGTK, which no image has. The packages stay in the volume of what cargo makes, each system's
# apart.
#   webkit.sh dev     deb12: to compile with, fetched where they are not there yet
#   webkit.sh fetch   to run with, on another system: CACHE=rw ./box.sh run arch 900 bash -s fetch <webkit.sh
#   webkit.sh run     to run with, no network
# Fedora and Arch have with it what their packages are made by.
set -euo pipefail
. /etc/os-release
case $ID in
  debian) kept=/cache/target/debs ;;
  *) kept=/cache/target/webkit-$ID${VERSION_ID:-} ;;
esac
on=(-y --no-install-recommends -o "Dir::Cache::archives=$kept")
export DEBIAN_FRONTEND=noninteractive

quiet() {
  "$@" >/tmp/webkit.log 2>&1 </dev/null || { tail -20 /tmp/webkit.log; exit 1; }
}

debs() {
  mkdir -p "$kept/partial" "$kept/lists"
  quiet apt-get -qq update
  quiet apt-get -qq install "${on[@]}" "$@"
  cp -r /var/lib/apt/lists/. "$kept/lists/"
}

case $1-$ID in
  dev-debian) debs libwebkit2gtk-4.1-dev ;;
  fetch-arch)
    # what goes with the image's own packages: those of the day it was made
    day=$(grep -oE '^\[[0-9]{4}-[0-9]{2}-[0-9]{2}' /var/log/pacman.log | tail -1 | tr -d '[' | tr - /)
    echo "Server = https://archive.archlinux.org/repos/$day/\$repo/os/\$arch" >/etc/pacman.d/mirrorlist
    mkdir -p "$kept"
    quiet pacman -Syw --noconfirm --cachedir "$kept" webkit2gtk-4.1 fakeroot
    ;;
  fetch-fedora)
    mkdir -p "$kept"
    quiet dnf install -y --setopt=install_weak_deps=False --downloadonly --destdir "$kept" webkit2gtk4.1 rpm-build
    ;;
  fetch-*) debs -d libwebkit2gtk-4.1-0 ;;
  run-arch) quiet pacman -U --noconfirm --needed "$kept"/*.pkg.tar.zst ;;
  run-fedora) quiet dnf install -y --setopt=install_weak_deps=False --disablerepo='*' "$kept"/*.rpm ;;
  run-*)
    quiet apt-get -qq install "${on[@]}" --no-download -o "Dir::State::lists=$kept/lists" -o Debug::NoLocking=1 \
      libwebkit2gtk-4.1-0
    ;;
  *) echo "dev, fetch or run" >&2; exit 2 ;;
esac

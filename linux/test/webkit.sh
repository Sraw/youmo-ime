#!/usr/bin/env bash
# Inside a container: WebKitGTK, which no image has, and a screen with keys where it lacks that. The packages stay in the volume of what cargo makes, each system's
# apart.
#   webkit.sh dev     deb12: to compile with, fetched where they are not there yet
#   webkit.sh fetch   to run with, on another system: CACHE=rw ./box.sh run arch 900 bash -s fetch <webkit.sh
#   webkit.sh sources, needs, keep    the same with no network, by ../packaging/fetch.py: where the system has its
#                     packages from; which of them it lacks, by the indexes at the standard input; and those kept
#   webkit.sh run     to run with, no network
# Fedora and Arch have with it what their packages are made by.
set -euo pipefail
. /etc/os-release
case $ID${VERSION_ID:-} in
  debian12) kept=/cache/target/debs ;;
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

# not what the image has: a later one is not in the volume
lacks=(libwebkit2gtk-4.1-0)
command -v Xvfb >/dev/null || lacks+=(xvfb)
command -v xdotool >/dev/null || lacks+=(xdotool)

sent() {
  mkdir -p /tmp/sent
  tar --no-same-owner -C /tmp/sent -xf -
}

fedoras=(webkit2gtk4.1 xorg-x11-server-Xvfb xdotool rpm-build)

case $1-$ID in
  sources-*)
    cat /etc/os-release
    for of in /etc/apt/sources.list /etc/apt/sources.list.d/*.sources /etc/apt/sources.list.d/*.list; do
      [ ! -f "$of" ] || { echo && cat "$of"; }
    done
    ;;
  needs-fedora)
    sent
    mkdir /tmp/repos
    cp /tmp/sent/sources /tmp/repos/sent.repo
    dnf -q --setopt=reposdir=/tmp/repos --setopt=install_weak_deps=False download --resolve --url "${fedoras[@]}" |
      grep '^file:' | sort -u | while read -r of; do
        sum=$(dnf -q --setopt=reposdir=/tmp/repos repoquery --queryformat '%{pkgid}\n' "$(basename "$of" .rpm)" | head -1)
        echo "NEEDS $of $(basename "$of") $sum"
      done
    ;;
  needs-*)
    sent
    here=(-o Dir::Etc::sourcelist=/tmp/sent/sources -o Dir::Etc::sourceparts=/dev/null -o APT::Sandbox::User=root)
    quiet apt-get "${here[@]}" update
    apt-get "${here[@]}" install -qq -y --no-install-recommends --print-uris -o Dir::Cache::archives=/tmp "${lacks[@]}" |
      sed -n "s/^'\([^']*\)' \([^ ]*\) [0-9]* SHA256:\([0-9a-f]*\)$/NEEDS \1 \2 \3/p"
    ;;
  keep-*)
    [ "$ID" = fedora ] || kept+=/whole
    rm -rf "$kept"
    mkdir -p "$kept"
    tar --no-same-owner -C "$kept" -xf -
    ;;
  dev-debian) debs libwebkit2gtk-4.1-dev ;;
  fetch-arch)
    # what goes with the image's own packages: those of the day it was made
    day=$(grep -oE '^\[[0-9]{4}-[0-9]{2}-[0-9]{2}' /var/log/pacman.log | tail -1 | tr -d '[' | tr - /)
    echo "Server = https://archive.archlinux.org/repos/$day/\$repo/os/\$arch" >/etc/pacman.d/mirrorlist
    mkdir -p "$kept"
    quiet pacman -Syw --noconfirm --cachedir "$kept" webkit2gtk-4.1 xorg-server-xvfb xdotool fakeroot
    ;;
  fetch-archarm)
    # it keeps no earlier days: right after its image is built
    mkdir -p "$kept"
    quiet pacman -Syw --noconfirm --cachedir "$kept" webkit2gtk-4.1 xorg-server-xvfb xdotool
    ;;
  fetch-fedora)
    mkdir -p "$kept"
    # two versions of one do not go in together
    rm -f "$kept"/*.rpm
    quiet dnf install -y --setopt=install_weak_deps=False --downloadonly --destdir "$kept" \
      "${fedoras[@]}"
    ;;
  fetch-*) debs -d "${lacks[@]}" ;;
  run-arch*)
    mapfile -t all < <(compgen -G "$kept/*.pkg.tar.*" | grep -v '\.sig$')
    quiet pacman -U --noconfirm --needed "${all[@]}"
    ;;
  run-fedora) quiet dnf install -y --setopt=install_weak_deps=False --disablerepo='*' "$kept"/*.rpm ;;
  run-*)
    if [ -d "$kept/whole" ]; then
      quiet apt-get install -y --no-install-recommends --no-download "$kept"/whole/*.deb
      exit
    fi
    quiet apt-get -qq install "${on[@]}" --no-download -o "Dir::State::lists=$kept/lists" -o Debug::NoLocking=1 "${lacks[@]}"
    ;;
  *) echo "dev, fetch or run" >&2; exit 2 ;;
esac

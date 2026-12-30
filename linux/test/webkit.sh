#!/usr/bin/env bash
# Inside the deb12 container: WebKitGTK, which its image has not. The packages stay in the volume of what cargo makes.
#   webkit.sh dev     to compile with, fetched where they are not there yet
#   webkit.sh run     to run with, no network
set -euo pipefail
kept=/cache/target/debs
on=(-y --no-install-recommends -o Dir::Cache::archives=$kept)
export DEBIAN_FRONTEND=noninteractive
case $1 in
  dev)
    mkdir -p $kept/partial $kept/lists
    apt-get -qq update
    apt-get -qq install "${on[@]}" libwebkit2gtk-4.1-dev >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; exit 1; }
    cp -r /var/lib/apt/lists/. $kept/lists/
    ;;
  run)
    apt-get -qq install "${on[@]}" --no-download -o Dir::State::lists=$kept/lists -o Debug::NoLocking=1 \
      libwebkit2gtk-4.1-0 >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; exit 1; }
    ;;
  *) echo "dev or run" >&2; exit 2 ;;
esac

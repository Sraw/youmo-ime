#!/bin/sh
# Fails where a release's HAP (or an .app with its HAPs) lists a page of uat.py's (hvigorfile.ts puts them in a UAT build
# alone), or the build left beside it says UAT. build-hap.sh runs it on a release; run it on an .app by hand.
# release-check.sh <file.hap|file.app>...
set -e
[ $# -gt 0 ] || { echo "release-check.sh <file.hap|file.app>..." >&2; exit 2; }
here="$(cd "$(dirname "$0")" && pwd)"
dir="$(mktemp -d)"
trap 'rm -rf "$dir"' EXIT
fail() { echo "$1" >&2; exit 1; }
hap() {
  pages="$(unzip -Z1 "$1" 'resources/base/profile/*pages.json')" || fail "$2: no page list in it"
  for f in $pages; do
    ! unzip -p "$1" "$f" | grep -q 'pages/Uat' || fail "$2: $f lists uat.py's pages"
  done
  echo "$2: none of uat.py's pages"
}
for file; do
  case $file in
    *.app)
      rm -rf "$dir/app"
      unzip -q "$file" '*.hap' -d "$dir/app" || fail "$file: no HAP in it"
      for h in "$dir"/app/*.hap; do hap "$h" "$file: $(basename "$h")"; done ;;
    *) hap "$file" "$file" ;;
  esac
done
! grep -rqsE --include='BuildProfile.ets' 'UAT *= *true' "$here/../entry/build/default/generated" ||
  fail "entry/build: BuildProfile.UAT is true"

#!/usr/bin/env bash
# Inside Fedora or Arch, by packages.sh or ../test/vm/all.sh: its packages of each version there, beside Debian's; into /out.
#   others.sh <the folder with first, again, next>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
. /etc/os-release
for of in first again next; do
  version=$(cat $of/version) to=/out/packages/$of
  mkdir -p "$to"
  case $ID in
    fedora)
      laid=$(mktemp -d) made=${version/-/\~}
      tar --no-same-owner -C "$laid" -xf $of/laid.tar
      # the programs' own processor: they may be compiled elsewhere
      case $(od -An -tu2 -j18 -N2 "$laid/youmo-ime/usr/libexec/youmo/youmo-engine" | tr -d ' ') in
        62) for=x86_64 ;;
        183) for=aarch64 ;;
        *) echo "youmo-engine is for another processor"; exit 1 ;;
      esac
      rpmbuild -bb --target $for --define "laid $laid" --define "made $made" --define "_rpmdir /tmp/rpm-$of" "$here/youmo.spec" \
        >/tmp/rpm.log 2>&1 || { tail -30 /tmp/rpm.log; exit 1; }
      # GitHub renames a file with a ~, and SHA256SUMS would not find it
      for file in /tmp/rpm-"$of"/*/*.rpm; do
        name=$(basename "$file")
        cp "$file" "$to/${name//\~/-}"
      done
      ;;
    arch | archarm)
      deb=$(basename $of/youmo-ime_*.deb .deb)
      deb=${deb##*_}
      sum() { sha256sum "$of/$1_${version}_$deb.deb" | cut -d' ' -f1; }
      sed -e "s/@PKGVER@/${version/-/}/; s/@VERSION@/$version/; s/@SUM_YOUMO@/$(sum youmo-ime)/" \
        -e "s/@OF@/$deb/; s/@ARCH@/$(uname -m)/" -e "s/@SUM_FCITX5@/$(sum youmo-ime-fcitx5)/; s/@SUM_IBUS@/$(sum youmo-ime-ibus)/" "$here/PKGBUILD.in" >"$to/PKGBUILD"
      dir=$(mktemp -d)
      cp "$to/PKGBUILD" $of/*.deb "$dir/"
      chown -R nobody "$dir"
      # in one form, which Arch Linux ARM's own is not; not as root, which makepkg refuses; what it depends on is looked at as it is installed
      (cd "$dir" && runuser -u nobody -- env HOME="$dir" PKGEXT=.pkg.tar.zst makepkg --nodeps >makepkg.log 2>&1) || { tail -30 "$dir/makepkg.log"; exit 1; }
      cp "$dir"/*.pkg.tar.* "$to/"
      ;;
  esac
done

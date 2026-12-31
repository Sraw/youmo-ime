#!/usr/bin/env bash
# The packages of Debian and what comes of it, on a Debian: deb.sh <what lay.sh laid> <version> <out>
# No script runs as they are put in or taken out: the bus, the icons and the menus look for themselves, a running engine
# and settings program see that their file is another, and the user's words are the user's.
set -euo pipefail
laid=$1 file=$2 out=$3
# a test version and a beta are before their release
version=${file/-/\~}
of=$(dpkg --print-architecture)
trees=$(mktemp -d)
trap 'rm -rf "$trees"' EXIT
cp -a "$laid/." "$trees"
beside=$trees/youmo-ime-fcitx5/usr/lib/$(gcc -print-multiarch)/fcitx5
mkdir -p "$beside"
mv "$trees/youmo-ime-fcitx5/addon/youmo.so" "$beside/"
rmdir "$trees/youmo-ime-fcitx5/addon"

packed() { # <name> <what it is, and more of it on standard input> <what it needs>
  local tree=$trees/$1
  chmod -R u=rwX,go=rX "$tree"
  mkdir "$tree/DEBIAN"
  { cat <<END
Package: $1
Version: $version
Architecture: $of
Maintainer: Sraw <15711730+Sraw@users.noreply.github.com>
Installed-Size: $(du -sk --exclude DEBIAN "$tree" | cut -f1)
Depends: $3
Section: utils
Priority: optional
Homepage: https://github.com/Sraw/youmo-ime
Description: $2
END
    cat; } >"$tree/DEBIAN/control"
  (cd "$tree" && find usr -type f -print0 | sort -z | xargs -0 md5sum) >"$tree/DEBIAN/md5sums"
  dpkg-deb --root-owner-group -Zxz --build "$tree" "$out/$1_${file}_$of.deb"
}

packed youmo-ime "Youmo input method: the engine and the settings" \
  "libc6 (>= 2.36), libgcc-s1, libgtk-3-0t64 | libgtk-3-0, libwebkit2gtk-4.1-0" <<'END'
 幽默输入法的引擎和设置程序：拼音、双拼、五笔等码表和英文，完全离线。
 .
 To type with it, install youmo-ime-fcitx5 or youmo-ime-ibus as well.
END
packed youmo-ime-fcitx5 "Youmo input method for fcitx5" \
  "youmo-ime (= $version), fcitx5 (>= 5.0.21), libc6 (>= 2.36), libgcc-s1, libstdc++6" <<'END'
 幽默输入法接到 fcitx5 上的部分。
END
packed youmo-ime-ibus "Youmo input method for IBus" \
  "youmo-ime (= $version), ibus (>= 1.5.27), libglib2.0-bin, libc6 (>= 2.36), libgcc-s1" <<'END'
 幽默输入法接到 IBus 上的部分。
END

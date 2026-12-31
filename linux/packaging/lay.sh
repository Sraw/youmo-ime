#!/usr/bin/env bash
# The files of the packages, a folder a package, where every system has them; but for the addon, whose place is each
# system's own: it is youmo-ime-fcitx5/addon.
#   lay.sh <what cargo made> <youmo.so> <the engine's data> <out>
set -euo pipefail
made=$1 addon=$2 data=$3 out=$4
top=$(cd "$(dirname "$0")/../.." && pwd)
linux=$top/linux
rm -rf "$out"

to=$out/youmo-ime
install -Ds "$made/youmo-engine" -t "$to/usr/libexec/youmo"
install -Ds "$made/youmo-settings" -t "$to/usr/bin"
install -Dm644 "$linux"/engine/data/*.Engine.service -t "$to/usr/share/dbus-1/services"
install -Dm644 "$linux/engine/data/youmo-engine.service" -t "$to/usr/lib/systemd/user"
install -Dm644 "$data"/* -t "$to/usr/share/youmo"
install -Dm644 "$linux/packaging/youmo-settings.desktop" -t "$to/usr/share/applications"
# 144 is no size of the icon theme's
for of in mdpi:48 hdpi:72 xhdpi:96 xxxhdpi:192; do
  size=${of#*:}x${of#*:}
  install -Dm644 "$top/app/src/main/res/mipmap-${of%:*}/ic_launcher.png" "$to/usr/share/icons/hicolor/$size/apps/youmo.png"
done
# Others' too, of all packages' programs, as another is never without this one; and in the one file, as it is the only
# one of a package's documents that small installs of Ubuntu keep.
python3 "$top/app/licenses/licenses.py" linux "$out/others.txt" "$(rustc -vV | sed -n 's/^host: //p')"
mkdir -p "$to/usr/share/doc/youmo-ime"
{ cat "$top/LICENSE" && printf '\n\n%072d\n\n' 0 | tr 0 = && cat "$out/others.txt"; } \
  >"$to/usr/share/doc/youmo-ime/copyright"
chmod 644 "$to/usr/share/doc/youmo-ime/copyright"
rm "$out/others.txt"

to=$out/youmo-ime-fcitx5
install -Dm644 "$addon" "$to/addon/youmo.so"
strip --strip-debug "$to/addon/youmo.so"
install -Dm644 "$linux/addon/data/addon.conf" "$to/usr/share/fcitx5/addon/youmo.conf"
install -Dm644 "$linux/addon/data/inputmethod.conf" "$to/usr/share/fcitx5/inputmethod/youmo.conf"
install -Dm644 "$linux"/addon/data/icons/*.svg -t "$to/usr/share/icons/hicolor/scalable/apps"
install -Dm644 "$top/LICENSE" "$to/usr/share/doc/youmo-ime-fcitx5/copyright"

to=$out/youmo-ime-ibus
install -Ds "$made/ibus-engine-youmo" -t "$to/usr/libexec/youmo"
install -Dm644 "$linux/ibus/data/youmo.xml" -t "$to/usr/share/ibus/component"
install -Dm644 "$top/LICENSE" "$to/usr/share/doc/youmo-ime-ibus/copyright"

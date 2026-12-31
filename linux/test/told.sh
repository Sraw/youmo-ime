#!/usr/bin/env bash
# Inside a system as it is given out, with the network (../packaging/packages.sh told): the packages put in by the very
# commands docs/linux.md has for it, which bring fcitx5 and the rest; then typed with, the settings' window first.
# told.sh ibus: by the commands for IBus, and through that.
set -euo pipefail
framework=${1:-fcitx5}
cd "$(dirname "$0")"
. /etc/os-release
export DEBIAN_FRONTEND=noninteractive
quiet() {
  "$@" >/tmp/told.log 2>&1 </dev/null || { tail -30 /tmp/told.log; exit 1; }
}
# what a user has already: the lists of what there is
case $ID in
  debian | ubuntu | linuxmint) family=debian name=Debian && quiet apt-get update ;;
  fedora) family=fedora name=Fedora ;;
  opensuse*)
    family=suse name=openSUSE
    # only its container leaves out what goes with what is there, as fcitx5's module with GTK
    rm -f /usr/etc/zypp/zypp.conf.d/50-no-recommends.conf
    quiet zypper --non-interactive refresh
    ;;
  arch | archarm | manjaro*)
    family=arch name=Arch
    if [ "$ID" = archarm ]; then
      # its files as they are given out: no key is there yet, and no kernel is run of it
      quiet pacman-key --init
      quiet pacman-key --populate archlinuxarm
      pacman -Rdd --noconfirm linux-aarch64 linux-firmware >/dev/null 2>&1 || true
    fi
    # in a container pacman cannot shut itself in
    sed -i 's/^#\?DisableSandbox.*/DisableSandbox/' /etc/pacman.conf
    quiet pacman -Syu --noconfirm
    ;;
esac
before=$(command -v fcitx5 ibus-daemon; compgen -G '/usr/lib*/libwebkit2gtk-4.1.so*'; compgen -G '/usr/lib/*/libwebkit2gtk-4.1.so*') || true
[ -z "$before" ] || { echo "there before: $before"; exit 1; }

# root already; and yes to all, the first of its row being the system's
mkdir /tmp/as-root
cat >/tmp/as-root/sudo <<'END'
#!/bin/sh
program=$1 does=$2
shift 2
case $program in
  pacman) exec pacman "$does" --noconfirm "$@" ;;
  zypper) exec zypper --non-interactive "$does" "$@" ;;
  *) exec "$program" "$does" -y "$@" ;;
esac
END
chmod +x /tmp/as-root/sudo
case $framework in ibus) part='/^### 用 IBus/,/^### 用 fcitx5/p' ;; *) part='/^### 用 fcitx5/,/^## 升级/p' ;; esac
row=$(sed -n "$part" ../extra/packages/linux.md | grep "^| $name")
# shellcheck disable=SC2016
mapfile -t commands < <(grep -oE '`sudo [^`]+`' <<<"$row" | tr -d '`')
[ ${#commands[@]} -gt 0 ] || { echo "no command for $name"; exit 1; }
for command in "${commands[@]}"; do
  echo "$command"
  (cd ../extra/packages/first && PATH=/tmp/as-root:$PATH quiet bash -c "$command")
done
if [ "$framework" = ibus ]; then
  command -v ibus-daemon youmo-settings
  ! command -v fcitx5 || { echo "fcitx5 came with it"; exit 1; }
else
  command -v fcitx5 youmo-settings
  ! ls /usr/share/ibus/component/youmo.xml 2>/dev/null || { echo "the part for IBus came with it"; exit 1; }
fi

# the tests' own, only now
case $family in
  debian) quiet apt-get install -y --no-install-recommends dbus python3-gi xvfb xdotool ;;
  fedora) quiet dnf install -y --setopt=install_weak_deps=False dbus-daemon python3-gobject-base xorg-x11-server-Xvfb xdotool ;;
  suse) quiet zypper --non-interactive install dbus-1-daemon python3-gobject xorg-x11-server-Xvfb xdotool ;;
  arch) quiet pacman -S --noconfirm --needed python-gobject xorg-server-xvfb xdotool ;;
esac
[ "$framework" != ibus ] || exec dbus-run-session -- python3 ibus.py a_word_is_typed either_shift the_menu ours_ends
exec dbus-run-session -- python3 packages.py nothing_is_missing the_settings_window nihao programs_lack

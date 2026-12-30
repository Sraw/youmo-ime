#!/usr/bin/env bash
# Inside the machine, as root: vm.sh ssh sudo bash -s <what> <guest.sh
#   compiler        a Debian 12 to compile in, as ../images/deb12.Dockerfile
#   compiler-away   its 5 GB again
#   desktops [plasma]    GNOME, and Plasma too, as Ubuntu has them, in Chinese, and what the cases type in; no fcitx5
#   session gnome | gnomex11 | plasma | plasmax11    logs the user in to that one; nothing is asked
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
quiet() {
  "$@" >/tmp/guest.log 2>&1 </dev/null || { tail -30 /tmp/guest.log; exit 1; }
}
root=/srv/deb12
home=/home/test

case $1 in
  compiler)
    quiet apt-get update
    quiet apt-get install -y --no-install-recommends debootstrap debian-archive-keyring
    quiet debootstrap --variant=minbase bookworm $root http://deb.debian.org/debian
    for of in proc sys dev; do mount --rbind /$of $root/$of && mount --make-rslave $root/$of; done
    cp /etc/resolv.conf $root/etc/
    quiet chroot $root apt-get install -y --no-install-recommends g++ cmake make pkg-config dbus python3 binutils file curl \
      ca-certificates libfcitx5core-dev libfcitx5config-dev libfcitx5utils-dev
    # shellcheck disable=SC2016
    quiet chroot $root env RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo sh -c 'curl -sSf https://sh.rustup.rs |
      sh -s -- -y --no-modify-path --profile minimal --default-toolchain "$0" -c clippy' "$2"
    ;;
  compiler-away)
    [ -d $root ] || exit 0
    for of in proc sys dev; do ! mountpoint -q $root/$of || umount -R $root/$of; done
    # never through one that would not go
    ! grep -q " $root/" /proc/mounts || { echo "still mounted" >&2; exit 1; }
    rm -rf --one-file-system $root
    ;;
  desktops)
    printf '%s shared/default-x-display-manager select gdm3\n' gdm3 sddm | debconf-set-selections
    quiet apt-get update
    quiet apt-get install -y linux-generic ubuntu-desktop-minimal language-pack-zh-hans language-pack-gnome-zh-hans \
      fonts-noto-cjk
    apt-get clean
    [ "${2:-}" != plasma ] || quiet apt-get install -y kde-plasma-desktop plasma-session-x11 sddm konsole qdbus-qt6
    quiet apt-get install -y python3-gi gir1.2-gtk-3.0 gir1.2-gtk-4.0 python3-pyqt6
    apt-get clean
    systemctl disable -q --now unattended-upgrades apt-daily.timer apt-daily-upgrade.timer || true
    snap list firefox 2>/dev/null || snap install firefox
    update-locale LANG=zh_CN.UTF-8
    systemctl set-default -q graphical.target
    # nothing of the desktops' own comes over what is looked at
    mkdir -p /etc/dconf/db/local.d /etc/dconf/profile
    printf 'user-db:user\nsystem-db:local\n' >/etc/dconf/profile/user
    cat >/etc/dconf/db/local.d/youmo <<'END'
[org/gnome/desktop/session]
idle-delay=uint32 0
[org/gnome/desktop/screensaver]
lock-enabled=false
[org/gnome/desktop/notifications]
show-banners=false
END
    dconf update
    install -d -o test -g test $home/.config
    echo yes >$home/.config/gnome-initial-setup-done
    printf '[Daemon]\nAutolock=false\nLockOnResume=false\n' >$home/.config/kscreenlockerrc
    printf '[General]\nLastSeenVersion=99.0.0\n' >$home/.config/plasma-welcomerc
    printf '[AC][Display]\nTurnOffDisplayWhenIdle=false\nDimDisplayWhenIdle=false\n' >$home/.config/powerdevilrc
    chown test:test $home/.config/*
    ;;
  session)
    case $2 in
      gnome | gnomex11)
        by=gdm3 unit=gdm
        # where there is one for X11 too, each has a name of its own
        name=ubuntu
        [ ! -f /usr/share/wayland-sessions/ubuntu-wayland.desktop ] || name=ubuntu-wayland
        [ "$2" = gnome ] || name=ubuntu-xorg
        mkdir -p /var/lib/AccountsService/users
        # it writes again what it read of the user
        systemctl stop accounts-daemon
        printf '[User]\nSession=%s\nSystemAccount=false\n' $name >/var/lib/AccountsService/users/test
        ;;
      plasma | plasmax11) by=sddm unit=sddm ;;
      *) echo "gnome, gnomex11, plasma or plasmax11" >&2; exit 2 ;;
    esac
    printf '[daemon]\nAutomaticLoginEnable=true\nAutomaticLogin=test\n' >/etc/gdm3/custom.conf
    mkdir -p /etc/sddm.conf.d
    printf '[Autologin]\nUser=test\nSession=%s\n' "$2" >/etc/sddm.conf.d/youmo.conf
    systemctl stop display-manager 2>/dev/null || true
    loginctl terminate-user test 2>/dev/null || true
    # by which each of the two knows whether it is the one
    echo "/usr/sbin/$by" >/etc/X11/default-display-manager
    ln -sf /usr/lib/systemd/system/$unit.service /etc/systemd/system/display-manager.service
    systemctl daemon-reload
    systemctl start display-manager
    ;;
  *) echo "compiler, compiler-away, desktops or session" >&2; exit 2 ;;
esac

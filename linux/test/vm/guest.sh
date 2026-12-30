#!/usr/bin/env bash
# Inside the machine, as root, after the file of systems/ it is of: cat systems/<system>.sh guest.sh | vm.sh ssh sudo bash -s <what>
#   compiler        a Debian 12 to compile in, as ../images/deb12.Dockerfile
#   compiler-away   its 5 GB again
#   to-arch <the files of Arch Linux ARM>    this Debian made into it; it ends as it restarts
#   desktops        its desktops, in Chinese, and what the cases type in; no fcitx5
#   packages <folder>    beside Debian's in first, again and next there, this system's own
#   put <folder>    the packages there put in, over later ones too
#   session <kind>  logs the user in to that one; nothing is asked
set -euo pipefail
export DEBIAN_FRONTEND=noninteractive
quiet() {
  "$@" >/tmp/guest.log 2>&1 </dev/null || { tail -30 /tmp/guest.log; exit 1; }
}
# <package>…, as the system has them
has() {
  case $(. /etc/os-release && echo "$ID ${ID_LIKE:-}") in
    *fedora*) quiet dnf install -y "$@" ;;
    # its image may have the small kernel, which the whole one takes the place of
    *suse*) quiet zypper --non-interactive install --force-resolution "$@" ;;
    *arch*) quiet pacman -S --noconfirm --needed "$@" ;;
    *)
      quiet apt-get install -y "$@"
      apt-get clean
      ;;
  esac
}
# apt's own work of the first start has the lock else
apt_alone() {
  command -v apt-get >/dev/null || return 0
  systemctl disable -q --now apt-daily.timer apt-daily-upgrade.timer unattended-upgrades 2>/dev/null || true
  systemctl stop apt-daily.service apt-daily-upgrade.service 2>/dev/null || true
  quiet apt-get update
}
root=/srv/deb12
home=/home/test

case $1 in
  compiler)
    apt_alone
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
  to-arch)
    # over the running system: from a program that needs none of it
    apt_alone
    quiet apt-get install -y busybox-static gpg curl
    export GNUPGHOME=/tmp/keys
    mkdir -m 700 $GNUPGHOME
    # the key its makers' page names
    key=68B3537F39A313B3E574D06777193F152BDBE6A6
    quiet gpg --keyserver hkps://keyserver.ubuntu.com --recv-keys $key
    gpg --status-fd 1 --verify "$2.sig" "$2" 2>/dev/null | grep -q "^\[GNUPG:\] VALIDSIG .*$key" ||
      { echo "not signed by Arch Linux ARM" >&2; exit 1; }
    mkdir /new
    tar --numeric-owner -xpf "$2" -C /new
    for of in proc sys dev; do mount --rbind /$of /new/$of; done
    rm -f /new/etc/resolv.conf
    cp -L /etc/resolv.conf /new/etc/resolv.conf
    quiet chroot /new pacman-key --init
    quiet chroot /new pacman-key --populate archlinuxarm
    quiet chroot /new pacman -Syu --noconfirm --needed sudo python cloud-guest-utils
    chroot /new userdel -r alarm 2>/dev/null || true
    chroot /new useradd -m test
    echo 'test ALL=(ALL) NOPASSWD:ALL' >/new/etc/sudoers.d/test
    cp -a $home/.ssh /new/home/test/ && chroot /new chown -R test:test /home/test/.ssh
    cp -a /etc/ssh/ssh_host_* /new/etc/ssh/
    printf '[Match]\nName=e*\n[Network]\nDHCP=yes\n[DHCPv4]\nClientIdentifier=mac\n' >/new/etc/systemd/network/10-vm.network
    chroot /new systemctl enable -q systemd-networkd systemd-resolved sshd
    awk '$2 == "/" || $2 == "/boot/efi"' /etc/fstab >/new/etc/fstab
    # GRUB is Debian's and stays where the firmware finds it; it reads this
    mkdir -p /new/boot/grub
    cat >/new/boot/grub/grub.cfg <<END
set timeout=0
menuentry arch {
  search --no-floppy --fs-uuid --set=root $(findmnt -no UUID /)
  linux /boot/Image root=UUID=$(findmnt -no UUID /) rw
  initrd /boot/initramfs-linux.img
}
END
    cp -a /usr/lib/grub/. /new/boot/grub/ 2>/dev/null || true
    for of in proc sys dev; do umount -R /new/$of; done
    cp /usr/bin/busybox /new/busybox
    # shellcheck disable=SC2016
    exec /new/busybox sh -c '
      b=/new/busybox
      for of in bin sbin lib lib64 usr etc boot/grub boot/Image boot/dtbs var opt srv root home; do
        [ -e /new/$of ] || [ -L /new/$of ] || continue
        [ ! -e /$of ] && [ ! -L /$of ] || $b mv /$of /old-$($b basename $of)
        $b mv /new/$of /$of
      done
      for of in /new/boot/*; do $b mv $of /boot/; done
      $b sync
      $b reboot -f'
    ;;
  desktops)
    if command -v apt-get >/dev/null; then
      printf '%s shared/default-x-display-manager select gdm3\n' gdm3 sddm lightdm | debconf-set-selections
      apt_alone
    fi
    # what to-arch moved away
    rm -rf --one-file-system /old-*
    desktops
    systemctl disable -q --now packagekit 2>/dev/null || true
    # what SELinux refuses is read from it
    ! command -v auditctl >/dev/null || systemctl enable -q auditd
    grep -q '^zh_CN.UTF-8' /etc/locale.gen 2>/dev/null || [ ! -f /etc/locale.gen ] || echo 'zh_CN.UTF-8 UTF-8' >>/etc/locale.gen
    ! command -v locale-gen >/dev/null || quiet locale-gen
    localectl set-locale LANG=zh_CN.UTF-8 || echo LANG=zh_CN.UTF-8 >/etc/locale.conf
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
[org/cinnamon/desktop/session]
idle-delay=uint32 0
[org/cinnamon/desktop/screensaver]
lock-enabled=false
END
    dconf update
    mkdir -p /etc/firefox/policies
    cat >/etc/firefox/policies/policies.json <<'END'
{"policies": {"OverrideFirstRunPage": "", "OverridePostUpdatePage": "", "DontCheckDefaultBrowser": true, "SkipTermsOfUse": true,
  "DisableTelemetry": true, "NoDefaultBookmarks": true}}
END
    install -d -o test -g test $home/.config
    echo yes >$home/.config/gnome-initial-setup-done
    printf '[Daemon]\nAutolock=false\nLockOnResume=false\n' >$home/.config/kscreenlockerrc
    printf '[General]\nLastSeenVersion=99.0.0\n' >$home/.config/plasma-welcomerc
    printf '[AC][Display]\nTurnOffDisplayWhenIdle=false\nDimDisplayWhenIdle=false\n' >$home/.config/powerdevilrc
    # as docs/linux.md has it for those set up by hand, and a bar with a place for icons
    says='dbus-update-activation-environment --systemd WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP'
    if command -v sway >/dev/null; then
      mkdir -p $home/.config/sway $home/.config/hypr $home/.config/waybar
      # below, where cases.py does not look, and with nothing that goes on by itself
      echo '{"position": "bottom", "height": 30, "modules-right": ["tray"]}' >$home/.config/waybar/config
      { grep -v '^ *swaybar_command\|^bar {' /etc/sway/config | sed '/^    position top/,/^}/d'
        printf 'exec %s\nexec fcitx5 -d\nexec waybar\n' "$says"; } >$home/.config/sway/config
      printf 'monitor=,preferred,auto,1\nexec-once=%s\nexec-once=fcitx5 -d\nexec-once=waybar\nanimations {\n enabled=false\n}\n' \
        "$says" >$home/.config/hypr/hyprland.conf
    fi
    chown -R test:test $home/.config
    ;;
  packages)
    case $(. /etc/os-release && echo "$ID ${ID_LIKE:-}") in *fedora*) made='*.rpm' ;; *) made='*.pkg.tar.*' ;; esac
    [ -z "$(compgen -G "$2/first/$made")" ] || exit 0
    cd "$(dirname "$2")"
    ./packaging/others.sh "$2"
    for of in first again next; do cp /out/packages/$of/* "$2/$of/"; done
    ;;
  put)
    case $(. /etc/os-release && echo "$ID ${ID_LIKE:-}") in
      *fedora* | *suse*) quiet rpm -U --oldpackage --replacepkgs "$2"/*.rpm ;;
      *arch*) quiet pacman -U --noconfirm "$2"/*.pkg.tar.* ;;
      *) quiet apt-get install -y --allow-downgrades "$2"/*.deb ;;
    esac
    ;;
  session)
    case $2 in
      gnome*) by=gdm ;;
      plasma* | sway | hyprland) by=sddm ;;
      *) by=lightdm ;;
    esac
    # the first of these there is
    case $2 in
      gnome) names="wayland-sessions/ubuntu-wayland wayland-sessions/ubuntu wayland-sessions/gnome-wayland wayland-sessions/gnome" ;;
      gnomex11) names="xsessions/ubuntu-xorg xsessions/gnome-xorg" ;;
      xfce | cinnamon | plasmax11) names="xsessions/$2" ;;
      sway | hyprland | plasma) names="wayland-sessions/$2" ;;
      deepin) names="xsessions/dde-x11 xsessions/deepin" ;;
      *) names="xsessions/$2 wayland-sessions/$2" ;;
    esac
    name=
    for of in $names; do [ -n "$name" ] || [ ! -f "/usr/share/$of.desktop" ] || name=${of#*/}; done
    [ -n "$name" ] || { echo "no session of $2 here" >&2; exit 2; }
    unit=$(basename "$(compgen -G "/usr/lib/systemd/system/$by*.service" | head -1)")
    systemctl stop display-manager 2>/dev/null || true
    # with all it had, and what its systemd was told: whoever is there by ssh too, so this is run by the system's own
    loginctl terminate-user test 2>/dev/null || true
    case $by in
      gdm)
        for of in /etc/gdm3/daemon.conf /etc/gdm3/custom.conf /etc/gdm/custom.conf; do
          [ ! -f $of ] || printf '[daemon]\nAutomaticLoginEnable=true\nAutomaticLogin=test\n' >$of
        done
        mkdir -p /var/lib/AccountsService/users
        # it writes again what it read of the user
        systemctl stop accounts-daemon
        printf '[User]\nSession=%s\nSystemAccount=false\n' $name >/var/lib/AccountsService/users/test
        ;;
      sddm)
        mkdir -p /etc/sddm.conf.d
        printf '[Autologin]\nUser=test\nSession=%s\n' $name >/etc/sddm.conf.d/youmo.conf
        ;;
      lightdm)
        mkdir -p /etc/lightdm/lightdm.conf.d
        printf '[Seat:*]\nautologin-user=test\nautologin-session=%s\nuser-session=%s\ngreeter-hide-users=false\n' $name $name \
          >/etc/lightdm/lightdm.conf.d/youmo.conf
        ;;
    esac
    # by which Debian's know whether they are the one
    [ ! -d /etc/X11 ] || command -v "$by" "${by}3" | head -1 >/etc/X11/default-display-manager
    ln -sf "/usr/lib/systemd/system/$unit" /etc/systemd/system/display-manager.service
    systemctl daemon-reload
    systemctl start display-manager
    ;;
  *) echo "compiler, compiler-away, to-arch, desktops, packages, put or session" >&2; exit 2 ;;
esac

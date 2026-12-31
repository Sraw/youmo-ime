#!/usr/bin/env bash
# Inside the machine, as root, after the file of systems/ it is of: cat systems/<system>.sh guest.sh | vm.sh ssh sudo bash -s <what>
#   containers      docker, for ../box.sh from the Mac
#   arch-files <the files of Arch Linux ARM>    what ../images/archarm.Dockerfile begins with
#   containers-away    their room again
#   to-arch <the files of Arch Linux ARM>    this Debian made into it; it ends as it restarts
#   desktops        its desktops, in Chinese, and what the cases type in; no fcitx5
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
# <the files of Arch Linux ARM>, whose signature is beside them
signed() {
  export GNUPGHOME=/tmp/keys
  mkdir -p -m 700 $GNUPGHOME
  # the key its makers' page names
  local key=68B3537F39A313B3E574D06777193F152BDBE6A6
  quiet gpg --keyserver hkps://keyserver.ubuntu.com --recv-keys $key
  gpg --status-fd 1 --verify "$1.sig" "$1" 2>/dev/null | grep -q "^\[GNUPG:\] VALIDSIG .*$key" ||
    { echo "not signed by Arch Linux ARM" >&2; exit 1; }
}
home=/home/test

case $1 in
  containers)
    apt_alone
    quiet apt-get install -y docker.io gpg libarchive-tools
    # containerd's own store has each image twice, packed and not
    mkdir -p /etc/docker
    echo '{"features": {"containerd-snapshotter": false}}' >/etc/docker/daemon.json
    # the user's, who is there by ssh already
    mkdir -p /etc/systemd/system/docker.socket.d
    printf '[Socket]\nSocketGroup=test\n' >/etc/systemd/system/docker.socket.d/youmo.conf
    systemctl daemon-reload
    systemctl stop docker.service docker.socket
    systemctl start docker.socket docker.service
    ;;
  arch-files)
    signed "$2"
    # no kernel is run of it, and they are most of it
    bsdtar --numeric-owner --exclude './usr/lib/firmware/*' --exclude './usr/lib/modules/*' --exclude './boot/*' -cf - "@$2" |
      docker import - youmo-linux:archarm >/dev/null
    rm -f "$2" "$2.sig"
    ;;
  containers-away)
    command -v docker >/dev/null || exit 0
    quiet docker system prune -af --volumes
    quiet docker volume prune -af
    quiet apt-get purge -y docker.io
    rm -rf /var/lib/docker /var/lib/containerd
    ;;
  to-arch)
    # over the running system: from a program that needs none of it
    apt_alone
    quiet apt-get install -y busybox-static gpg curl
    signed "$2"
    mkdir /new
    tar --numeric-owner -xpf "$2" -C /new
    for of in proc sys dev; do mount --rbind /$of /new/$of; done
    rm -f /new/etc/resolv.conf
    cp -L /etc/resolv.conf /new/etc/resolv.conf
    # it looks for the disk under it, of which a folder has none
    sed -i 's/^CheckSpace/#CheckSpace/' /new/etc/pacman.conf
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
    # pacman's keys have a process of theirs in there still
    for of in proc sys dev; do umount -lR /new/$of; done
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
[org/gnome/shell]
welcome-dialog-last-shown-version='999'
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
    # and after an upgrade, which Ubuntu takes the first start for
    systemctl --global mask gnome-initial-setup-upgrade-login.service gnome-initial-setup-first-login.service 2>/dev/null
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
      cat >$home/.config/hypr/hyprland.lua <<END
hl.monitor({ output = "", mode = "preferred", position = "auto", scale = 1 })
hl.config({ animations = { enabled = false }, misc = { force_default_wallpaper = 0, disable_hyprland_logo = true } })
hl.on("hyprland.start", function ()
  hl.exec_cmd("$says")
  hl.exec_cmd("fcitx5 -d")
  hl.exec_cmd("waybar")
end)
END
    fi
    chown -R test:test $home/.config
    ;;
  put)
    # ours and what joins it to the framework told, of the files there; $of: what is between a package's name and its version
    case $(. /etc/os-release && echo "$ID ${ID_LIKE:-}") in
      *fedora* | *suse*) ends=rpm of='-[0-9]' how='rpm -U --nosignature --oldpackage --replacepkgs' ;;
      *arch*) ends='pkg.tar.*' of=-bin- how='pacman -U --noconfirm' ;;
      *) ends=deb of=_ how='apt-get install -y --allow-downgrades' ;;
    esac
    # shellcheck disable=SC2086
    quiet $how "$2"/youmo-ime{,-"${3:-fcitx5}"}$of*.$ends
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
      sway | hyprland) names="wayland-sessions/$2" ;;
      plasma) names="wayland-sessions/plasma wayland-sessions/plasmawayland" ;;
      deepin) names="xsessions/dde-x11 xsessions/deepin" ;;
      *) names="xsessions/$2 wayland-sessions/$2" ;;
    esac
    name=
    for of in $names; do [ -n "$name" ] || [ ! -f "/usr/share/$of.desktop" ] || name=${of#*/}; done
    [ -n "$name" ] || { echo "no session of $2 here" >&2; exit 2; }
    unit=$by.service
    [ -f "/usr/lib/systemd/system/$unit" ] || unit=${by}3.service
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
        # its own look: another's takes the first key of the password for one that wakes it
        printf '[Autologin]\nUser=test\nSession=%s\n[Theme]\nCurrent=\n[General]\nInputMethod=\n' $name >/etc/sddm.conf.d/youmo.conf
        ;;
      lightdm)
        mkdir -p /etc/lightdm/lightdm.conf.d
        printf '[Seat:*]\nautologin-user=test\nautologin-session=%s\nuser-session=%s\ngreeter-hide-users=false\n' $name $name \
          >/etc/lightdm/lightdm.conf.d/youmo.conf
        # its screen offers what the user had last
        systemctl stop accounts-daemon
        printf '[User]\nSession=%s\nXSession=%s\nSystemAccount=false\n' $name $name >/var/lib/AccountsService/users/test
        ;;
    esac
    # by which Debian's know whether they are the one
    [ ! -d /etc/X11 ] || command -v "$by" "${by}3" | head -1 >/etc/X11/default-display-manager
    ln -sf "/usr/lib/systemd/system/$unit" /etc/systemd/system/display-manager.service
    systemctl daemon-reload
    systemctl start display-manager
    ;;
  *) echo "containers, arch-files, containers-away, to-arch, desktops, put or session" >&2; exit 2 ;;
esac

#!/usr/bin/env bash
# One Linux machine on this Mac, by Tart, for sessions no container has: GNOME's and Plasma's, with systemd. ../../README.md
# says in which order.
#   vm.sh create <Ubuntu's cloud image, arm64>   20 GB at most, 6 GB of memory, 4 cores; checked against <image>.SHA256SUMS
#   vm.sh up | down | delete
#   vm.sh ssh <command>        as its user, who may do all by sudo
# The state (keys, the password, the address of its screen) is in $YOUMO_VM, by default ~/.cache/youmo-linux-vm.
set -euo pipefail
export YOUMO_VM=${YOUMO_VM:-$HOME/.cache/youmo-linux-vm}
name=youmo-linux
umask 077
mkdir -p "$YOUMO_VM"
cd "$YOUMO_VM"
# in the session of the one who is logged in, without which there is no key of the machine's to be had
tart() { sudo -n launchctl asuser "$(id -u)" sudo -n -u "$(id -un)" /opt/homebrew/bin/tart "$@"; }
machine() { ssh -F conf guest "$@"; }

alone() {
  local others
  others=$(tart list | awk -v me=$name '$NF == "running" && $2 != me {print $2}')
  [ -z "$others" ] || { echo "another machine runs: $others" >&2; exit 3; }
}

case ${1:-} in
  create)
    image=$2
    alone
    ! tart list | awk '{print $2}' | grep -qx $name || { echo "it is there already" >&2; exit 3; }
    free=$(df -g "$HOME" | awk 'END {print $4}')
    [ "$free" -ge 50 ] || { echo "$free GB free: it may take 20, and 30 are to be left" >&2; exit 3; }
    want=$(awk -v of="$(basename "$image")" '$2 == of || $2 == "*" of {print $1}' "$image.SHA256SUMS")
    [ -n "$want" ] && [ "$(shasum -a 256 "$image" | cut -d' ' -f1)" = "$want" ] || { echo "not the image its list is of" >&2; exit 1; }
    [ -f key ] || ssh-keygen -q -t ed25519 -N '' -f key
    [ -f password ] || openssl rand -hex 6 >password
    mkdir -p seed
    printf 'instance-id: %s\nlocal-hostname: youmo\n' $name >seed/meta-data
    cat >seed/user-data <<END
#cloud-config
ssh_pwauth: false
users:
  - name: test
    gecos: Test
    shell: /bin/bash
    groups: [adm, sudo]
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: true
    ssh_authorized_keys: ["$(cat key.pub)"]
END
    # else its lease is under another name than that Tart looks for
    cat >seed/network-config <<END
version: 2
ethernets:
  all:
    match: {name: "en*"}
    dhcp4: true
    dhcp-identifier: mac
END
    rm -f seed.iso
    hdiutil makehybrid -quiet -iso -joliet -default-volume-name cidata -o seed.iso seed
    tart create --linux --disk-size 20 $name
    disk=$HOME/.tart/vms/$name/disk.img
    "${QEMU_IMG:-$HOME/Library/Android/sdk/emulator/qemu-img}" convert -O raw "$image" "$disk"
    python3 -c 'import os, sys; os.truncate(sys.argv[1], 20 * 10**9)' "$disk"
    tart set $name --cpu 4 --memory 6144 --display 1920x1200
    cat >conf <<END
Host guest
  HostName 0.0.0.0
  User test
  IdentityFile "$YOUMO_VM/key"
  IdentitiesOnly yes
  StrictHostKeyChecking accept-new
  UserKnownHostsFile "$YOUMO_VM/known"
  LogLevel ERROR
  ControlPath "$YOUMO_VM/ssh"
END
    ;;
  up)
    alone
    # its screen is on this Mac's own address, under a password Tart makes anew
    (nohup sudo -n launchctl asuser "$(id -u)" sudo -n -u "$(id -un)" /opt/homebrew/bin/tart run --no-graphics \
      --vnc-experimental --no-audio --no-clipboard --no-usb-accessories --disk "$YOUMO_VM/seed.iso:ro" $name >log 2>&1 &)
    ip=$(tart ip $name --wait 120)
    sed -i '' "s/HostName .*/HostName $ip/" conf
    ssh -F conf -O exit guest 2>/dev/null || true
    rm -f known
    for _ in $(seq 60); do machine true 2>/dev/null && break || sleep 2; done
    # one connection for all, begun here: begun by a command it would hold that one's output open
    ssh -F conf -M -fN -o ControlPersist=yes guest </dev/null >/dev/null 2>&1
    # 2: done, with something to say of it
    machine 'cloud-init status --wait >/dev/null; [ $? -ne 1 ]'
    { printf test: && cat password; } | machine 'sudo chpasswd'
    grep -o 'vnc://[^ ]*' log | tail -1 >screen
    machine 'uname -mr; df -h / | tail -1'
    ;;
  down)
    machine 'sudo systemctl poweroff' || true
    for _ in $(seq 60); do
      tart list | awk -v me=$name '$2 == me {print $NF}' | grep -q running || exit 0
      sleep 2
    done
    echo "it still runs" >&2
    exit 1
    ;;
  delete)
    tart delete $name
    ;;
  ssh)
    shift
    machine "$@"
    ;;
  *) echo "create, up, down, delete or ssh" >&2; exit 2 ;;
esac

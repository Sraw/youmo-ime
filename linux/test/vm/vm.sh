#!/usr/bin/env bash
# One Linux machine on this Mac, by Tart, for sessions no container has: GNOME's and Plasma's, with systemd. ../../README.md
# says in which order.
#   vm.sh fetch <system>       its image into $IMAGES, checked against its makers' own list; <system>: a file of systems/
#   vm.sh create <system>      of that image: as large as its file says at most; ROOM: with less than 40 GB free on the Mac
#   vm.sh up | down | delete   up: with what the Mac has to spare, 4 to 6 cores and 4 to 8 GB, till
#                              the Mac has less than 20 GB of disk
#   vm.sh containers           docker in it, for ../box.sh (YOUMO_LINUX_HOST=vm)
#   vm.sh ssh <command>        as its user, who may do all by sudo
# The state (keys, the password, the address of its screen) is in $YOUMO_VM, by default ~/.cache/youmo-linux-vm; a machine
# of another name, $YOUMO_NAME, has another.
set -euo pipefail
export YOUMO_VM=${YOUMO_VM:-$HOME/.cache/youmo-linux-vm}
name=${YOUMO_NAME:-youmo-linux}
here=$(cd "$(dirname "$0")" && pwd)
umask 077
mkdir -p "$YOUMO_VM"
cd "$YOUMO_VM"
# in the session of the one who is logged in, without which there is no key of the machine's to be had
tart() { ${LIMIT:+timeout $LIMIT} sudo -n launchctl asuser "$(id -u)" sudo -n -u "$(id -un)" /opt/homebrew/bin/tart "$@"; }
machine() { ssh -F conf guest "$@"; }

# beside one of macOS at most
alone() {
  local other others
  others=$(tart list | awk -v me=$name '$NF == "running" && $2 != me {print $2}')
  [ "$(wc -w <<<"$others")" -le 1 ] || { echo "other machines run:" $others >&2; exit 3; }
  for other in $others; do
    tart get "$other" --format json | grep -q '"OS" : "darwin"' || { echo "another machine runs: $other" >&2; exit 3; }
  done
}

# <least> <most> <what there is>
between() { echo $(($3 < $1 ? $1 : $3 > $2 ? $2 : $3)); }

# Its disk grows as it is written to: it is shut down before the Mac has less than 20 GB, whoever else took them.
guard() {
  local free trimmed=-600 away=0 list
  # one that is only starting is no reason to go, nor is a Tart that does not answer: the machine may run on
  while ((away < 8)); do
    sleep 15
    list=$(LIMIT=60 tart list) || continue
    if ! awk -v me=$name '$2 == me {print $NF}' <<<"$list" | grep -q running; then
      away=$((away + 1))
      continue
    fi
    away=0
    free=$(df -g "$HOME" | awk 'END {print $4}')
    # what the machine has deleted is the Mac's again only once it is trimmed
    if ((free < 25 && SECONDS - trimmed >= 600)); then
      trimmed=$SECONDS
      # its disk may be full, and it with it
      timeout 120 ssh -F conf guest 'docker image prune -f; docker builder prune -f; sudo fstrim /' </dev/null >/dev/null 2>&1 || true
      echo "$(date +%T) $free GB free on the Mac: trimmed, now $(df -g "$HOME" | awk 'END {print $4}')"
    elif ((free < 20)); then
      echo "$(date +%T) under 20 GB free on the Mac: stopped" | tee stopped
      LIMIT=120 tart stop $name || true
    fi
  done
  echo "$(date +%T) it does not run"
}

lasting() { ssh -F conf -M -fN -o ControlPersist=yes guest </dev/null >/dev/null 2>&1; }

# what is asked of its docker goes through the one connection
containers() {
  # a session that begins anew ends it
  ssh -F conf -O check guest 2>/dev/null || lasting
  ssh -F conf -O cancel -L "$YOUMO_VM/docker.sock:/run/docker.sock" guest 2>/dev/null || true
  rm -f docker.sock
  ssh -F conf -O forward -L "$YOUMO_VM/docker.sock:/run/docker.sock" guest
}

# a folder of the NAS that does not answer holds up for ever what asks it
images() { timeout "$1" "${@:2}"; }

system() {
  image="" from="" sums="" files="" disk=20
  # shellcheck source=/dev/null
  . "$here/systems/$1.sh"
  at=${IMAGES:?a folder for the images}/$image
}

checked() {
  local line want of=256
  line=$(images 30 grep -F "$image" "$at.sums" | grep -v '^#' | grep -vF "$image." | head -1)
  want=$(grep -oE '\b([0-9a-f]{128}|[0-9a-f]{64})\b' <<<"$line" | head -1)
  [ ${#want} != 128 ] || of=512
  [ -n "$want" ] && [ "$(images 900 shasum -a $of "$at" | cut -d' ' -f1)" = "$want" ] ||
    { echo "$image is not what its makers' list has" >&2; exit 1; }
  echo "$image: SHA-$of as in $from/$sums"
}

case ${1:-} in
  fetch)
    system "$2"
    images 100 curl -sSfL "$from/$sums" -o "$at.sums"
    [ -f "$at" ] && (checked) 2>/dev/null || { images 7000 curl -sSfL -C - "$from/$image" -o "$at" && checked; }
    [ -z "$files" ] || for x in "" .sig; do
      # what they are is looked at in the machine, by the signature
      of=$IMAGES/$(basename "$files")$x
      [ -f "$of" ] || { images 7000 curl -sSfL "$files$x" -o "$of.part" && images 100 mv "$of.part" "$of"; }
    done
    ;;
  create)
    system "$2"
    alone
    list=$(tart list)
    ! awk '{print $2}' <<<"$list" | grep -qx $name || { echo "it is there already" >&2; exit 3; }
    free=$(df -g "$HOME" | awk 'END {print $4}')
    # it seldom takes all its file allows, and guard sees to the 20 that are to be left
    ((free >= ${ROOM:-40})) || { echo "$free GB free, ${ROOM:-40} are wanted" >&2; exit 3; }
    checked
    [ -z "$files" ] || images 30 test -f "$IMAGES/$(basename "$files").sig" || { echo "vm.sh fetch $2 first" >&2; exit 3; }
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
    sudo: "ALL=(ALL) NOPASSWD:ALL"
    lock_passwd: true
    ssh_authorized_keys: ["$(cat key.pub)"]
END
    # else its lease is under another name than that Tart looks for
    cat >seed/network-config <<END
version: 2
ethernets:
  all:
    match: {name: "e*"}
    dhcp4: true
    dhcp-identifier: mac
END
    rm -f seed.iso
    hdiutil makehybrid -quiet -iso -joliet -default-volume-name cidata -o seed.iso seed
    tart create --linux --disk-size $disk $name
    file=$HOME/.tart/vms/$name/disk.img
    rm -f installer
    case $image in
      *.iso) echo "$at" >installer ;;
      *)
        "${QEMU_IMG:-$HOME/Library/Android/sdk/emulator/qemu-img}" convert -O raw "$at" "$file"
        python3 -c 'import os, sys; os.truncate(sys.argv[1], int(sys.argv[2]) * 10**9)' "$file" "$disk"
        ;;
    esac
    tart set $name --display 1920x1200
    cat >conf <<END
Host guest
  HostName 0.0.0.0
  User test
  IdentityFile "$YOUMO_VM/key"
  IdentitiesOnly yes
  StrictHostKeyChecking accept-new
  ServerAliveInterval 15
  UserKnownHostsFile "$YOUMO_VM/known"
  LogLevel ERROR
  ControlPath "$YOUMO_VM/ssh"
END
    ;;
  up)
    alone
    # one that is not put in yet
    also=()
    [ ! -f installer ] || also=(--disk "$(cat installer):ro")
    # Its screen listens on every address, under a password Tart makes anew each time. From another machine the port took
    # the connection and gave no byte, where from this one it greets at once; to be tried again once Tart or macOS changed.
    list=$(tart list)
    if ! awk -v me=$name '$2 == me {print $NF}' <<<"$list" | grep -q running; then
      cores=$(($(sysctl -n hw.ncpu) - $(sysctl -n vm.loadavg | awk '{print int($3)}')))
      spare=$(vm_stat | awk '/page size/ {size = $8} /^Pages (free|inactive|speculative|purgeable)/ {n += $NF} END {print int(n * size / 1048576)}')
      # 4 GB are the Mac's
      tart set $name --cpu "$(between 4 6 $cores)" --memory "$(between 4096 8192 $((spare - 4096)))"
      (nohup sudo -n launchctl asuser "$(id -u)" sudo -n -u "$(id -un)" /opt/homebrew/bin/tart run --no-graphics \
        --vnc-experimental --no-audio --no-clipboard --disk "$YOUMO_VM/seed.iso:ro" ${also[@]+"${also[@]}"} $name >log 2>&1 &)
      rm -f stopped
    fi
    # the one of a machine that was before still runs for two minutes
    pgrep -f "[v]m\.sh guard $name\$" >/dev/null || (nohup "$here/vm.sh" guard "$name" >guard.log 2>&1 </dev/null &)
    if [ -f installer ]; then
      sleep 5
      grep -o 'vnc://[^ ]*' log | tail -1 >screen
      echo "to be put in through its screen; then shut down there, and: rm $YOUMO_VM/installer, vm.sh up"
      exit 0
    fi
    # by what it asked for, or by who answers
    ip=$(tart ip $name --wait 120 || tart ip $name --resolver arp --wait 30)
    sed -i '' "s/HostName .*/HostName $ip/" conf
    ssh -F conf -O exit guest 2>/dev/null || true
    rm -f known
    for _ in $(seq 60); do machine true 2>/dev/null && break || sleep 2; done
    # one connection for all, begun here: begun by a command it would hold that one's output open
    lasting
    # 2: done, with something to say of it
    machine '! command -v cloud-init >/dev/null || { cloud-init status --wait >/dev/null; [ $? -ne 1 ]; }'
    { printf test: && cat password; } | machine 'sudo chpasswd'
    grep -o 'vnc://[^ ]*' log | tail -1 >screen
    ! machine 'test -S /run/docker.sock' || containers
    machine 'uname -mr; nproc; free -m | grep Mem; df -h / | tail -1'
    ;;
  guard) guard ;;
  containers)
    machine 'sudo bash -s containers' <"$here/guest.sh"
    containers
    ;;
  down)
    ! grep -q 'HostName 0.0.0.0' conf || { echo "its address is not known: by its screen" >&2; exit 3; }
    machine 'sudo systemctl poweroff' || true
    for _ in $(seq 60); do
      # one that Tart does not tell of is not down
      list=$(tart list) && grep -q '^Source' <<<"$list" || { sleep 2; continue; }
      awk -v me=$name '$2 == me {print $NF}' <<<"$list" | grep -q running || exit 0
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
  *) echo "fetch, create, up, containers, down, delete or ssh" >&2; exit 2 ;;
esac

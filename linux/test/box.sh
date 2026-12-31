#!/usr/bin/env bash
# One image built, or one command run in one, one container at a time, on YOUMO_LINUX_HOST:
#   sraw-server   the home server, the default, within what was agreed for it: half the cores and none of the fast ones, no
#                 swap, no port, no directory of the server's, none but our images, no network but for compiling
#   vm            the docker in the Mac's Linux machine (vm/vm.sh containers), for arm64
#   box.sh build <image>                       from images/<image>.Dockerfile
#   box.sh run <image> <seconds> <command>     standard input is the command's; MEMORY=3g
# For run, CACHE=rw: compiling, with the network and the two volumes of what cargo fetched and made; CACHE=ro: with what
# it made to read, at /cache/target. In the vm alone, ONLINE=1: with the network, and <image> may be a system as it is given
# out, with its tag (debian:12).
set -euo pipefail
cd "$(dirname "$0")"
host=${YOUMO_LINUX_HOST:-sraw-server}
what=$1 image=$2
lock=${TMPDIR:-/tmp}/youmo-linux-box-$host
mkdir "$lock" 2>/dev/null || { echo "a build or a container of ours is running, or $lock is left over" >&2; exit 3; }
trap 'rmdir "$lock"' EXIT
limits=(--memory "${MEMORY:-3g}" --memory-swap "${MEMORY:-3g}")
ask="awk '/MemAvailable/ {print int(\$2 / 1024)}' /proc/meminfo; df -m --output=avail /var/lib | tail -1"
if [ "$host" = vm ]; then
  docker=(docker -H "unix://${YOUMO_VM:-$HOME/.cache/youmo-linux-vm}/docker.sock")
  room=$(vm/vm.sh ssh "$ask" </dev/null) needs=2000 spare=2000
else
  docker=(docker --context "$host")
  limits+=(--cpuset-cpus 6-11)
  # an image takes gigabytes, a run what cargo makes anew
  room=$(timeout 30 ssh -n "$host" "$ask") needs=6000 spare=30000
  [ "$what" != build ] || spare=60000
fi
read -r memory disk <<<"$(echo $room)"
((memory > needs && disk > spare)) || { echo "no room on $host: $memory MB of memory, $disk MB of disk" >&2; exit 3; }
busy=$(timeout 30 "${docker[@]}" ps -q --filter label=youmo-linux </dev/null)
[ -z "$busy" ] || { echo "another container of ours is running: $busy" >&2; exit 3; }

case $what in
  build)
    if [ "$host" = vm ]; then
      # Arch has no image for arm64
      [ "$image" != arch ] || from=archarm
      timeout 3000 "${docker[@]}" build -q --label youmo-linux=1 -t "youmo-linux:$image" - <"images/${from:-$image}.Dockerfile"
      exit
    fi
    # the old builder: BuildKit's steps run in the daemon, where these limits do not reach them
    MEMORY=${MEMORY:-4g}
    DOCKER_BUILDKIT=0 timeout 3000 "${docker[@]}" build --force-rm --label youmo-linux=1 \
      --cpuset-cpus 6-11 --memory "$MEMORY" --memory-swap "$MEMORY" -t "youmo-linux:$image" - <"images/$image.Dockerfile"
    ;;
  run)
    seconds=$3
    shift 3
    net=none
    volumes=()
    case $image in *:*) ;; *) image=youmo-linux:$image ;; esac
    if [ -n "${ONLINE:-}" ] || [[ $image != youmo-linux:* ]]; then
      [ "$host" = vm ] || { echo "not agreed for $host" >&2; exit 2; }
      net=bridge
    fi
    case ${CACHE:-} in
      rw)
        [ "$host" = vm ] || [ "$image" = youmo-linux:deb12 ] || { echo "not agreed for $host: it compiles nothing" >&2; exit 2; }
        net=bridge
        for of in cargo target; do
          "${docker[@]}" volume create --label youmo-linux=1 "youmo-linux-$of" </dev/null >/dev/null
          volumes+=(-v "youmo-linux-$of:/cache/$of")
        done
        ;;
      ro) volumes=(-v youmo-linux-target:/cache/target:ro) ;;
    esac
    timeout $((seconds + 30)) "${docker[@]}" run --rm -i --init --label youmo-linux=1 --name youmo-linux \
      --network "$net" "${limits[@]}" ${volumes[@]+"${volumes[@]}"} --pids-limit 1000 --shm-size 512m --security-opt no-new-privileges \
      "$image" timeout -k 5 "$seconds" "$@"
    ;;
  *) echo "build or run" >&2; exit 2 ;;
esac

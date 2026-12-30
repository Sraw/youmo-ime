#!/usr/bin/env bash
# One image built, or one command run in one, on the home server, within what was agreed for it: one container at a time,
# half the cores and none of the fast ones, no swap, no port, no directory of the server's, no network but where it is said below.
#   box.sh build <image>                       from images/<image>.Dockerfile
#   box.sh run <image> <seconds> <command>     standard input is the command's; MEMORY=3g. <image>: one of ours, or a
#                                              system as it is given out, with its tag (debian:12)
# For run, CACHE=rw: compiling, with the network and the two volumes of what cargo fetched and made; CACHE=ro: with what
# it made to read, at /cache/target. NET=bridge: with the network, the house's too, for what puts packages in from it; a system
# that was not there before is taken away again after.
set -euo pipefail
cd "$(dirname "$0")"
host=${YOUMO_LINUX_HOST:-sraw-server}
what=$1 image=$2
lock=${TMPDIR:-/tmp}/youmo-linux-box
mkdir "$lock" 2>/dev/null || { echo "a build or a container of ours is running, or $lock is left over" >&2; exit 3; }
trap 'rmdir "$lock"' EXIT
limits=(--cpuset-cpus 6-11 --memory "${MEMORY:-3g}" --memory-swap "${MEMORY:-3g}")

room=$(timeout 30 ssh -n "$host" "awk '/MemAvailable/ {print int(\$2 / 1024)}' /proc/meminfo; df -m --output=avail /var/lib/docker | tail -1")
read -r memory disk <<<"$(echo $room)"
# an image takes gigabytes, a run what cargo makes anew
spare=30000
[ "$what" = build ] && spare=60000
((memory > 6000 && disk > spare)) || { echo "no room on $host: $memory MB of memory, $disk MB of disk" >&2; exit 3; }
busy=$(timeout 30 docker --context "$host" ps -q --filter label=youmo-linux </dev/null)
[ -z "$busy" ] || { echo "another container of ours is running: $busy" >&2; exit 3; }

case $what in
  build)
    # the old builder: BuildKit's steps run in the daemon, where these limits do not reach them
    MEMORY=${MEMORY:-4g}
    DOCKER_BUILDKIT=0 timeout 3000 docker --context "$host" build --force-rm --label youmo-linux=1 \
      --cpuset-cpus 6-11 --memory "$MEMORY" --memory-swap "$MEMORY" -t "youmo-linux:$image" - <"images/$image.Dockerfile"
    ;;
  run)
    seconds=$3
    shift 3
    net=${NET:-none}
    case $image in *:*) ;; *) image=youmo-linux:$image ;; esac
    volumes=()
    case ${CACHE:-} in
      rw)
        net=bridge
        for of in cargo target; do
          docker --context "$host" volume create --label youmo-linux=1 "youmo-linux-$of" </dev/null >/dev/null
          volumes+=(-v "youmo-linux-$of:/cache/$of")
        done
        ;;
      ro) volumes=(-v youmo-linux-target:/cache/target:ro) ;;
    esac
    had=ours
    case $image in *:*) [[ $image == youmo-linux:* ]] || had=$(docker --context "$host" image ls -q "$image" </dev/null) ;; esac
    code=0
    timeout $((seconds + 30)) docker --context "$host" run --rm -i --init --label youmo-linux=1 --name youmo-linux \
      --network "$net" "${limits[@]}" ${volumes[@]+"${volumes[@]}"} --pids-limit 1000 --shm-size 512m --security-opt no-new-privileges \
      "$image" timeout -k 5 "$seconds" "$@" || code=$?
    [ -n "$had" ] || timeout 60 docker --context "$host" image rm "$image" </dev/null >/dev/null 2>&1 || true
    exit $code
    ;;
  *) echo "build or run" >&2; exit 2 ;;
esac

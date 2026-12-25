# The app's HAP, the test HAP and the text pack put on the device, for harness.sh and replay.sh to source ($here, $hdc and
# $bundle set): `install_tests`, which ends the script when one does not go on, as the last build's tests would run then.
# $hdc names its device from then on: another plugged in meanwhile is not the one asked.
target() {
  serial="${HDC_SERIAL:-}"
  if [ -z "$serial" ]; then
    serial="$($hdc list targets | tr -d '\r' | grep -v '^\[' | grep . || true)"
    [ -n "$serial" ] || { echo "no HarmonyOS device: hdc list targets names none" >&2; exit 1; }
    [ "$(echo "$serial" | wc -l)" -eq 1 ] || { echo "more than one HarmonyOS device, say which by HDC_SERIAL:" $serial >&2; exit 1; }
    hdc="$hdc -t $serial"
  fi
}
# hdc's status is 0 whatever became of it: its words of success for each file, or it failed
put() {
  said="$($hdc install -r "$@" 2>&1)" || true
  echo "$said"
  [ "$(echo "$said" | grep -c 'msg:install bundle successfully')" -eq $# ]
}
# the text pack after them: hdc sends one at a time, in its own order, and a module does not go on an app of another version
put_all() {
  put "$out/default/entry-default-signed.hap" "$out/ohosTest/entry-ohosTest-signed.hap" && put "$pack_hsp"
}
install_tests() {
  out="$here/../entry/build/default/outputs"
  # the text pack, installed with the app
  pack_hsp="$here/../textpack/build/default/outputs/default/textpack-default-signed.hsp"
  [ -f "$pack_hsp" ] || { echo "no text pack beside the HAP: build with TEXT_PACK" >&2; exit 1; }
  target
  installed="$(put_all)" && return
  # a HAP signed otherwise (another build's, uat.py's) is in the way: taken off, its data with it, so never on a phone,
  # whose data is somebody's. An emulator's serial is an address on this machine
  if echo "$installed" | grep -q 'sign info inconsistent'; then
    case "$serial" in
      127.0.0.1:*|localhost:*) ;;
      *) echo "$installed" >&2
         echo "$serial is not an emulator: the app there is signed otherwise, and taking it off would take its data too" >&2
         exit 1 ;;
    esac
    $hdc uninstall $bundle >/dev/null
    installed="$(put_all)" && return
  fi
  echo "not installed: ${installed:-hdc said nothing}" >&2
  exit 1
}

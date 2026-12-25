# The app's HAP, the test HAP and the text pack put on the device, for harness.sh and replay.sh to source ($here, $hdc and
# $bundle set): `install_tests`, which ends the script when one does not go on, as the last build's tests would run then.
# hdc says a failure in words alone, its status 0.
put_all() {
  $hdc install -r "$out/default/entry-default-signed.hap" "$out/ohosTest/entry-ohosTest-signed.hap"
  # after them: hdc sends one at a time, in its own order, and a module does not go on an app of another version
  $hdc install -r "$pack_hsp"
}
install_tests() {
  out="$here/../entry/build/default/outputs"
  # the text pack, installed with the app
  pack_hsp="$here/../textpack/build/default/outputs/default/textpack-default-signed.hsp"
  [ -f "$pack_hsp" ] || { echo "no text pack beside the HAP: build with TEXT_PACK" >&2; exit 1; }
  installed="$(put_all 2>&1)" || { echo "$installed" >&2; exit 1; }
  # a HAP signed otherwise (another build's, uat.py's) is in the way: taken off, its data with it
  if echo "$installed" | grep -q 'sign info inconsistent'; then
    $hdc uninstall $bundle >/dev/null
    installed="$(put_all 2>&1)" || { echo "$installed" >&2; exit 1; }
  fi
  if echo "$installed" | grep -qE 'failed to install|\[Fail\]'; then echo "$installed" >&2; exit 1; fi
}

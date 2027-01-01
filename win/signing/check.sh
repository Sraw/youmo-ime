#!/usr/bin/env bash
# Whether each program given is signed, whole, and by whom it should be. The certificates a signature brings along prove
# nothing, as anyone can make them in any name: its chain has to end at the one kept here for the policy.
#   release-signing.pem    the root SignPath Foundation's certificate comes from; another, once SignPath changes its CA
#   test-signing.pem       the certificate SignPath made for our tests, which signs itself
#   win/signing/check.sh <test-signing|release-signing> <program>...    needs osslsigncode 2.8 or later
set -euo pipefail
policy=$1
shift
[ $# -gt 0 ] || { echo "no programs" >&2; exit 2; }
case $policy in
    test-signing | release-signing) ;;
    *) echo "test-signing or release-signing" >&2; exit 2 ;;
esac
root=$(cd "$(dirname "$0")" && pwd)/$policy.pem
[ -f "$root" ] || { echo "no $root: SignPath's certificate for $policy, in PEM" >&2; exit 2; }
said=$(mktemp)
trap 'rm -f "$said"' EXIT
for file; do
    bad() { echo "$file: $1" >&2; cat "$said" >&2; exit 1; }
    # the timestamp's own chain is another's, and its root is not in the signature
    osslsigncode verify -in "$file" -CAfile "$root" -ignore-timestamp >"$said" 2>&1 || bad "not signed, or not by $policy's"
    # the first it names: the chain's others come after
    signer=$(awk '/Signer #0/ { s = 1 } s && sub(/^[ \t]*Subject: */, "") { print; exit }' "$said")
    [ -n "$signer" ] || bad "signed by nobody"
    if [ "$policy" = release-signing ]; then
        [[ $signer =~ (^|[/,])CN=SignPath\ Foundation([/,]|$) ]] || bad "signed by $signer"
        # without one the signature ends with the certificate
        grep -q 'Timestamp time:' "$said" || bad "no timestamp"
    fi
    echo "$(basename "$file"): signed by $signer"
done

# sourced: the versions of a macOS build. TEST: a test build's number, BETA: a beta's, as mac/tools/package.sh --test and
# --beta; neither, a release.
# YOUMO_SHOWN: as the settings program says it, 0.8.1-test.2 or 0.8.1-beta.1. YOUMO_NUMBERS: as macOS compares it, as
# Windows' (win/setup's version.rs): a release (0.8.1.1000) above its betas (0.8.1.501), those above its tests (0.8.1.2);
# YOUMO_BUILD (ios/tools/version.sh) ends the same way.
[[ -z "${TEST:-}" || -z "${BETA:-}" ]] || { echo "a test or a beta, not both" >&2; exit 1; }
[[ ${TEST:-1} =~ ^[1-9][0-9]{0,2}$ && ${TEST:-1} -lt 500 && ${BETA:-1} =~ ^[1-9][0-9]{0,2}$ && ${BETA:-1} -lt 500 ]] ||
  { echo "a test's or a beta's number is from 1 to 499" >&2; exit 1; }
BUILD=${TEST:-${BETA:+$((500 + BETA))}}
BUILD=${BUILD:-1000}
. "$(dirname "${BASH_SOURCE[0]}")/../../ios/tools/version.sh"
YOUMO_SHOWN=$YOUMO_VERSION${TEST:+-test.$TEST}${BETA:+-beta.$BETA}
YOUMO_NUMBERS=$YOUMO_VERSION.$BUILD
# the two Info.plists' LSMinimumSystemVersion
YOUMO_LEAST_MACOS=$(plutil -extract LSMinimumSystemVersion raw "$(dirname "${BASH_SOURCE[0]}")/../App/Info.plist")

# sourced: the versions of a macOS build. TEST: a test build's number, as mac/tools/package.sh --test; none, a release.
# YOUMO_SHOWN: as the settings program says it, 0.8.1-test.2. YOUMO_NUMBERS: as macOS compares it, 0.8.1.2, a release's
# (0.8.1.1000) above each of its tests'; YOUMO_BUILD (ios/tools/version.sh) ends the same way.
BUILD=${TEST:-1000}
. "$(dirname "${BASH_SOURCE[0]}")/../../ios/tools/version.sh"
YOUMO_SHOWN=$YOUMO_VERSION${TEST:+-test.$TEST}
YOUMO_NUMBERS=$YOUMO_VERSION.$BUILD
# the two Info.plists' LSMinimumSystemVersion
YOUMO_LEAST_MACOS=$(plutil -extract LSMinimumSystemVersion raw "$(dirname "${BASH_SOURCE[0]}")/../App/Info.plist")

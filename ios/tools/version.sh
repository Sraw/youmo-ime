# sourced: YOUMO_VERSION and YOUMO_BUILD of Versions.kt, the project's one place; a v<x.y.z> tag on HEAD has to say the same.
# The build number is Versions.kt's version code (0.7.3: 615), with BUILD after it (default 0): the App Store takes
# no number twice, so another upload of a version raises BUILD.
_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
YOUMO_VERSION=$(sed -n 's/.*const val baseVersionName = "\([0-9.]*\)".*/\1/p' "$_root/build-logic/convention/src/main/kotlin/Versions.kt")
[[ $YOUMO_VERSION =~ ^([0-9]+)\.([0-9]{1,2})\.([0-9]{1,2})$ ]] || { echo "no version in Versions.kt" >&2; exit 1; }
# Versions.versionCodeOf
YOUMO_BUILD=$((12 + 10#${BASH_REMATCH[1]} * 10000 + (10#${BASH_REMATCH[2]} - 1) * 100 + 10#${BASH_REMATCH[3]})).${BUILD:-0}
# "v<x.y.z>" where HEAD has such a tag
YOUMO_TAG=$(git -C "$_root" tag --points-at HEAD 2>/dev/null | grep -xE 'v[0-9]+\.[0-9]+\.[0-9]+' || true)
[ -z "$YOUMO_TAG" ] || [ "$YOUMO_TAG" = "v$YOUMO_VERSION" ] ||
  { echo "built at $YOUMO_TAG with $YOUMO_VERSION in Versions.kt: raise baseVersionName" >&2; exit 1; }
# the tag of the source an upload is built from, one an upload; empty where HEAD has not got it. 关于's 源代码 leads to it
YOUMO_SOURCE_WANTED=ios-v$YOUMO_VERSION-$YOUMO_BUILD
YOUMO_SOURCE_TAG=$(git -C "$_root" tag --points-at HEAD 2>/dev/null | grep -xF "$YOUMO_SOURCE_WANTED" || true)
[[ ${BUILD:-0} =~ ^[0-9]+$ ]] || { echo "BUILD is a number, not $BUILD" >&2; exit 1; }
# 关于's: the commit and its time, as Android's BuildConfig; the data releases the Android build pins, which the text pack is
# made of, the words' first two (whose age the home page goes by)
YOUMO_COMMIT=$(git -C "$_root" rev-parse HEAD 2>/dev/null || echo N/A)
YOUMO_COMMIT_TIME=$(git -C "$_root" log -1 --format=%ct 2>/dev/null || date +%s)
YOUMO_DATA=
for _pin in LM_RELEASE WORDS_RELEASE MODELS_RELEASE ENGLISH_RELEASE; do
  _tag=$(sed -n "s/.*const val $_pin = \"\([^\"]*\)\".*/\1/p" "$_root/build-logic/convention/src/main/kotlin/EngineDataPlugin.kt")
  [ -n "$_tag" ] || { echo "EngineDataPlugin.kt has no $_pin" >&2; exit 1; }
  YOUMO_DATA="$YOUMO_DATA${YOUMO_DATA:+, }$_tag"
done
export YOUMO_VERSION YOUMO_BUILD YOUMO_SOURCE_TAG YOUMO_COMMIT YOUMO_COMMIT_TIME YOUMO_DATA

#!/bin/bash
# What youmo-voice recognizes with on Windows x64, win/target/voice-native/youmo_voice.lib, linked into it, made on a Mac
# or on Linux: sherpa-onnx's C door, Fun-ASR's runtime and the polish tagger behind harmony/voice/door.h's one table, with the
# onnxruntime that win/tools/build-ort.sh made. A second run of the same sources builds what is missing, one of others all of it. The work stays in win/target/voice-native.
# ORT: the folder of that finished onnxruntime (onnxruntime.lib and include/), taken by its checksum (default: the main
# checkout's dev/archive/win-voice/, which is kept and not in git). Lost, or of other sources than these: build-ort.sh makes
# it anew, and prints the checksums to write here. ORT=new: made first, where nothing was kept.
# SILERO: silero_vad.ort as harmony/tools/build-voice.sh makes it (default: harmony/.voice's), taken by its checksum.
# SILERO=new: made first, by harmony/tools/silero.sh.
# LLVM: the bin folder of an LLVM 22.1.0 (default: fetched, 1.5 GB). XWIN: the Windows SDK (default: cargo-xwin's, there
# after any build of win/). CMAKE: a cmake with ninja beside it (default: the Android SDK's). JOBS: compiles at once (6).
set -euo pipefail
# shellcheck source=win/tools/voice/tools.sh
. "$(dirname "$0")/voice/tools.sh"
silero=${SILERO:-$repo/harmony/.voice/silero_vad.ort}
silero_sum=6a2a61b5ef69eb40179821f5f49818161266dfc3cf2593f93afa4a1299c09a81
if [ "$silero" = new ]; then
  "$repo/harmony/tools/silero.sh" "$work/silero"
  silero=$work/silero/silero_vad.ort
  silero_sum=$(shasum -a 256 <"$silero" | cut -d' ' -f1)
fi
[ -f "$silero" ] || { echo "no $silero: set SILERO" >&2; exit 1; }
echo "$silero_sum  $silero" | shasum -a 256 -c -s ||
  { echo "$silero: not the pinned SHA-256" >&2; exit 1; }
ORT=${ORT:-$(dirname "$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)")/dev/archive/win-voice/onnxruntime-1.32.0-x64}
# sources that make the kept one (but for the time and the folder it was made in, which its objects name), and it and its headers
ort_from=97d45ac87d354d01736e09c72b6283b78b2a8e6b4205cbe4555801a69946b21d
ort_is="a0ff3fceae4d75b75eb36bb29d6510b4e0e822cbf596a9300e23a35d0d1a94c0 ce53e7ff3e8bfd494098184cb9528fd529c18d87438d3be4d106add0d5f6cdae"
if [ "$ORT" = new ]; then
  ORT=$work/ort-made
  rm -rf "$ORT"
  "$win/tools/build-ort.sh" "$ORT"
  ort_from=$(ort_sources) ort_is=$(ort_sums "$ORT")
fi
[ -f "$ORT/onnxruntime.lib" ] || { echo "no $ORT: set ORT, the folder build-ort.sh made" >&2; exit 1; }
rm -f "$work/sources.txt"
made=$(voice_sources)
# llama.cpp's and simple-sentencepiece's sources are patched where they were unpacked, and a library no longer made would
# still be taken
[ "$(cat "$work/from.txt" 2>/dev/null)" = "$made" ] || rm -rf "${work:?}/sherpa" "${work:?}/funasr"
echo "$made" >"$work/from.txt"
[ "$(ort_sources)" = "$ort_from" ] ||
  { echo "onnxruntime's sources are not those the kept one was made of: win/tools/build-ort.sh" >&2; exit 1; }
# only what is looked at: a stray file in include/ could stand in for one of the C++ library's
fresh lib/include
cp "$ORT"/include/*.h "$work/lib/include/"
cp "$ORT/onnxruntime.lib" "$work/lib/"
[ "$(ort_sums "$work/lib")" = "$ort_is" ] ||
  { echo "$ORT: not the onnxruntime this was tried with" >&2; exit 1; }

unix="-D_USE_MATH_DEFINES -DNOMINMAX -DWIN32_LEAN_AND_MEAN -D_CRT_SECURE_NO_WARNINGS -D_CRT_NONSTDC_NO_DEPRECATE"
unix+=" /imsvc $win/tools/voice/unix"
more=$unix SHERPA_ONNXRUNTIME_INCLUDE_DIR=$work/lib/include SHERPA_ONNXRUNTIME_LIB_DIR=$work/lib \
  configure sherpa "$repo/lib/sherpa-onnx/src/main/cpp" -DBUILD_SHARED_LIBS=OFF \
  -Dlocation_onnxruntime_lib2="$work/lib/onnxruntime.lib" \
  -DSHERPA_ONNX_USE_PRE_INSTALLED_ONNXRUNTIME_IF_AVAILABLE=ON -DSHERPA_ONNX_ENABLE_C_API=ON \
  -DSHERPA_ONNX_ENABLE_JNI=OFF -DSHERPA_ONNX_ENABLE_BINARY=OFF -DSHERPA_ONNX_ENABLE_CHECK=OFF
compile sherpa sherpa-onnx-c-api

more=$unix configure funasr "$repo/lib/funasr/src/main/cpp"
compile funasr funasr-core

include=()
for name in crt/include sdk/include/ucrt sdk/include/um sdk/include/shared; do include+=(/imsvc "$XWIN/$name"); done
# shellcheck disable=SC2086
"$LLVM/clang-cl" --target=x86_64-pc-windows-msvc /nologo /std:c++17 /O2 /MT /EHsc $flags $unix "${include[@]}" \
  /imsvc "$work/lib/include" "-I$repo/lib/sherpa-onnx/src/main/cpp" "-I$repo/lib/funasr/src/main/cpp" \
  /c "/Fo$work/door.obj" -- "$repo/harmony/voice/door.cpp"
llama=$work/funasr/_deps/llama_cpp-build
"$LLVM/llvm-lib" /nologo "/out:$work/youmo_voice.lib" "$work/door.obj" "$work"/sherpa/lib/*.lib "$work/funasr/funasr-core.lib" \
  "$llama/src/llama.lib" "$llama"/ggml/src/*.lib "$work/lib/onnxruntime.lib"
# what is recognized is told to nobody: not to Windows' event tracing, and nothing in it reaches the network
"$LLVM/llvm-readobj" --symbols "$work/youmo_voice.lib" >"$work/symbols.txt" 2>/dev/null
if grep -E 'Name: __imp_(Event(Write|Register)|WinHttp|Internet(Open|Connect)|WSA|socket|connect|send)' "$work/symbols.txt" | sort -u; then
  echo "the library tells something, by the above" >&2
  exit 1
fi
rm "${work:?}/symbols.txt"
command ls -l "$work/youmo_voice.lib"
cp "$silero" "$work/silero_vad.ort"
[ "$(voice_sources)" = "$made" ] || { echo "the sources changed meanwhile" >&2; exit 1; }
# what stage-release.sh looks at before it takes them
{ echo "$made"; (cd "$work" && shasum -a 256 youmo_voice.lib silero_vad.ort); } >"$work/sources.txt"

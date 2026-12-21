# sherpa-onnx, vendored

The speech recognizer of voice input (its models are the voice pack's): [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx)
(k2-fsa, Apache-2.0, `src/main/cpp/LICENSE`), built from source by this module instead of taken as
upstream's AAR, so that it is ours to change.

- **Upstream:** v2.0.4 (4d40f91; v1.13.8 until 0.8.0). Of it, `src/main/cpp` holds the top `CMakeLists.txt`,
  `cmake/`, `LICENSE`, and of `sherpa-onnx/` the `CMakeLists.txt`, `csrc/`, `jni/` and
  `kotlin-api/`, and `c-api/`'s `c-api.h`, `c-api.cc` and `CMakeLists.txt` (for HarmonyOS).
- **Ours:** what differs from that tag, less the files in `upstream-removed.txt`. 2.0.4 came in merged with our changes
  in one commit, so compare with a checkout of the tag:
  `git diff --no-index --diff-filter=M <sherpa-onnx at v2.0.4>/sherpa-onnx lib/sherpa-onnx/src/main/cpp/sherpa-onnx`.
- **Built:** by the module's CMake build (`build.gradle.kts`), recognizer, VAD and JNI only, no
  speech synthesis; for HarmonyOS by `harmony/tools/build-voice.sh`, recognizer, VAD and the C door below, statically
  into `libyoumo_voice.so`. CMake downloads onnxruntime's Android libraries and the small dependencies
  (kaldi-native-fbank, kaldi-decoder, kaldifst, kissfft, simple-sentencepiece, utf8proc, eigen, json), each SHA-256 checked by
  its `cmake/*.cmake`. kaldifst brings openfst with it.
  Each of them is credited on the app's licences page (`VoiceFeature.credits`, app `input/voice/`):
  a dependency added or updated here is changed there too. The app depends on the module
  (one APK since 0.6.0; without the voice pack it is never loaded).

## What we changed

The app uses only the streaming recognizer (`OnlineRecognizer`, 0.6.0's). The offline one is kept in
`csrc/` only for `host-eval.sh`'s `sherpa-onnx-offline` (voice-eval); its JNI and Kotlin API, and the
wave reader's, are gone (0.6.1, "What we removed"), so the JNI library does not link it. A change
need only be made to the streaming recognizer; the changes below that predate 0.6.1 are in both.

- **Blocked phrases:** `CreateStream(hotwords, blocked)` (Kotlin `createStream(hotwords, blocked)`):
  a transducer's modified beam search does not let a hypothesis complete any of them
  (`ContextGraph::CompletingTokens`), so the next best is written instead. Streaming, a phrase is
  matched within a segment: an endpoint's `Reset` puts every hypothesis back at the graph's root.
- **N-best:** the results' `nbest` and `nbestScores`, the beam's hypotheses best first (in
  `AsJsonString` too). The app ranks them again with its pinyin model (`VoiceRerank`). Streaming,
  `GetResult` gives the n-best so far, at any time, each token sequence once (the app's `VoiceRerank` makes texts distinct; after an endpoint, hypotheses
  that differed only before it can write the next segment alike), none before anything is heard.
  At an endpoint each carried hypothesis's log prob is taken less the best's, so a segment's
  scores and its best (ranked by log prob over length) are its own; upstream's divided the earlier
  segments' sum by the new one's length, which favoured longer hypotheses.
  Unlike upstream, the new segment's beam also holds the blank hypothesis at 0, level with the best
  carried one (upstream's was far ahead of them all).
- **Unfinished hotwords:** a hypothesis that ends inside a hotword it has not finished gets back none of
  its bonus, as the offline decoder's `ContextGraph::Finalize` takes it at the end of its search
  (`FinalizedLogProb`, `context-graph.h`): the streaming decoder never ends one, so a hotword's prefix
  kept what it had added. `StripLeadingBlanks` ranks the n-best and scores it so, and an endpoint's
  `Reset` carries each hypothesis so. The beam itself is searched as upstream's, a prefix's bonus
  helping the hotword on while it is spoken, and on purpose an endpoint and its trailing blanks still
  follow the beam's own best, not finalized. 酒店 begins seven of the pack's hotwords (酒店管理…) and
  was 3.0 up on 九键 when the segment ended there.
- **Reduplicated hotwords:** a hotword finished again right after itself gains nothing the second
  time (`ContextGraph::ForwardOnce`, the streaming modified beam search's step): not strict, a
  finished hotword takes the walk back to the root, so 方方 was paid again for each extra pair and an
  added 方方 made 我想芳芳 我想方方方方 (n-best 1.58 over 我想方方 1.37). Apart, it counts each time.
  Another hotword right after still counts: the graph has tokens, not readings, so it cannot tell
  方方芳芳 heard for 芳芳 from two names said in a row (with both added, 我想芳芳 stays, 方方芳芳
  third at 1.27 against 1.59).
- **Hotwords graph:** `CreateStream(hotwords)` keeps the graph of the last hotwords it was given and
  returns it again for the same ones, rather than building the pack's hotwords into a new graph for
  each stream. The user's words are not written to the log, where upstream's streaming recognizer
  wrote them on an encoding error.
- **Models mapped in place:** a transducer model in onnxruntime's ORT format (`.ort`) loaded from
  the Android assets is not copied: its asset stays open, mapped from the APK (stored uncompressed),
  and onnxruntime reads its weights where they lie (`session.use_ort_model_bytes_directly`,
  `use_ort_model_bytes_for_initializers`). Prepacking copies the weights, so it is off
  (`session.disable_prepacking`; with it on, onnxruntime crashes on bytes used in place). On redroid,
  `VoiceEngineTest`'s native heap fell from 550 to 325 MB (median), 749 to 520 MB at the peak, and the
  tests ran in 15 s rather than 20. The ORT files are the release `voice-models-*`
  (`VoiceDataPlugin`); converted for x86 they give the evaluation sets' error rates exactly, and on
  arm64 (onnxruntime 1.28 under qemu, as Neoverse N1 and N2) the ARM files' outputs equal the ONNX
  models', prepacked or not. Streaming (`online-zipformer2-transducer-model.cc`), each of the
  three models has its own options, so each mapped one gets a copy of its own. Loaded by path (a
  resource pack's file, 0.6.0), an `.ort` model is mapped the same way (`mapped-file.cc`); one that
  cannot be mapped throws, and `OnlineRecognizer_newFromFile` (under `SafeJNI`) hands Java a
  `RuntimeException`, which voice input catches (it says it cannot load), where `SHERPA_ONNX_EXIT`
  ended the keyboard's process.
- **Errors throw:** `SHERPA_ONNX_EXIT` (`csrc/macros.h`) throws `std::runtime_error` rather than
  calling `_Exit`, so every other check on the load path (a metadata key missing, a `tokens.txt` line
  that is not `token id`, silero's checks) is a `RuntimeException` too: the JNI entry points that
  make a model (`OnlineRecognizer_newFromFile`, `Vad_newFromFile`, `Vad_newFromAsset`) and those that run one are under
  `SafeJNI`. A host tool's `main` ends on it uncaught, as it ended before. In a `noexcept` function
  it would still end the process (`std::terminate`), as `_Exit` did.

- **The C door:** HarmonyOS's voice reaches the recognizer and the VAD through C (`SHERPA_ONNX_ENABLE_C_API`).
  `c-api/c-api.{h,cc}` are upstream's trimmed to the streaming recognizer and the VAD; `c-api/youmo-c-api.{h,cc}` is
  ours over them and the handles they make (`c-api-objects.h`): every call catches what C++ throws and returns NULL
  or a negative number, the message in `YoumoSherpaLastError` (as upstream's #4044 later did for its own entry
  points); a stream takes hotwords and blocked phrases as the JNI's `createStream`/`createStreamWithBlocked` do
  (so the graph cache above holds); a result carries the n-best and its scores as the JNI's does; the VAD loads from
  bytes (`YoumoSherpaCreateVadFromBytes`: HarmonyOS reads silero from the HAP's rawfile) through the same template
  constructors the Android asset manager's path takes (`ModelBytes`, `csrc/file-utils.h`). `host-check.sh` holds the
  door to the JNI on recorded speech. `YoumoSherpaOnThreadStart` (`SetSessionThreadStart`, `csrc/session.h`) has each
  helper thread of the sessions made next run a function as it starts, for HarmonyOS to set its QoS: the basic pack's
  load for a talk and 测速 both set it (`ffi-ohos/src/voice_models.rs`); with none
  set, as always on Android and iOS, onnxruntime makes its threads itself.
- **OpenFst's lookahead and n-gram extensions:** off (`cmake/openfst.cmake`); upstream 2.0 links them whole for vosk's
  graphs, 320 KB of the JNI library, and the app loads no graph file.
- **Hotwords with an unknown token:** upstream 2.0 drops every hotword when one encodes to `<unk>`, and logs that line,
  which may be the user's words; `EncodeHotwords` (`csrc/utils.cc`) takes them as 1.13.8 did.
- **Leading punctuation:** upstream 2.0 takes a segment's leading punctuation off `text` (not off the n-best) unless the
  stream's option `keep_leading_punct` is set; here it is kept by default, for the app joins segments and takes `text`
  as the first of `nbest`.
- **Threads:** upstream 2.0 caps a session's threads at the CPUs the process may run on as it loads, few for a keyboard
  in the background; `csrc/session.cc` uses what the app asks for.

Each change is marked `youmo` in the source, except the deletions under "What we removed". Their C++ unit tests run on this machine with
`lib/sherpa-onnx/host-test.sh`; the app's `VoiceEngineTest` covers them through the JNI.
`lib/sherpa-onnx/host-eval.sh` builds `sherpa-onnx-offline` and `sherpa-onnx` (streaming, with
`--blocked`) for this machine, to evaluate the recognizers on the app's code without a phone (both set `ORT_DISABLE_TELEMETRY`: the
official onnxruntime builds for a computer send usage records to Microsoft unless told not to), on the app's onnxruntime version
(`cmake/onnxruntime-linux-x86_64.cmake`, kept with the Android files).

## What we removed

What our builds never use is deleted, so that it is neither read nor compiled: every file listed in
`upstream-removed.txt` (relative to `src/main/cpp`), and the `CMakeLists.txt` entries naming them.
Layer A is what no build of ours compiled at all (speech synthesis, speaker diarization, the NPU
backends, the tests and programs other than `sherpa-onnx-offline` and `sherpa-onnx`, the Kotlin API
of the rest).
Layer B is what was compiled but never ran: every recognizer but the offline transducer (with its
greedy and modified beam search, hotwords' context graph and LM rescoring) and the streaming
zipformer2 transducer (greedy and modified beam search, hotwords, endpoints; no LM, no whisper
features), ten-vad, and the JNI of the rest. So `OfflineRecognizerImpl::Create` makes a transducer
recognizer or stops, `OnlineRecognizerImpl::Create` a zipformer2 transducer (an online LM or
another model family stops it), `OfflineModelConfig` and the Kotlin `OnlineModelConfig` hold only
the transducer's fields (the C++ `OnlineModelConfig` keeps upstream's others, unread), and
`VadModelConfig` only silero's; the JNI reads no more than those, except the transducer's QNN fields (`QnnConfig`,
`csrc/qnn-config.cc`, the JNI's three QNN strings and `prependAdspLibraryPath`): they are part of
upstream's transducer config, so they stay to keep its diff small, and are inert since `Validate`
refuses the `qnn` provider. The recognizer's JNI `newFromAsset` and `prependAdspLibraryPath` have no
Kotlin declaration (the app reads the recognizer's models from files and runs no QNN); they stay, exported, for the same small diff.
The VAD's `newFromAsset` keeps upstream's Kotlin (`Vad(assetManager, config)`): the app's silero VAD is the APK's asset. An empty `model_type` is taken as a transducer without reading the
encoder's metadata, as upstream did to choose among families: a non-transducer model with no
`model_type` fails late rather than at `Create`.
Layer C is the build options that would now configure a broken build: speech synthesis, speaker
diarization, the NPUs, WASM, Python, upstream's C API (ours above is back), websocket, PortAudio, ALSA and the tests are gone
from the `CMakeLists.txt` files, with the leftover NPU headers and the `cmake/` files that fetched
their dependencies. What stays: `BINARY` (for `sherpa-onnx-offline` and `sherpa-onnx`), `JNI`, `CHECK`, the
onnxruntime choices (`GPU`, `DIRECTML`, `SPACEMIT`, static or shared) and the sanitizer. Branches on the
removed options left in dependency `.cmake` files and `csrc/macros.h` are kept on purpose: they are dead,
and leaving them keeps the next upstream diff small.

## Updating upstream

Merge each vendored file three ways (the old tag, ours, the new tag: `git merge-file`), take the new files our roots
below need, and add the others to `upstream-removed.txt`. The `CMakeLists.txt` changes are among ours.

`csrc/CMakeLists.txt` lists its sources itself (`set(sources …)`), so upstream's edits to its list never
reach us. To sort the new release's files:

1. The roots are the `.cc` files in `jni/CMakeLists.txt`, `csrc/sherpa-onnx-offline.cc`, `csrc/sherpa-onnx.cc` and the
   sources `host-test.sh` compiles. What they `#include`, followed transitively, is the kept header set;
   a kept header's `.cc` is a kept source.
2. A `.cc` with no header of its own (`log.cc` was one) is not found that way: check each new one by hand
   with `grep` for the functions it defines.
3. Every `.cc` under `sherpa-onnx/` then goes either into `csrc/CMakeLists.txt` `set(sources …)` or into
   `upstream-removed.txt`. This lists the ones in neither:

   ```
   cd src/main/cpp && for f in $(find sherpa-onnx -name '*.cc'); do
     b=$(basename $f | sed 's/\./\\./g')
     grep -qE "(^|[[:space:]/\"(])$b([[:space:]\")]|$)" sherpa-onnx/*/CMakeLists.txt ../../../host-test.sh ||
       grep -qxF "$f" ../../../upstream-removed.txt ||
       awk -v f="$f" '/\/$/ && index(f, $0) == 1 { m = 1 } END { exit !m }' ../../../upstream-removed.txt ||
       echo "$f"; done
   ```
   The name is matched whole (`model.cc` is not `vad-model.cc`), and a listed directory (an entry
   ending in `/`) covers every file under it.
4. Build `host-test.sh`, `host-eval.sh` and an APK: the Android link uses `--no-undefined`, so a kept file
   calling into a deleted one fails there rather than on the phone.

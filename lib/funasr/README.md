# Fun-ASR runtime, vendored

The enhanced voice pack's recognizer: Fun-ASR-Nano (a SAN-M encoder and adaptor, then Qwen3-0.6B) on
llama.cpp/ggml, CPU only. The model is the pack's; this module is the runtime and its JNI (`FunAsr`).

- **Upstream:** Fun-ASR's `runtime/llama.cpp` at 5df2b86 (Apache-2.0, `src/main/cpp/funasr/LICENSE`):
  the commit "Fun voice: vendor Fun-ASR runtime/llama.cpp 5df2b86, unmodified" added its
  `funasr-cli.cpp`, `funasr-encoder/` and `funasr_audio.h` as they were.
- **Ours:** every later commit touching `src/main/cpp`. The command-line program became the library
  (`funasr/fa*.cpp`, C interface `fa.h`) and `tools/fa-replay.cpp`, the host tool replaying wav lists
  as funasr-cli did; `funasr-encoder/` and `funasr_audio.h` went (the encoder is in `fa-encoder.cpp`,
  audio comes from the app as 16 kHz float samples).
- **llama.cpp:** not vendored. `src/main/cpp/cmake/llama-cpp.cmake` downloads its archive at
  8086439a, SHA-256 checked (MIT, `src/main/cpp/LICENSE-llama.cpp`). Credited on the app's licences
  page with Fun-ASR's runtime: a version changed here is changed there too.
- **KleidiAI:** Arm's matmul kernels, built into both CPU backends (`FA_KLEIDIAI`, on): the archive at the
  version this ggml names, v1.24.0, SHA-256 checked (Apache-2.0), credited on the licences page beside llama.cpp.
  ggml compiles its files in every variant with the last one's options (armv9.2's SVE and SME); `llama-cpp.cmake`
  patches that to each variant's own, and the build fails if a shipped backend has an SVE or SME instruction
  (`cmake/no-sve.cmake`, llvm-objdump; a disassembly it reads no instruction line of fails too, as a new objdump's
  format would pass everything).
- **Built:** arm64 only. `libfunasr-jni`, `libllama`, `libggml`, `libggml-base` at plain armv8-a, and
  two CPU backends ggml chooses between at `fa_open` by the phone's features
  (`libggml-cpu-android_armv8.2_2`: dotprod and fp16; `_armv8.6_1`: i8mm too). A phone without them
  loads the libraries but `fa_cpu_missing()` is not 0. ggml's other variants are left out of the build
  (`llama-cpp.cmake`): NDK r30's clang crashes on the armv9 ones' SVE2 code (`ggml_gemm_q8_0_4x8_q8_0`). An x86_64 build has no Fun voice.
  HarmonyOS (`harmony/tools/build-voice.sh`): static, into `libyoumo_voice.so`, with one CPU backend linked in
  (`FA_OHOS_ARCH`, armv8.2-a with dotprod and fp16), since ggml chooses variants only on Linux and Android and loads
  them only as shared libraries; i8mm's faster kernels wait for a phone that shows it has them.

## What we changed

- **One process, many calls:** a context (`fa_open`) holds the encoder, the LLM and one ggml thread
  pool both use, on the cores asked for; the fixed prompt's KV entries stay between calls.
- **Pseudo-streaming:** `fa_tick` decodes the part heard so far after the last result less its last
  `keep` tokens, those tokens checked as a draft (K=6) instead of decoded one by one; the cap is
  4 + 8 a second less the prefix. `fa_decode_whole` decodes a block alone, the streamed text its
  draft (K=8). Greedy either way: a draft changes how many decodes, not which tokens (ggml's sums can
  differ in order, so a few texts differ by a character).
- **Loop cut:** only when the cap was hit and a repeat runs to the end, cut to two copies, never into
  the prefix; upstream's also cut real repeats (「对对对…」) with speech after them.
- **Encoder weights** in the CPU backend's repack buffer (Q8_0 to the i8mm/dotprod layouts), as
  llama.cpp's own weights are: the encoder about twice as fast. KleidiAI's buffer where the backend has it:
  it requantizes each weight row to one scale, ~25% faster again with i8mm (blk12 CER 5.46 → 5.52, as many
  clips better as a rounding change moves), and the tensors are set from `fa_open`'s threads (four at most, all but
  the caller's on its cores), its requantizing being the load's slowest part. ggml has no Q8_0 layout for x86, nor for ARM without dotprod: the
  encoder's weights stay as they are there. The LLM's Q4_K stays in ggml's repack (KleidiAI has Q4_0 and Q8_0 only).
- **Repacked weights' pages given back** (`cmake/llama-cpp.cmake` patches llama.cpp's loader, Linux only): a tensor the
  CPU's repack copies out of the mapping has its pages `madvise(MADV_DONTNEED)`; a tied tensor reading the same bytes
  faults them back in. On an i8mm emulator (20 blk12 blocks) the file pages at the peak went 306 → 53 MB, the texts
  the same. macOS does not drop file pages so, and the Mac's RSS stays.
- **Context:** 512 tokens (a 40 s seam with its prefix and the cap fits): the F16 KV cache ~58 MB resident against ~117 MB
  at 1024. A Q8_0 KV would take 27 MB less, but on blk12 it wrote worse text (CER 5.46 → 5.51, 59 of 793 blocks
  changed) and on the 6T it was no faster. The hotword list takes what room the call leaves it (`hot_room`) after the
  audio, the suffix and prefix, the draft in flight and the cap (`call_tokens`): 128 tokens is its most, not its share,
  and the list is cut first. A seam's prefix too long for the batch or the context loses its start (`prefix_over`: it
  is only the model's context). A call still over the context is logged (`fa: N tokens over the context`), its text may
  stop short; one that has no room for a single token is `FA_ERROR`, not an empty text.
- **Threads' ids** (`fa_threads`): the Linux tids of the caller and the pool's workers (made at `fa_open`, kept till
  `fa_close`), each written by its own thread in a one-node graph of a custom op, so ggml's pool struct is not read;
  the app gives them to Android's ADPF. Nothing on macOS. `fa_on_threads` runs a function on each the same way, for what
  only a thread itself may set (HarmonyOS's 测速: its QoS).
- **Abort:** `fa_abort` from any thread; the running call returns `FA_ABORTED` at ggml's next graph
  node, and so does any call started before `fa_reset_abort`, which the caller makes before each call under the
  lock it aborts under: no abort is lost before a call starts, nor lands on the next.
- **Hotwords** (`fa_decode_whole`): the user's words, in FunASRNano's context prompt (`热词列表：[a, b]`, its
  upstream wording), its last words left out past 128 tokens. The prompt in the KV is kept as tokens: the next call decodes only from where its prompt
  differs (the system turn stays; with no words, the fixed prompt as before, its text unchanged). On the Mac (4
  threads) the list costs ~23 ms of prefill a block (29 → 52 ms, 12 blk12 blocks; ~47 tokens and the words), and the
  texts are funasr-cli-ctx's with the same list (11 of 12 to the character). All 594 blocks of the ctx eval's S5 lists:
  CER 5.43 → 5.30 (funasr-cli-ctx 5.42 → 5.24), 354 → 367 ms a block.
- **Seams** (`fa_decode_seam`): a block decoded with the untyped end of the block before, the audio from that
  block's start and what is typed of it as a forced prefix in the assistant turn (fun-test1-issues.md §6.5, Bs): the
  text goes on from the prefix and leaves it out, the loop cut never reaches into it; the cap is a tick's, 4 + 8 a second
  less the prefix; hotwords, banned phrases, the draft and the abort as `fa_decode_whole`.
  On the Mac (4 threads, training running beside it), 80 seams of fun-test1's eval (22.4 s of audio): 918 ms against
  528 ms for the block alone (+391 ms, p90 +644), most of it encoding the earlier block's audio again; the texts are
  the tracer's Bs (60 of 60 to the character).
- **Banned phrases** (`fa_decode_whole`): the first token of each, alone and after a space, is never picked.
  In a sentence BPE may still spell a phrase with other tokens (its first character merged with the one before);
  `youmo-voice` then takes it out (`blocking::deleted`, `lib/engine-rs/voice`).

## Tests

- `host-test.sh`: the unit tests (`fa-test.cpp`, googletest): loop cut, UTF-8, the caps and the context's budget,
  draft verification against a fake model, weight loading (short read, failed job, a worker's throw, core pinning);
  then `no-sve.cmake` against `src/test/no-sve/`'s disassemblies (every SVE/SME form caught, NEON passed, a listing
  without objdump's tabs refused). No model; CI runs it.
- `fa-replay --seam`: each line `wav<TAB>from<TAB>to<TAB>prefix[<TAB>hotwords]`, the samples [from, to) by `fa_decode_seam`;
  checks the context's streamed text is left as it was.
- `fa-replay --hot`: whole blocks with the list's second field as their hotwords (voice-eval's `ctx/lists/*.lst`).
- `host-golden.sh`: with the model, on a Mac, against funasr-cli built from its own sources on the same
  ggml: drafts off, every text the same to the character; drafts on, the differences and CER; abort; a seam whose
  prefix is over the batch (`seam-long`); an encoder pack with a hyperparameter of another type (`badpack`).

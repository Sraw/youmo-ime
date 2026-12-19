// sherpa-onnx/c-api/youmo-c-api.h
//
// youmo: the C door HarmonyOS's voice goes through, over c-api.h and the
// handles it makes: what the app's JNI does that upstream's C API does not
// (blocked phrases, the n-best, the VAD read from bytes), and no C++ exception
// out of any call. A call that throws returns NULL, a negative number or 0 as
// said below, and YoumoSherpaLastError() says why.

#ifndef SHERPA_ONNX_C_API_YOUMO_C_API_H_
#define SHERPA_ONNX_C_API_YOUMO_C_API_H_

#include <stddef.h>
#include <stdint.h>

#include "sherpa-onnx/c-api/c-api.h"

#ifdef __cplusplus
extern "C" {
#endif

// The message of the calling thread's last failure ("" if none); valid until
// its next call here.
SHERPA_ONNX_API const char *YoumoSherpaLastError(void);

// start is run by each helper thread of the models loaded from now on, as it
// starts; NULL for none, as at first.
SHERPA_ONNX_API void YoumoSherpaOnThreadStart(void (*start)(void));

// What the app's Kotlin config carries (VoiceEngine), so that a binding need not
// lay out upstream's larger structs; 0 or NULL takes upstream's default.
typedef struct YoumoSherpaRecognizerConfig {
  int32_t sample_rate;
  int32_t feature_dim;
  const char *encoder;
  const char *decoder;
  const char *joiner;
  const char *tokens;
  int32_t num_threads;
  const char *modeling_unit;
  const char *bpe_vocab;
  int32_t enable_endpoint;
  float rule1_min_trailing_silence;
  float rule2_min_trailing_silence;
  float rule3_min_utterance_length;
  const char *decoding_method;
  int32_t max_active_paths;
  const char *hotwords_file;
  float hotwords_score;
} YoumoSherpaRecognizerConfig;

// NULL if the config does not validate or a model does not load.
SHERPA_ONNX_API const SherpaOnnxOnlineRecognizer *YoumoSherpaCreateRecognizer(
    const YoumoSherpaRecognizerConfig *config);

SHERPA_ONNX_API void YoumoSherpaDestroyRecognizer(
    const SherpaOnnxOnlineRecognizer *recognizer);

// hotwords and blocked: "/"-separated, NULL or "" for none, as the JNI's
// createStream and createStreamWithBlocked. The recognizer keeps the graph of
// the last hotwords it was given and uses it again for the same ones.
SHERPA_ONNX_API const SherpaOnnxOnlineStream *YoumoSherpaCreateStream(
    const SherpaOnnxOnlineRecognizer *recognizer, const char *hotwords,
    const char *blocked);

SHERPA_ONNX_API void YoumoSherpaDestroyStream(
    const SherpaOnnxOnlineStream *stream);

// 0, or -1 on failure.
SHERPA_ONNX_API int32_t YoumoSherpaAcceptWaveform(
    const SherpaOnnxOnlineStream *stream, int32_t sample_rate,
    const float *samples, int32_t n);

SHERPA_ONNX_API int32_t
YoumoSherpaInputFinished(const SherpaOnnxOnlineStream *stream);

// 1 or 0, -1 on failure.
SHERPA_ONNX_API int32_t
YoumoSherpaIsReady(const SherpaOnnxOnlineRecognizer *recognizer,
                   const SherpaOnnxOnlineStream *stream);

SHERPA_ONNX_API int32_t
YoumoSherpaDecode(const SherpaOnnxOnlineRecognizer *recognizer,
                  const SherpaOnnxOnlineStream *stream);

// 1 or 0, -1 on failure.
SHERPA_ONNX_API int32_t
YoumoSherpaIsEndpoint(const SherpaOnnxOnlineRecognizer *recognizer,
                      const SherpaOnnxOnlineStream *stream);

SHERPA_ONNX_API int32_t
YoumoSherpaReset(const SherpaOnnxOnlineRecognizer *recognizer,
                 const SherpaOnnxOnlineStream *stream);

// What the JNI's getResult hands Kotlin: the text, its tokens and their times,
// and the beam's hypotheses best first with their scores.
typedef struct YoumoSherpaResult {
  const char *text;
  int32_t token_count;
  const char *const *tokens;
  int32_t timestamp_count;
  const float *timestamps;
  int32_t nbest_count;
  const char *const *nbest;
  const float *nbest_scores;
} YoumoSherpaResult;

// NULL on failure; freed by YoumoSherpaDestroyResult.
SHERPA_ONNX_API const YoumoSherpaResult *YoumoSherpaGetResult(
    const SherpaOnnxOnlineRecognizer *recognizer,
    const SherpaOnnxOnlineStream *stream);

SHERPA_ONNX_API void YoumoSherpaDestroyResult(const YoumoSherpaResult *result);

// silero's settings, as YoumoSherpaRecognizerConfig.
typedef struct YoumoSherpaVadConfig {
  const char *model;
  float threshold;
  float min_silence_duration;
  float min_speech_duration;
  int32_t window_size;
  float max_speech_duration;
  int32_t sample_rate;
  int32_t num_threads;
} YoumoSherpaVadConfig;

// The VAD from a model file; NULL if it does not load.
SHERPA_ONNX_API const SherpaOnnxVoiceActivityDetector *YoumoSherpaCreateVad(
    const YoumoSherpaVadConfig *config, float buffer_size_in_seconds);

// The VAD from a model's bytes (copied), as the JNI's newFromAsset reads the
// APK's: config's silero_vad.model only names it.
SHERPA_ONNX_API const SherpaOnnxVoiceActivityDetector *
YoumoSherpaCreateVadFromBytes(const YoumoSherpaVadConfig *config,
                              const void *data, size_t size,
                              float buffer_size_in_seconds);

SHERPA_ONNX_API void YoumoSherpaDestroyVad(
    const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t YoumoSherpaVadAcceptWaveform(
    const SherpaOnnxVoiceActivityDetector *vad, const float *samples,
    int32_t n);

// The model's speech odds of one window; negative on failure.
SHERPA_ONNX_API float YoumoSherpaVadCompute(
    const SherpaOnnxVoiceActivityDetector *vad, const float *samples,
    int32_t n);

// 1 or 0, -1 on failure.
SHERPA_ONNX_API int32_t
YoumoSherpaVadEmpty(const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t
YoumoSherpaVadDetected(const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t
YoumoSherpaVadPop(const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t
YoumoSherpaVadClear(const SherpaOnnxVoiceActivityDetector *vad);

// NULL when empty or on failure; freed by SherpaOnnxDestroySpeechSegment.
SHERPA_ONNX_API const SherpaOnnxSpeechSegment *YoumoSherpaVadFront(
    const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t
YoumoSherpaVadReset(const SherpaOnnxVoiceActivityDetector *vad);

SHERPA_ONNX_API int32_t
YoumoSherpaVadFlush(const SherpaOnnxVoiceActivityDetector *vad);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif  // SHERPA_ONNX_C_API_YOUMO_C_API_H_

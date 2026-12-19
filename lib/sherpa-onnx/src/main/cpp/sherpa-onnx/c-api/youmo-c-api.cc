// sherpa-onnx/c-api/youmo-c-api.cc
//
// youmo: lib/sherpa-onnx/README.md, "The C door"

#include "sherpa-onnx/c-api/youmo-c-api.h"

#include <algorithm>
#include <cstring>
#include <exception>
#include <memory>
#include <string>
#include <vector>

#include "sherpa-onnx/c-api/c-api-objects.h"
#include "sherpa-onnx/csrc/file-utils.h"
#include "sherpa-onnx/csrc/macros.h"
#include "sherpa-onnx/csrc/session.h"

namespace {

thread_local std::string last_error;

// f's value, or fallback with the message kept: a C++ exception out of a C
// call would end the process (upstream's #4044 for its own entry points)
template <typename F, typename T>
T Safe(const char *what, F &&f, T fallback) {
  last_error.clear();
  try {
    return f();
  } catch (const std::exception &e) {
    last_error = std::string(what) + ": " + e.what();
  } catch (...) {
    last_error = std::string(what) + ": unknown exception";
  }
  return fallback;
}

template <typename F>
int32_t SafeDo(const char *what, F &&f) {
  return Safe(
      what,
      [&]() -> int32_t {
        f();
        return 0;
      },
      -1);
}

char *CopyString(const std::string &s) {
  char *p = new char[s.size() + 1];
  std::copy(s.begin(), s.end(), p);
  p[s.size()] = 0;
  return p;
}

const char *const *CopyStrings(const std::vector<std::string> &v) {
  if (v.empty()) return nullptr;
  auto p = new const char *[v.size()];
  for (size_t i = 0; i != v.size(); ++i) p[i] = CopyString(v[i]);
  return p;
}

const float *CopyFloats(const std::vector<float> &v) {
  if (v.empty()) return nullptr;
  auto p = new float[v.size()];
  std::copy(v.begin(), v.end(), p);
  return p;
}

void FreeStrings(const char *const *p, int32_t n) {
  if (!p) return;
  for (int32_t i = 0; i != n; ++i) delete[] p[i];
  delete[] p;
}

SherpaOnnxOnlineRecognizerConfig Upstream(const YoumoSherpaRecognizerConfig &c) {
  SherpaOnnxOnlineRecognizerConfig u;
  std::memset(&u, 0, sizeof(u));
  u.feat_config.sample_rate = c.sample_rate;
  u.feat_config.feature_dim = c.feature_dim;
  u.model_config.transducer.encoder = c.encoder;
  u.model_config.transducer.decoder = c.decoder;
  u.model_config.transducer.joiner = c.joiner;
  u.model_config.tokens = c.tokens;
  u.model_config.num_threads = c.num_threads;
  u.model_config.modeling_unit = c.modeling_unit;
  u.model_config.bpe_vocab = c.bpe_vocab;
  u.enable_endpoint = c.enable_endpoint;
  u.rule1_min_trailing_silence = c.rule1_min_trailing_silence;
  u.rule2_min_trailing_silence = c.rule2_min_trailing_silence;
  u.rule3_min_utterance_length = c.rule3_min_utterance_length;
  u.decoding_method = c.decoding_method;
  u.max_active_paths = c.max_active_paths;
  u.hotwords_file = c.hotwords_file;
  u.hotwords_score = c.hotwords_score;
  return u;
}

SherpaOnnxVadModelConfig Upstream(const YoumoSherpaVadConfig &c) {
  SherpaOnnxVadModelConfig u;
  std::memset(&u, 0, sizeof(u));
  u.silero_vad.model = c.model;
  u.silero_vad.threshold = c.threshold;
  u.silero_vad.min_silence_duration = c.min_silence_duration;
  u.silero_vad.min_speech_duration = c.min_speech_duration;
  u.silero_vad.window_size = c.window_size;
  u.silero_vad.max_speech_duration = c.max_speech_duration;
  u.sample_rate = c.sample_rate;
  u.num_threads = c.num_threads;
  return u;
}

}  // namespace

const char *YoumoSherpaLastError(void) { return last_error.c_str(); }

void YoumoSherpaOnThreadStart(void (*start)(void)) {
  sherpa_onnx::SetSessionThreadStart(start);
}

const SherpaOnnxOnlineRecognizer *YoumoSherpaCreateRecognizer(
    const YoumoSherpaRecognizerConfig *config) {
  return Safe(
      "CreateRecognizer",
      [&]() -> const SherpaOnnxOnlineRecognizer * {
        if (!config) return nullptr;
        auto u = Upstream(*config);
        auto r = SherpaOnnxCreateOnlineRecognizer(&u);
        if (!r) last_error = "CreateRecognizer: errors in the config";
        return r;
      },
      static_cast<const SherpaOnnxOnlineRecognizer *>(nullptr));
}

void YoumoSherpaDestroyRecognizer(
    const SherpaOnnxOnlineRecognizer *recognizer) {
  SherpaOnnxDestroyOnlineRecognizer(recognizer);
}

const SherpaOnnxOnlineStream *YoumoSherpaCreateStream(
    const SherpaOnnxOnlineRecognizer *recognizer, const char *hotwords,
    const char *blocked) {
  return Safe(
      "CreateStream",
      [&]() -> const SherpaOnnxOnlineStream * {
        if (!recognizer) return nullptr;
        std::string h = hotwords ? hotwords : "";
        std::string b = blocked ? blocked : "";
        auto &r = *recognizer->impl;
        // as the JNI: createStreamWithBlocked whenever there are blocked ones
        auto s = !b.empty()   ? r.CreateStream(h, b)
                 : !h.empty() ? r.CreateStream(h)
                              : r.CreateStream();
        return new SherpaOnnxOnlineStream(std::move(s));
      },
      static_cast<const SherpaOnnxOnlineStream *>(nullptr));
}

void YoumoSherpaDestroyStream(const SherpaOnnxOnlineStream *stream) {
  SherpaOnnxDestroyOnlineStream(stream);
}

int32_t YoumoSherpaAcceptWaveform(const SherpaOnnxOnlineStream *stream,
                                  int32_t sample_rate, const float *samples,
                                  int32_t n) {
  return SafeDo("AcceptWaveform", [&]() {
    SherpaOnnxOnlineStreamAcceptWaveform(stream, sample_rate, samples, n);
  });
}

int32_t YoumoSherpaInputFinished(const SherpaOnnxOnlineStream *stream) {
  return SafeDo("InputFinished",
                [&]() { SherpaOnnxOnlineStreamInputFinished(stream); });
}

int32_t YoumoSherpaIsReady(const SherpaOnnxOnlineRecognizer *recognizer,
                           const SherpaOnnxOnlineStream *stream) {
  return Safe(
      "IsReady",
      [&]() { return SherpaOnnxIsOnlineStreamReady(recognizer, stream); }, -1);
}

int32_t YoumoSherpaDecode(const SherpaOnnxOnlineRecognizer *recognizer,
                          const SherpaOnnxOnlineStream *stream) {
  return SafeDo("Decode",
                [&]() { SherpaOnnxDecodeOnlineStream(recognizer, stream); });
}

int32_t YoumoSherpaIsEndpoint(const SherpaOnnxOnlineRecognizer *recognizer,
                              const SherpaOnnxOnlineStream *stream) {
  return Safe(
      "IsEndpoint",
      [&]() { return SherpaOnnxOnlineStreamIsEndpoint(recognizer, stream); },
      -1);
}

int32_t YoumoSherpaReset(const SherpaOnnxOnlineRecognizer *recognizer,
                         const SherpaOnnxOnlineStream *stream) {
  return SafeDo("Reset",
                [&]() { SherpaOnnxOnlineStreamReset(recognizer, stream); });
}

const YoumoSherpaResult *YoumoSherpaGetResult(
    const SherpaOnnxOnlineRecognizer *recognizer,
    const SherpaOnnxOnlineStream *stream) {
  return Safe(
      "GetResult",
      [&]() -> const YoumoSherpaResult * {
        if (!recognizer || !stream) return nullptr;
        auto result = recognizer->impl->GetResult(stream->impl.get());
        auto r = std::make_unique<YoumoSherpaResult>();
        r->text = CopyString(result.text);
        r->token_count = static_cast<int32_t>(result.tokens.size());
        r->tokens = CopyStrings(result.tokens);
        r->timestamp_count = static_cast<int32_t>(result.timestamps.size());
        r->timestamps = CopyFloats(result.timestamps);
        r->nbest_count = static_cast<int32_t>(result.nbest.size());
        r->nbest = CopyStrings(result.nbest);
        r->nbest_scores = CopyFloats(result.nbest_scores);
        return r.release();
      },
      static_cast<const YoumoSherpaResult *>(nullptr));
}

void YoumoSherpaDestroyResult(const YoumoSherpaResult *r) {
  if (!r) return;
  delete[] r->text;
  FreeStrings(r->tokens, r->token_count);
  delete[] r->timestamps;
  FreeStrings(r->nbest, r->nbest_count);
  delete[] r->nbest_scores;
  delete r;
}

const SherpaOnnxVoiceActivityDetector *YoumoSherpaCreateVad(
    const YoumoSherpaVadConfig *config, float buffer_size_in_seconds) {
  return Safe(
      "CreateVad",
      [&]() -> const SherpaOnnxVoiceActivityDetector * {
        if (!config) return nullptr;
        auto u = Upstream(*config);
        auto v = SherpaOnnxCreateVoiceActivityDetector(&u,
                                                       buffer_size_in_seconds);
        if (!v) last_error = "CreateVad: errors in the config";
        return v;
      },
      static_cast<const SherpaOnnxVoiceActivityDetector *>(nullptr));
}

const SherpaOnnxVoiceActivityDetector *YoumoSherpaCreateVadFromBytes(
    const YoumoSherpaVadConfig *config, const void *data, size_t size,
    float buffer_size_in_seconds) {
  return Safe(
      "CreateVadFromBytes",
      [&]() -> const SherpaOnnxVoiceActivityDetector * {
        if (!config || !data || !size) return nullptr;
        // not Validate(): it looks for the model on disk
        auto u = Upstream(*config);
        auto vad_config = GetVadModelConfig(&u);
        sherpa_onnx::ModelBytes bytes{static_cast<const char *>(data), size};
        auto v = std::make_unique<SherpaOnnxVoiceActivityDetector>();
        v->impl = std::make_unique<sherpa_onnx::VoiceActivityDetector>(
            &bytes, vad_config, buffer_size_in_seconds);
        return v.release();
      },
      static_cast<const SherpaOnnxVoiceActivityDetector *>(nullptr));
}

void YoumoSherpaDestroyVad(const SherpaOnnxVoiceActivityDetector *vad) {
  SherpaOnnxDestroyVoiceActivityDetector(vad);
}

int32_t YoumoSherpaVadAcceptWaveform(const SherpaOnnxVoiceActivityDetector *vad,
                                     const float *samples, int32_t n) {
  return SafeDo("VadAcceptWaveform", [&]() {
    SherpaOnnxVoiceActivityDetectorAcceptWaveform(vad, samples, n);
  });
}

float YoumoSherpaVadCompute(const SherpaOnnxVoiceActivityDetector *vad,
                            const float *samples, int32_t n) {
  return Safe(
      "VadCompute",
      [&]() -> float { return vad ? vad->impl->Compute(samples, n) : -1.0f; },
      -1.0f);
}

int32_t YoumoSherpaVadEmpty(const SherpaOnnxVoiceActivityDetector *vad) {
  return Safe(
      "VadEmpty", [&]() { return SherpaOnnxVoiceActivityDetectorEmpty(vad); },
      -1);
}

int32_t YoumoSherpaVadDetected(const SherpaOnnxVoiceActivityDetector *vad) {
  return Safe(
      "VadDetected",
      [&]() { return SherpaOnnxVoiceActivityDetectorDetected(vad); }, -1);
}

int32_t YoumoSherpaVadPop(const SherpaOnnxVoiceActivityDetector *vad) {
  return SafeDo("VadPop",
                [&]() { SherpaOnnxVoiceActivityDetectorPop(vad); });
}

int32_t YoumoSherpaVadClear(const SherpaOnnxVoiceActivityDetector *vad) {
  return SafeDo("VadClear",
                [&]() { SherpaOnnxVoiceActivityDetectorClear(vad); });
}

const SherpaOnnxSpeechSegment *YoumoSherpaVadFront(
    const SherpaOnnxVoiceActivityDetector *vad) {
  return Safe(
      "VadFront", [&]() { return SherpaOnnxVoiceActivityDetectorFront(vad); },
      static_cast<const SherpaOnnxSpeechSegment *>(nullptr));
}

int32_t YoumoSherpaVadReset(const SherpaOnnxVoiceActivityDetector *vad) {
  return SafeDo("VadReset",
                [&]() { SherpaOnnxVoiceActivityDetectorReset(vad); });
}

int32_t YoumoSherpaVadFlush(const SherpaOnnxVoiceActivityDetector *vad) {
  return SafeDo("VadFlush",
                [&]() { SherpaOnnxVoiceActivityDetectorFlush(vad); });
}

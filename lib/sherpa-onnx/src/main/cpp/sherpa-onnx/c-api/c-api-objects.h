// sherpa-onnx/c-api/c-api-objects.h
//
// youmo: what c-api.cc's handles hold, moved out of it for youmo-c-api.cc,
// which makes and reads the same handles

#ifndef SHERPA_ONNX_C_API_C_API_OBJECTS_H_
#define SHERPA_ONNX_C_API_C_API_OBJECTS_H_

#include <memory>
#include <utility>

#include "sherpa-onnx/c-api/c-api.h"
#include "sherpa-onnx/csrc/online-recognizer.h"
#include "sherpa-onnx/csrc/voice-activity-detector.h"

struct SherpaOnnxOnlineRecognizer {
  std::unique_ptr<sherpa_onnx::OnlineRecognizer> impl;
};

struct SherpaOnnxOnlineStream {
  std::unique_ptr<sherpa_onnx::OnlineStream> impl;
  explicit SherpaOnnxOnlineStream(std::unique_ptr<sherpa_onnx::OnlineStream> p)
      : impl(std::move(p)) {}
};

struct SherpaOnnxVoiceActivityDetector {
  std::unique_ptr<sherpa_onnx::VoiceActivityDetector> impl;
};

sherpa_onnx::VadModelConfig GetVadModelConfig(
    const SherpaOnnxVadModelConfig *config);

#endif  // SHERPA_ONNX_C_API_C_API_OBJECTS_H_

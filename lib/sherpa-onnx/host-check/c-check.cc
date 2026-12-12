// host-check.sh's C side: recorded speech through the C door (youmo-c-api.h) HarmonyOS's voice calls, written as
// JniCheck writes it through the JNI. Usage: c-check <voice dir> <silero model> <list.tsv> <out>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iterator>
#include <sstream>
#include <string>
#include <vector>

#include "sherpa-onnx/c-api/youmo-c-api.h"

namespace {

constexpr int32_t kRate = 16000, kChunk = 1600, kWindow = 512, kTail = kRate * 242 / 100;

std::vector<char> Read(const std::string &path) {
  std::ifstream f(path, std::ios::binary);
  return std::vector<char>(std::istreambuf_iterator<char>(f), {});
}

std::vector<float> Wav(const std::string &path) {
  std::vector<char> b = Read(path);
  auto u32 = [&](size_t at) {
    uint32_t v;
    std::memcpy(&v, b.data() + at, 4);
    return v;
  };
  size_t at = 12;
  while (true) {
    uint32_t size = u32(at + 4);
    if (std::memcmp(b.data() + at, "data", 4) == 0) {
      std::vector<float> out(size / 2);
      for (size_t i = 0; i < out.size(); ++i) {
        int16_t s;
        std::memcpy(&s, b.data() + at + 8 + 2 * i, 2);
        out[i] = s / 32768.0f;
      }
      return out;
    }
    at += 8 + size + (size & 1);
  }
}

std::string Hex(const float *v, int32_t n) {
  std::string s;
  char buf[16];
  for (int32_t i = 0; i < n; ++i) {
    uint32_t bits;
    std::memcpy(&bits, &v[i], 4);
    std::snprintf(buf, sizeof(buf), i ? " %08x" : "%08x", bits);
    s += buf;
  }
  return s;
}

std::string Join(const char *const *v, int32_t n, const char *sep) {
  std::string s;
  for (int32_t i = 0; i < n; ++i) {
    if (i) s += sep;
    s += v[i];
  }
  return s;
}

void Segment(FILE *out, const std::string &mode, const std::string &wav, int seg, const YoumoSherpaResult *r) {
  std::fprintf(out, "%s\t%s\t%d\t%s\t%s\t%s\t%s\t%s\n", mode.c_str(), wav.c_str(), seg, r->text,
               Join(r->tokens, r->token_count, " ").c_str(), Hex(r->timestamps, r->timestamp_count).c_str(),
               Join(r->nbest, r->nbest_count, "\x1f").c_str(), Hex(r->nbest_scores, r->nbest_count).c_str());
}

void Check(bool ok, const char *what) {
  if (!ok) {
    std::fprintf(stderr, "%s: %s\n", what, YoumoSherpaLastError());
    std::exit(1);
  }
}

}  // namespace

int main(int argc, char **argv) {
  if (argc != 5) return 2;
  std::string dir = argv[1];
  std::string enc = dir + "/encoder.ort", dec = dir + "/decoder.ort", join = dir + "/joiner.ort",
              tokens = dir + "/tokens.txt", vocab = dir + "/bpe.vocab", hot = dir + "/hotwords.txt";
  YoumoSherpaRecognizerConfig c;
  std::memset(&c, 0, sizeof(c));
  c.sample_rate = kRate;
  c.feature_dim = 80;
  c.encoder = enc.c_str();
  c.decoder = dec.c_str();
  c.joiner = join.c_str();
  c.tokens = tokens.c_str();
  c.num_threads = 3;
  c.modeling_unit = "bpe";
  c.bpe_vocab = vocab.c_str();
  c.enable_endpoint = 1;
  c.rule2_min_trailing_silence = 1.2f;
  c.decoding_method = "modified_beam_search";
  c.max_active_paths = 16;
  c.hotwords_file = hot.c_str();
  c.hotwords_score = 1.5f;
  const SherpaOnnxOnlineRecognizer *r = YoumoSherpaCreateRecognizer(&c);
  Check(r, "recognizer");

  YoumoSherpaVadConfig vc;
  std::memset(&vc, 0, sizeof(vc));
  vc.model = "silero_vad";
  vc.threshold = 0.35f;
  vc.min_silence_duration = 0.25f;
  vc.min_speech_duration = 0.16f;
  vc.window_size = kWindow;
  vc.max_speech_duration = 5.0f;
  vc.sample_rate = kRate;
  vc.num_threads = 1;
  std::vector<char> model = Read(argv[2]);
  const SherpaOnnxVoiceActivityDetector *odds = YoumoSherpaCreateVadFromBytes(&vc, model.data(), model.size(), 60);
  const SherpaOnnxVoiceActivityDetector *flags = YoumoSherpaCreateVadFromBytes(&vc, model.data(), model.size(), 60);
  Check(odds && flags, "vad");

  FILE *out = std::fopen(argv[4], "wb");
  std::ifstream list(argv[3]);
  std::string line;
  while (std::getline(list, line)) {
    std::vector<std::string> f;
    std::stringstream ss(line);
    std::string field;
    while (std::getline(ss, field, '\t')) f.push_back(field);
    while (f.size() < 4) f.emplace_back();
    const std::string &mode = f[0], &path = f[1];
    std::string name = path.substr(path.rfind('/') + 1);
    std::vector<float> pcm = Wav(path);
    if (mode == "vad") {
      Check(YoumoSherpaVadReset(odds) == 0 && YoumoSherpaVadReset(flags) == 0, "reset");
      std::vector<float> o(pcm.size() / kWindow);
      std::string fl;
      for (size_t i = 0; i < o.size(); ++i) {
        const float *w = pcm.data() + i * kWindow;
        o[i] = YoumoSherpaVadCompute(odds, w, kWindow);
        YoumoSherpaVadAcceptWaveform(flags, w, kWindow);
        if (YoumoSherpaVadEmpty(flags) == 0) YoumoSherpaVadClear(flags);
        fl += YoumoSherpaVadDetected(flags) == 1 ? '1' : '0';
      }
      std::fprintf(out, "vad\t%s\t%s\t%s\n", name.c_str(), Hex(o.data(), static_cast<int32_t>(o.size())).c_str(),
                   fl.c_str());
      continue;
    }
    const SherpaOnnxOnlineStream *s = YoumoSherpaCreateStream(r, f[2].c_str(), f[3].c_str());
    Check(s, "stream");
    int seg = 0;
    for (size_t at = 0; at < pcm.size(); at += kChunk) {
      int32_t n = static_cast<int32_t>(std::min<size_t>(kChunk, pcm.size() - at));
      YoumoSherpaAcceptWaveform(s, kRate, pcm.data() + at, n);
      while (YoumoSherpaIsReady(r, s) == 1) YoumoSherpaDecode(r, s);
      if (YoumoSherpaIsEndpoint(r, s) == 1) {
        const YoumoSherpaResult *res = YoumoSherpaGetResult(r, s);
        Segment(out, mode, name, seg++, res);
        YoumoSherpaDestroyResult(res);
        YoumoSherpaReset(r, s);
      }
    }
    std::vector<float> tail(kTail, 0.0f);
    YoumoSherpaAcceptWaveform(s, kRate, tail.data(), kTail);
    YoumoSherpaInputFinished(s);
    while (YoumoSherpaIsReady(r, s) == 1) YoumoSherpaDecode(r, s);
    const YoumoSherpaResult *res = YoumoSherpaGetResult(r, s);
    Check(res, "result");
    Segment(out, mode, name, seg, res);
    YoumoSherpaDestroyResult(res);
    YoumoSherpaDestroyStream(s);
  }
  std::fclose(out);
  YoumoSherpaDestroyVad(odds);
  YoumoSherpaDestroyVad(flags);
  YoumoSherpaDestroyRecognizer(r);
  return 0;
}

// sherpa-onnx/csrc/context-graph.h
//
// Copyright (c)  2023  Xiaomi Corporation

#ifndef SHERPA_ONNX_CSRC_CONTEXT_GRAPH_H_
#define SHERPA_ONNX_CSRC_CONTEXT_GRAPH_H_

#include <memory>
#include <mutex>  // NOLINT
#include <string>
#include <tuple>
#include <unordered_map>
#include <utility>
#include <vector>

#include "sherpa-onnx/csrc/log.h"

namespace sherpa_onnx {

class ContextGraph;
using ContextGraphPtr = std::shared_ptr<ContextGraph>;

struct ContextState {
  int32_t token = 0;
  float token_score = 0.0f;
  float node_score = 0.0f;
  float output_score = 0.0f;
  int32_t level = 0;
  float ac_threshold = 0.0f;
  bool is_end = false;
  std::string phrase;
  std::unordered_map<int32_t, std::unique_ptr<ContextState>> next;
  const ContextState *fail = nullptr;
  const ContextState *output = nullptr;

  ContextState() = default;
  ContextState(int32_t token, float token_score, float node_score,
               float output_score, int32_t level = 0, float ac_threshold = 0.0f,
               bool is_end = false, const std::string &phrase = {})
      : token(token),
        token_score(token_score),
        node_score(node_score),
        output_score(output_score),
        level(level),
        ac_threshold(ac_threshold),
        is_end(is_end),
        phrase(phrase) {}
};

class ContextGraph {
 public:
  ContextGraph() = default;
  ContextGraph(const std::vector<std::vector<int32_t>> &token_ids,
               float context_score, float ac_threshold,
               const std::vector<float> &scores = {},
               const std::vector<std::string> &phrases = {},
               const std::vector<float> &ac_thresholds = {})
      : context_score_(context_score), ac_threshold_(ac_threshold) {
    root_ = std::make_unique<ContextState>(-1, 0, 0, 0);
    root_->fail = root_.get();
    Build(token_ids, scores, phrases, ac_thresholds);
  }

  ContextGraph(const std::vector<std::vector<int32_t>> &token_ids,
               float context_score, const std::vector<float> &scores = {})
      : ContextGraph(token_ids, context_score, 0.0f, scores,
                     std::vector<std::string>(), std::vector<float>()) {}

  std::tuple<float, const ContextState *, const ContextState *> ForwardOneStep(
      const ContextState *state, int32_t token_id,
      bool strict_mode = true) const;

  // youmo: ForwardOneStep as the beam search takes it (not strict), but a
  // phrase finished again right after itself gains nothing the second time:
  // a reduplicated hotword (方方) was paid again for each extra pair, so
  // voice wrote 方方方方. `last` is the phrase a hypothesis finished last and
  // `since` the tokens decoded after it, both brought up to date
  std::pair<float, const ContextState *> ForwardOnce(const ContextState *state,
                                                     int32_t token_id,
                                                     const ContextState **last,
                                                     int32_t *since) const;

  std::pair<bool, const ContextState *> IsMatched(
      const ContextState *state) const;

  std::pair<float, const ContextState *> Finalize(
      const ContextState *state) const;

  const ContextState *Root() const { return root_.get(); }

  // youmo: the tokens that, decoded next from `state`, would complete one of
  // the graph's phrases (as ForwardOneStep would follow them, fail arcs
  // included): what a graph of blocked phrases must not let a hypothesis take.
  // Worked out once a state, from its fail state's: the beam search asks for
  // each hypothesis at each frame.
  const std::vector<int32_t> &CompletingTokens(const ContextState *state) const;

 private:
  float context_score_ = 0.0f;
  float ac_threshold_ = 0.0f;
  std::unique_ptr<ContextState> root_;
  void Build(const std::vector<std::vector<int32_t>> &token_ids,
             const std::vector<float> &scores,
             const std::vector<std::string> &phrases,
             const std::vector<float> &ac_thresholds) const;
  void FillFailOutput() const;

  // youmo: CompletingTokens', a state's once worked out; the lock for a graph
  // shared by streams decoded at once
  mutable std::unordered_map<const ContextState *, std::vector<int32_t>>
      completing_;
  mutable std::mutex completing_mutex_;
  const std::vector<int32_t> &CompletingLocked(
      const ContextState *state) const;
};

// youmo: `log_prob` of a hypothesis in `state` were its search to end there:
// a hotword begun but not finished gives back what it added, as Finalize()
// takes it at the end of the offline decoder's search. The streaming decoder
// never ends one: a segment's hypotheses kept a hotword prefix's bonus (酒店,
// the start of 酒店管理 and six more of the pack's, ended 3.0 up on 九键).
inline double FinalizedLogProb(double log_prob, const ContextState *state) {
  return state == nullptr ? log_prob : log_prob - state->node_score;
}

}  // namespace sherpa_onnx
#endif  // SHERPA_ONNX_CSRC_CONTEXT_GRAPH_H_

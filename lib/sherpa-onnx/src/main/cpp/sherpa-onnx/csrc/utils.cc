// sherpa-onnx/csrc/utils.cc
//
// Copyright      2023  Xiaomi Corporation

#include "sherpa-onnx/csrc/utils.h"

#include <cassert>
#include <iostream>
#include <sstream>
#include <string>
#include <utility>
#include <vector>

#include "sherpa-onnx/csrc/bbpe.h"
#include "sherpa-onnx/csrc/log.h"
#include "sherpa-onnx/csrc/macros.h"
#include "sherpa-onnx/csrc/text-utils.h"

namespace sherpa_onnx {

static bool EncodeBase(const std::vector<std::string> &lines,
                       const SymbolTable &symbol_table,
                       std::vector<std::vector<int32_t>> *ids,
                       std::vector<std::string> *phrases,
                       std::vector<float> *scores,
                       std::vector<float> *thresholds) {
  ids->clear();

  std::vector<int32_t> tmp_ids;
  std::vector<float> tmp_scores;
  std::vector<float> tmp_thresholds;
  std::vector<std::string> tmp_phrases;

  std::string word;
  bool has_scores = false;
  bool has_thresholds = false;
  bool has_phrases = false;
  bool has_oov = false;
  // youmo: a line with a token not in the table is left out, not shortened to
  // the tokens it has (another phrase); the lines may be the user's words, so
  // how many only for the log
  int32_t left_out = 0;

  for (const auto &line : lines) {
    float score = 0;
    float threshold = 0;
    std::string phrase = "";
    bool line_oov = false;

    std::istringstream iss(line);
    while (iss >> word) {
      if (symbol_table.Contains(word)) {
        int32_t id = symbol_table[word];
        tmp_ids.push_back(id);
      } else {
        switch (word[0]) {
          case ':':  // boosting score for current keyword
            score = std::stof(word.substr(1));
            has_scores = true;
            break;
          case '#':  // triggering threshold (probability) for current keyword
            threshold = std::stof(word.substr(1));
            has_thresholds = true;
            break;
          case '@':  // the original keyword string
            phrase = word.substr(1);
            has_phrases = true;
            break;
          default:
            has_oov = true;
            line_oov = true;
            break;
        }
      }
    }
    if (line_oov) {
      ++left_out;
      tmp_ids = {};
      continue;
    }
    ids->push_back(std::move(tmp_ids));
    tmp_ids = {};
    tmp_scores.push_back(score);
    tmp_phrases.push_back(phrase);
    tmp_thresholds.push_back(threshold);
  }
  if (left_out > 0) {
    SHERPA_ONNX_LOGE("%d lines left out, each with a token not in tokens.txt",
                     left_out);
  }
  if (scores != nullptr) {
    if (has_scores) {
      scores->swap(tmp_scores);
    } else {
      scores->clear();
    }
  }
  if (phrases != nullptr) {
    if (has_phrases) {
      *phrases = std::move(tmp_phrases);
    } else {
      phrases->clear();
    }
  }
  if (thresholds != nullptr) {
    if (has_thresholds) {
      thresholds->swap(tmp_thresholds);
    } else {
      thresholds->clear();
    }
  }
  return !has_oov;
}

bool EncodeHotwords(std::istream &is, const std::string &modeling_unit,
                    const SymbolTable &symbol_table,
                    const ssentencepiece::Ssentencepiece *bpe_encoder,
                    std::vector<std::vector<int32_t>> *hotwords,
                    std::vector<float> *boost_scores) {
  hotwords->clear();
  if (boost_scores != nullptr) {
    boost_scores->clear();
  }
  // youmo: cjkchar+bpe needs the encoder only for a phrase with a letter
  if (bpe_encoder == nullptr &&
      (modeling_unit == "bpe" || modeling_unit == "bbpe")) {
    SHERPA_ONNX_LOGE(
        "modeling_unit is '%s' but bpe_encoder is nullptr. Please check "
        "that decoding_method is modified_beam_search (the greedy-search "
        "decoders never construct the BPE encoder) and that bpe_vocab is "
        "set. Skipping hotwords.",
        modeling_unit.c_str());
    return false;
  }
  std::vector<std::string> lines;
  std::string line;
  std::string word;
  // youmo: the lines may be the user's words; which one only, for the log
  int32_t line_number = 0;

  while (std::getline(is, line)) {
    ++line_number;
    std::string score;
    std::string phrase;

    std::ostringstream oss;
    std::istringstream iss(line);
    while (iss >> word) {
      switch (word[0]) {
        case ':':  // boosting score for current keyword
          score = word;
          break;
        default:
          if (!score.empty()) {
            SHERPA_ONNX_LOGE(
                "Boosting score should be put after the words/phrase, on "
                "line %d.",
                line_number);
            return false;
          }
          oss << " " << word;
          break;
      }
    }
    phrase = oss.str();
    if (phrase.empty()) {
      continue;
    } else {
      phrase = phrase.substr(1);
    }
    // A phrase given as tokens from tokens.txt (starting with a word-start
    // piece, e.g. "▁Het zn er") is used as is.
    bool pretokenized = phrase.rfind("\xe2\x96\x81", 0) == 0;
    {
      std::istringstream tiss(phrase);
      std::string w;
      while (pretokenized && tiss >> w) {
        pretokenized = symbol_table.Contains(w);
      }
    }
    std::istringstream piss(phrase);
    oss.clear();
    oss.str("");
    while (piss >> word) {
      if (pretokenized) {
        oss << " " << word;
      } else if (modeling_unit == "cjkchar") {
        for (const auto &w : SplitUtf8(word)) {
          oss << " " << w;
        }
      } else if (modeling_unit == "bpe") {
        std::vector<std::string> bpes;
        bpe_encoder->Encode(word, &bpes);
        for (const auto &bpe : bpes) {
          oss << " " << bpe;
        }
      } else if (modeling_unit == "bbpe") {
        std::vector<std::string> bpes;

        // Match icefall's byte_encode(tokenize_by_CJK_char(text)), which is
        // how bbpe models are trained: each CJK character is a word of its
        // own, and other characters stay together, e.g. "你好HELLO" becomes
        // "你 好 HELLO" before the bytes are mapped.
        const auto &id2token = GetByteBpeTableId2Token();
        std::string tokens;
        bool prev_is_cjk = false;
        for (char32_t cp : Utf8ToUtf32(word)) {
          bool is_cjk = IsCJK(cp);
          if (!tokens.empty() && (is_cjk || prev_is_cjk)) {
            tokens += ' ';
          }
          for (char c : Utf32ToUtf8(cp)) {
            tokens += id2token.at(static_cast<uint8_t>(c));
          }
          prev_is_cjk = is_cjk;
        }

        bpe_encoder->Encode(tokens, &bpes);
        for (const auto &bpe : bpes) {
          oss << " " << bpe;
        }
      } else {
        if (modeling_unit != "cjkchar+bpe") {
          SHERPA_ONNX_LOGE(
              "modeling_unit should be one of bpe, cjkchar or cjkchar+bpe, "
              "given "
              "%s",
              modeling_unit.c_str());
          SHERPA_ONNX_EXIT(-1);
        }
        for (const auto &w : SplitUtf8(word)) {
          if (isalpha(w[0])) {
            if (bpe_encoder == nullptr) {
              SHERPA_ONNX_LOGE("line %d needs bpe_vocab", line_number);
              return false;
            }
            std::vector<std::string> bpes;
            bpe_encoder->Encode(w, &bpes);
            for (const auto &bpe : bpes) {
              oss << " " << bpe;
            }
          } else {
            oss << " " << w;
          }
        }
      }
    }
    std::string encoded_phrase = oss.str().substr(1);
    // youmo: upstream drops every hotword here when one has an <unk>, and logs
    // that line, which may be the user's words
    oss.clear();
    oss.str("");
    oss << encoded_phrase;
    if (!score.empty()) {
      oss << " " << score;
    }
    lines.push_back(oss.str());
  }
  return EncodeBase(lines, symbol_table, hotwords, nullptr, boost_scores,
                    nullptr);
}

bool EncodeKeywords(std::istream &is, const SymbolTable &symbol_table,
                    std::vector<std::vector<int32_t>> *keywords_id,
                    std::vector<std::string> *keywords,
                    std::vector<float> *boost_scores,
                    std::vector<float> *threshold) {
  std::vector<std::string> lines;
  std::string line;
  while (std::getline(is, line)) {
    lines.push_back(line);
  }
  return EncodeBase(lines, symbol_table, keywords_id, keywords, boost_scores,
                    threshold);
}

}  // namespace sherpa_onnx

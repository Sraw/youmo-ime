/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <ggml-cpu.h>
#include <gguf.h>
#include <gtest/gtest.h>

#include <cstdio>
#include <cstring>

#include "fa-impl.h"

namespace fa {
namespace {

TEST(EncoderWeights, StayAsTheyAreWhereTheCpuHasNoLayoutForThem) {
    ggml_context *c = ggml_init({1 << 16, nullptr, false});
    ggml_tensor *w = ggml_new_tensor_2d(c, GGML_TYPE_Q8_0, 32, 4);
    ggml_set_name(w, "w");
    auto *bytes = (unsigned char *)w->data;
    for (size_t i = 0; i < ggml_nbytes(w); i++) bytes[i] = (unsigned char)(i * 7);
    // a file has weights of both kinds, plain ones too
    ggml_tensor *b = ggml_set_f32(ggml_new_tensor_1d(c, GGML_TYPE_F32, 4), 1);
    ggml_set_name(b, "b");
    gguf_context *g = gguf_init_empty();
    gguf_add_tensor(g, w);
    gguf_add_tensor(g, b);
    const std::string path = testing::TempDir() + "/fa-encoder-test.gguf";
    ASSERT_TRUE(gguf_write_to_file(g, path.c_str(), false));
    gguf_free(g);

    Encoder e;
    std::string err;
    // the graph wants the names of a real model; the weights are in before that is looked at
    EXPECT_FALSE(e.load(path.c_str(), true, 2, 0, err));
    EXPECT_EQ(err.rfind("encoder: no tensor", 0), 0u) << err;
    EXPECT_EQ(e.n_repacked, 0);
    std::vector<unsigned char> got(ggml_nbytes(w));
    ggml_backend_tensor_get(e.t.at("w"), got.data(), 0, got.size());
    EXPECT_EQ(memcmp(got.data(), bytes, got.size()), 0);
    ggml_free(c);
    remove(path.c_str());
}

}  // namespace
}  // namespace fa

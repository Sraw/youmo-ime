/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

#include "ink.h"

#include <cstring>
#include <stdexcept>
#include <string>

#include "../ort/model.h"

using namespace youmo_ort;

namespace {

void floats(const Ort::TypeInfo &type, const char *which) {
    if (type.GetONNXType() != ONNX_TYPE_TENSOR ||
        type.GetTensorTypeAndShapeInfo().GetElementType() != ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT) {
        throw std::runtime_error(std::string("the model's ") + which + " is not floats");
    }
}

} // namespace

struct youmo_ink_model {
    // before the session, so gone after it: the session reads the weights there
    Mapping bytes;
    Ort::Session session;
    std::string input, output;

    youmo_ink_model(int fd, uint64_t offset, uint64_t length)
            // not Android's two threads: helpers are many times slower than one alone in a phone's keyboard process
            : bytes(fd, offset, length), session(env("ink"), bytes.data, bytes.size, options(1)) {
        if (session.GetInputCount() != 1 || session.GetOutputCount() != 1) {
            throw std::runtime_error("the model is not of one input and one output");
        }
        floats(session.GetInputTypeInfo(0), "input");
        floats(session.GetOutputTypeInfo(0), "output");
        Ort::AllocatorWithDefaultOptions alloc;
        input = session.GetInputNameAllocated(0, alloc).get();
        output = session.GetOutputNameAllocated(0, alloc).get();
    }
};

youmo_ink_model *youmo_ink_open(int fd, uint64_t offset, uint64_t length, char *why, size_t why_size) {
    youmo_ink_model *model = nullptr;
    guarded(why, why_size, [&] { model = new youmo_ink_model(fd, offset, length); });
    return model;
}

int youmo_ink_run(youmo_ink_model *model, const float *x, const int64_t *shape, size_t rank, float *scores,
                  size_t count, char *why, size_t why_size) {
    return guarded(why, why_size, [&] {
        size_t n = 1;
        for (size_t i = 0; i < rank; i++) {
            if (shape[i] <= 0 || __builtin_mul_overflow(n, static_cast<size_t>(shape[i]), &n)) {
                throw std::runtime_error("the input has an empty or impossible dimension");
            }
        }
        auto memory = Ort::MemoryInfo::CreateCpu(OrtDeviceAllocator, OrtMemTypeDefault);
        // onnxruntime does not write to an input
        auto in = Ort::Value::CreateTensor<float>(memory, const_cast<float *>(x), n, shape, rank);
        const char *inputs[] = {model->input.c_str()}, *outputs[] = {model->output.c_str()};
        auto out = model->session.Run(Ort::RunOptions{nullptr}, inputs, &in, 1, outputs, 1);
        size_t got = out[0].GetTensorTypeAndShapeInfo().GetElementCount();
        if (got != count) {
            throw std::runtime_error("the model gave " + std::to_string(got) + " scores, not " + std::to_string(count));
        }
        memcpy(scores, out[0].GetTensorData<float>(), count * sizeof(float));
    }) ? 0 : -1;
}

void youmo_ink_close(youmo_ink_model *model) {
    delete model;
}

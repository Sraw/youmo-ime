/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// Fun-ASR-Nano's runtime (Fun-ASR's runtime/llama.cpp, Apache-2.0, on llama.cpp/ggml, MIT), the enhanced voice pack's
// recognizer: src/main/cpp/funasr/fa.h is its C interface, FunAsr its JNI.
plugins {
    id("youmo.lib-convention")
}

android {
    namespace = "org.fcitx.fcitx5.android.funasr"
}

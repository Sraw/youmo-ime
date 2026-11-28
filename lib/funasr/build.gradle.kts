/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// Fun-ASR-Nano's runtime (Fun-ASR's runtime/llama.cpp, Apache-2.0, on llama.cpp/ggml, MIT), the enhanced voice pack's
// recognizer: src/main/cpp/funasr/fa.h is its C interface, FunAsr its JNI.
plugins {
    id("youmo.lib-convention")
}

// arm64 only: ggml's CPU variants named below are aarch64's, and an x86_64 build (CI, emulators) has no Fun voice
val funAbis = Versions.buildABIs(project.buildAbiOverride).filter { it == "arm64-v8a" }

android {
    namespace = "org.fcitx.fcitx5.android.funasr"
    ndkVersion = project.ndkVersion

    if (funAbis.isNotEmpty()) {
        defaultConfig {
            ndk {
                abiFilters += funAbis
            }
            @Suppress("UnstableApiUsage")
            externalNativeBuild {
                cmake {
                    arguments("-DANDROID_STL=c++_shared")
                    // libllama, libggml and libggml-base come with the JNI; of the CPU backends only these two, ggml
                    // picking at fa_open: dotprod + fp16 (armv8.2) and i8mm on top (armv8.6)
                    targets("funasr-jni", "ggml-cpu-android_armv8.2_2", "ggml-cpu-android_armv8.6_1")
                }
            }
        }

        externalNativeBuild {
            cmake {
                version = project.cmakeVersion
                path("src/main/cpp/CMakeLists.txt")
            }
        }

        buildTypes {
            // unoptimized ggml takes seconds a tick
            debug {
                externalNativeBuild {
                    cmake {
                        arguments("-DCMAKE_BUILD_TYPE=Release")
                    }
                }
            }
        }
    }
}

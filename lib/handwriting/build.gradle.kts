/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import com.android.build.gradle.tasks.ExternalNativeBuildJsonTask

// The handwriting recognizers' runtime: onnxruntime (the copy sherpa-onnx links) and a small JNI to it.
plugins {
    id("youmo.lib-convention")
}

val ortVersion = "1.32.0"
val ortSha256 = "e251f0ef368717ddf1f12da0bd8b9e175edb07ec96eea7a6cbc21c3d29547989"

// the app keeps whichever copy comes first, so this pin and sherpa-onnx's are held equal
for (abi in listOf("arm", "aarch64", "x86_64", "i686")) {
    val pin = rootProject.file("lib/sherpa-onnx/src/main/cpp/cmake/onnxruntime-android-$abi.cmake")
    check(pin.readText().contains("SHA256=$ortSha256")) { "onnxruntime: $pin pins another archive than lib/handwriting" }
}

val downloadOnnxruntime = tasks.register<DownloadTask>("downloadOnnxruntime") {
    url.set("https://github.com/csukuangfj/onnxruntime-libs/releases/download/v$ortVersion/onnxruntime-android-$ortVersion.zip")
    sha256.set(ortSha256)
    outputFile.set(rootProject.layout.projectDirectory.file(".gradle/engine-downloads/onnxruntime-android-$ortVersion.zip"))
}

val onnxruntimeDir = layout.buildDirectory.dir("onnxruntime")

// the headers and the libraries, of the archive's AAR layout under its one top directory; not its Java API
val unpackOnnxruntime = tasks.register<Sync>("unpackOnnxruntime") {
    from(downloadOnnxruntime.flatMap { it.outputFile }.map { zipTree(it) }) {
        include("*/headers/**", "*/jni/*/libonnxruntime.so")
        eachFile { path = path.substringAfter('/') }
        includeEmptyDirs = false
    }
    into(onnxruntimeDir)
}

android {
    namespace = "org.fcitx.fcitx5.android.handwriting"
    ndkVersion = project.ndkVersion

    buildFeatures {
        buildConfig = true
    }

    defaultConfig {
        // the version the app's licences page names (LicensesFragment): the pin itself, not a copy of it
        buildConfigField("String", "ORT_VERSION", "\"$ortVersion\"")
        ndk {
            abiFilters += Versions.buildABIs(project.buildAbiOverride)
        }
        @Suppress("UnstableApiUsage")
        externalNativeBuild {
            cmake {
                arguments(
                    "-DANDROID_STL=c++_shared",
                    "-DORT_DIR=${onnxruntimeDir.get().asFile.absolutePath}",
                )
                targets("youmo-handwriting", "youmo-cpu")
            }
        }
    }

    externalNativeBuild {
        cmake {
            version = project.cmakeVersion
            path("src/main/cpp/CMakeLists.txt")
        }
    }
}

tasks.withType<ExternalNativeBuildJsonTask>().configureEach {
    dependsOn(unpackOnnxruntime)
}

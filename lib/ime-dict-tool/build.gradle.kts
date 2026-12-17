/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// Makes a data release's corpus-built sources (language models, new words) from web pages: engine-data.sh's tool. The app
// build's compiler of data files is lib/engine-rs/dict.
plugins {
    application
    alias(libs.plugins.kotlin.jvm)
    // coverage reported only (`koverHtmlReport`, uploaded by CI), with no floor yet
    alias(libs.plugins.kover)
}

application {
    mainClass.set("org.fcitx.fcitx5.android.dicttool.MainKt")
    // mix holds two language models and the chat's counts in memory
    applicationDefaultJvmArgs = listOf("-Xmx6g")
}

tasks.named<JavaExec>("run") {
    // relative paths in --args resolve against where gradle was started, not this module
    workingDir = rootProject.projectDir
}

dependencies {
    implementation(libs.duckdb.jdbc)
    testImplementation(libs.junit)
}

tasks.withType<Test>().configureEach {
    testLogging {
        events("failed")
    }
}

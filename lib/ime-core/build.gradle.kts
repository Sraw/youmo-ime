/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// A plain JVM library, not an android-library, so nothing here can reach the Android framework and tests run in milliseconds.
plugins {
    `java-library`
    // FakeEditor in testFixtures so :app's contract test can hold it against the real BaseInputConnection
    `java-test-fixtures`
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.animalsniffer)
    alias(libs.plugins.kover)
}

// Compile against JDK 11's API and check Android's at minSdk (animal-sniffer), as lint skips plain JVM modules.
java {
    sourceCompatibility = JavaVersion.VERSION_11
    targetCompatibility = JavaVersion.VERSION_11
}

tasks.withType<JavaCompile>().configureEach {
    options.release.set(11)
}

// the settings' schema, the Rust table's export, as /settings/schema.json
sourceSets.main {
    resources.srcDir("../engine-rs/settings/export")
}

// fcitx's built-in data as the app ships it, on the tests' classpath as /pkgdata/...
sourceSets.test {
    resources.srcDir("../../app/src/main/host-assets")
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11)
        freeCompilerArgs.add("-Xjdk-release=11")
    }
}

animalsniffer {
    // tests run on the JVM only; checking them against Android would be noise
    sourceSets = listOf(project.sourceSets.main.get())
}

dependencies {
    // minSdk 29, in step with minSdk; no coreLib2 variant for API 29, so desugared APIs are rejected too
    signature(variantOf(libs.gummyBears.api29) { artifactType("signature") })
    // the drawing engine: a theme's look and the keyboards' state in its words (input/scene)
    api(project(":lib:keyboard-scene"))
    testImplementation(libs.junit)
    // ink-golden.json's strings are past the scene's own reader
    testImplementation(libs.kotlinx.serialization.json)
}

tasks.withType<Test>().configureEach {
    // the engine's example layouts and themes, which input/scene's tests build scenes of
    val sceneData = rootProject.file("lib/keyboard-scene/src/commonTest/data")
    systemProperty("scene.data", sceneData.absolutePath)
    inputs.dir(sceneData).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneData")
    // and the layouts the app draws, which they read beside it (SceneData)
    inputs.dir(rootProject.file("lib/keyboard-scene/src/commonMain/layouts")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneLayouts")
    // the other files tests read by path, as inputs so an edit reruns them
    inputs.dir(rootProject.file("lib/keyboard-scene/src/commonMain/themes")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneThemes")
    inputs.dir(rootProject.file("uat/fixtures/layouts")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("uatFixtures")
    inputs.file(rootProject.file("docs/words.md")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("wordsDoc")
    testLogging {
        events("failed")
    }
}

// Coverage floors (part of `check`); `./gradlew :lib:ime-core:koverLog` prints the numbers
kover {
    currentProject {
        sources {
            // FakeEditor is test code, whatever source set it lives in
            excludedSourceSets.add("testFixtures")
        }
    }
    reports {
        verify {
            rule("line coverage, whole module") {
                minBound(78)
            }
            rule("line coverage, every package") {
                groupBy.set(kotlinx.kover.gradle.plugin.dsl.GroupingEntityType.PACKAGE)
                // most of what this module holds is values and interfaces; its callers' tests reach them
                minBound(0)
            }
        }
    }
}

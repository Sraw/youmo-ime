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
    // layouts, themes and scenes read by the Rust engine, as the app has them
    testImplementation(testFixtures(project(":lib:engine-binding")))
    testImplementation(libs.jna)
}

val hostLib = rootProject.file("lib/engine-rs/target/android-dev/" + System.mapLibraryName("youmo_engine_ffi"))
tasks.withType<Test>().configureEach {
    dependsOn(":lib:engine-binding:cargoHostFfi")
    systemProperty("jna.library.path", hostLib.parent)
    inputs.file(hostLib).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
    val scene = rootProject.file("lib/keyboard-scene/src")
    systemProperty("scene.src", scene.path)
    inputs.dir(File(scene, "commonTest/data")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneData")
    // the other files tests read by path, as inputs so an edit reruns them
    inputs.dir(rootProject.file("lib/keyboard-scene/src/commonMain/layouts")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneLayouts")
    // SceneConsts
    inputs.dir(rootProject.file("lib/engine-rs/scene/src")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneConsts")
    inputs.dir(rootProject.file("lib/keyboard-scene/src/commonMain/themes")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneThemes")
    inputs.dir(rootProject.file("uat/fixtures/layouts")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("uatFixtures")
    inputs.file(rootProject.file("docs/words.md")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("wordsDoc")
    for (tables in listOf("keys", "panels", "touch")) {
        inputs.dir(rootProject.file("lib/engine-rs/parity/$tables")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("parity-$tables")
    }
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
                minBound(77)
            }
        }
    }
}

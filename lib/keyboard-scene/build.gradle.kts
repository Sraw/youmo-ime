/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import java.io.ByteArrayOutputStream
import java.util.Base64
import java.util.zip.Deflater
import java.util.zip.GZIPOutputStream

// What the app's own views and settings know of a keyboard's scene, theme and layout: the values the Rust engine
// (lib/engine-rs/scene) answers with, and Android's own rules. The theme maker's page has that engine, made here (youmoEngine).
plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.animalsniffer)
    alias(libs.plugins.kover)
}

kotlin {
    jvm {
        // as ime-core: the JDK 11 API, then checked against Android's at minSdk (animal-sniffer, below)
        compilerOptions {
            jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11)
            freeCompilerArgs.add("-Xjdk-release=11")
        }
    }
    sourceSets {
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
        // the looks' tests read their themes as the app does
        jvmTest.dependencies {
            implementation(project.dependencies.testFixtures(project(":lib:engine-binding")))
            implementation(libs.jna)
        }
    }
}

val engineRs = rootProject.layout.projectDirectory.dir("lib/engine-rs")
val cargo = providers.gradleProperty("cargo").getOrElse("cargo")

val cargoWebEngine = tasks.register<Exec>("cargoWebEngine") {
    description = "The Rust drawing engine as the theme maker's wasm module (rustup's wasm32-unknown-unknown)."
    workingDir = engineRs.asFile
    commandLine(cargo, "build", "--locked", "--profile", "web", "--lib", "--target", "wasm32-unknown-unknown", "-p", "youmo-engine-web")
    // a toolchain's cargo given by path finds its rustc beside it
    File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
    inputs.files(
        fileTree(engineRs) { include("Cargo.*", "*/Cargo.toml", "ffi-web/src/**", "scene/src/**", "skin-zip/src/**", "zip/src/**") },
        // the built-in layouts and themes scene reads with include_str!
        fileTree("src/commonMain") { include("layouts/*.xml", "themes/*.xml") },
    ).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sources")
    inputs.property("rustc", rustcVersion(cargo, engineRs.asFile))
    outputs.file(engineRs.file("target/wasm32-unknown-unknown/web/youmo_engine_web.wasm"))
}

tasks.register<YoumoEngineTask>("youmoEngine") {
    description = "The theme maker's library, one script: the wasm module and the page's side of it."
    wasm.fileProvider(cargoWebEngine.map { it.outputs.files.singleFile })
    val src = rootProject.layout.projectDirectory.dir("web/theme-maker/src/engine")
    page.from(src.file("bytes.js"), src.file("canvas.js"), src.file("engine.js"))
    out.set(layout.buildDirectory.file("youmo-engine/youmo-engine.js"))
}

/** A script element's text, and a node module: `youmo-engine`'s `{YoumoEngine, ready}`. */
abstract class YoumoEngineTask : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val wasm: RegularFileProperty

    /** In the order they are put in. */
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val page: ConfigurableFileCollection

    @get:OutputFile
    abstract val out: RegularFileProperty

    // No minifier here (one is npm's): indents and line comments go; no string is written over two lines, so none is cut.
    // `<\!--` and `<\/` are those texts again in a string or a regex, the only places either is written.
    private fun packed(text: String) = text.lines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("//") }
        .joinToString("\n") { it.replace("<!--", "<\\!--").replace("</", "<\\/") }

    private fun gzipped(file: File): ByteArray = ByteArrayOutputStream().also { to ->
        object : GZIPOutputStream(to) {
            init {
                def.setLevel(Deflater.BEST_COMPRESSION)
            }
        }.use { it.write(file.readBytes()) }
    }.toByteArray()

    private companion object {
        // never past its first */: one with code after it stays
        val JSDOC = Regex("""^ */\*\*[^*]*\*+(?:[^/*][^*]*\*+)*/$""", RegexOption.MULTILINE)
    }

    @TaskAction
    fun write() {
        out.get().asFile.writeText(
            listOf(
                "(function () {",
                "'use strict';",
                "const WASM = '" + Base64.getEncoder().encodeToString(gzipped(wasm.get().asFile)) + "';",
                page.files.joinToString("\n") { packed(it.readText().replace(JSDOC, "")) },
                "if (typeof module === 'object' && module.exports) module.exports = engine;",
                "else globalThis['youmo-engine'] = engine;",
                "})();",
                "",
            ).joinToString("\n"),
        )
    }
}

dependencies {
    // minSdk 29; keep in step with minSdk and ime-core's
    signature(variantOf(libs.gummyBears.api29) { artifactType("signature") })
}

val hostLib = engineRs.dir("target/android-dev")
tasks.withType<Test>().configureEach {
    dependsOn(":lib:engine-binding:cargoHostFfi")
    systemProperty("jna.library.path", hostLib.asFile.path)
    inputs.file(hostLib.file(System.mapLibraryName("youmo_engine_ffi"))).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
    // read by path, so a changed theme reruns the tests
    systemProperty("scene.testData", layout.projectDirectory.dir("src/commonTest/data").asFile.path)
    inputs.file("src/commonTest/data/material-light.xml").withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneTestData")
    systemProperty("scene.layouts", layout.projectDirectory.dir("src/commonMain/layouts").asFile.path)
    inputs.dir("src/commonMain/layouts").withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sceneLayouts")
    testLogging {
        events("failed")
    }
}

kover {
    reports {
        verify {
            rule("line coverage, whole module") {
                minBound(90)
            }
            rule("line coverage, every package") {
                groupBy.set(kotlinx.kover.gradle.plugin.dsl.GroupingEntityType.PACKAGE)
                minBound(60)
            }
        }
    }
}

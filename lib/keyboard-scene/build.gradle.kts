/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import java.io.ByteArrayOutputStream
import java.util.Base64
import java.util.zip.Deflater
import java.util.zip.GZIPOutputStream

// The keyboard's drawing engine in Kotlin, which lib/engine-rs/scene is held to: the app's tests run it on the JVM; its
// skin and 3.0 converters are the theme maker's page's too, in JS.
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
    js {
        // ContentTest's px-by-px sweeps build a few thousand scenes: past mocha's 2 s
        nodejs { testTask { useMocha { timeout = "120s" } } }
        // one UMD file a page loads with a script element; not the browser target, whose webpack and karma the page does not need
        outputModuleName.set("youmo-engine")
        binaries.library()
        compilerOptions {
            moduleKind.set(org.jetbrains.kotlin.gradle.dsl.JsModuleKind.MODULE_UMD)
            useEsClasses.set(true)
        }
    }
    sourceSets {
        commonTest.dependencies {
            implementation(kotlin("test"))
        }
    }
}

val engineLink = tasks.named<org.jetbrains.kotlin.gradle.tasks.Kotlin2JsCompile>("compileProductionLibraryKotlinJs") {
    // one name for the link and the klibs is a compiler error
    compilerOptions.freeCompilerArgs.add("-Xir-module-name=youmo-engine")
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
        fileTree(engineRs) { include("Cargo.*", "*/Cargo.toml", "ffi-web/src/**", "scene/src/**") },
        // the built-in layouts and themes scene reads with include_str!
        fileTree("src/commonMain") { include("layouts/*.xml", "themes/*.xml") },
    ).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sources")
    inputs.property("rustc", rustcVersion(cargo, engineRs.asFile))
    outputs.file(engineRs.file("target/wasm32-unknown-unknown/web/youmo_engine_web.wasm"))
}

tasks.register<YoumoEngineTask>("youmoEngine") {
    description = "The theme maker's library, one script: the wasm module, what is still Kotlin's, and the page's side of both."
    skins.set(layout.file(engineLink.flatMap { it.destinationDirectory }.map { it.file("youmo-engine.js").asFile }))
    wasm.fileProvider(cargoWebEngine.map { it.outputs.files.singleFile })
    val src = rootProject.layout.projectDirectory.dir("web/theme-maker/src/engine")
    page.from(src.file("bytes.js"), src.file("canvas.js"), src.file("engine.js"))
    out.set(layout.buildDirectory.file("youmo-engine/youmo-engine.js"))
}

/** A script element's text, and a node module: `youmo-engine`'s `{YoumoEngine, ready}`. */
abstract class YoumoEngineTask : DefaultTask() {
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val skins: RegularFileProperty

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
                // Kotlin's UMD finds a module of its own here: the page's global is this file's to set
                // a function: run by engine.js where a skin or a 3.0 theme first asks for it
                "const skinsModule = () => (function (module, exports, define) {",
                packed(skins.get().asFile.readText()),
                "return module.exports;",
                "})({ exports: {} }, {}).YoumoSkins;",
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

// a lock that does not match fails the build, and so does a run that would write one where none is committed
rootProject.extensions.configure<org.jetbrains.kotlin.gradle.targets.js.npm.NpmExtension> {
    reportNewPackageLock.set(true)
}

dependencies {
    // minSdk 29; keep in step with minSdk and ime-core's
    signature(variantOf(libs.gummyBears.api29) { artifactType("signature") })
}

// told where by a system property (JVM) or the environment (node), so no absolute path is compiled into anything
val themeDoc = rootProject.layout.projectDirectory.file("docs/theme-format.md")
val testData: String = layout.projectDirectory.dir("src/commonTest/data").asFile.absolutePath
tasks.withType<org.jetbrains.kotlin.gradle.targets.js.testing.KotlinJsTest>().configureEach {
    environment("SCENE_TEST_DATA", testData)
}

// read by path, not off the classpath, so a changed layout or snapshot reruns the tests
val recording = providers.gradleProperty("snapshots.record").getOrElse("false") == "true"
tasks.withType<AbstractTestTask>().configureEach {
    inputs.dir(layout.projectDirectory.dir("src/commonTest/data"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("sceneTestData")
    inputs.dir(layout.projectDirectory.dir("src/commonMain/layouts"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("sceneLayouts")
    inputs.dir(layout.projectDirectory.dir("src/commonMain/themes"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("sceneThemes")
    inputs.dir(rootProject.file("web/theme-maker/examples/layouts"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("layoutExamples")
    inputs.file(rootProject.file("lib/ime-core/src/test/resources/keys-golden.tsv"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
        .withPropertyName("keysGolden")
    if (recording) outputs.upToDateWhen { false }
}

tasks.withType<Test>().configureEach {
    // JVM only: the JS run then compares with what the JVM wrote, so the two agree or fail
    systemProperty("snapshots.record", providers.gradleProperty("snapshots.record").getOrElse("false"))
    systemProperty("scene.testData", testData)
    systemProperty("scene.themeDoc", themeDoc.asFile.absolutePath)
    inputs.file(themeDoc).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("themeDoc")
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

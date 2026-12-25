/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// The evaluation sets, and the uat/ cases replayed through the engine on the app's data. What measures an engine against the sets is lib/engine-rs/eval (youmo-eval).
plugins {
    alias(libs.plugins.kotlin.jvm)
}

// uatTest: uat/ cases replayed on the app's own data; not in `test` or `check`, as it reads the large data :app compiles.
val uatTestSources = sourceSets.create("uatTest")
configurations["uatTestImplementation"].extendsFrom(configurations.implementation.get())
configurations["uatTestRuntimeOnly"].extendsFrom(configurations.runtimeOnly.get())

// the app's engine data directories, published by EngineDataPlugin as :app's engineData; depending on it builds them
val appData = configurations.resolvable("appEngineData")
val appDataScope = configurations.dependencyScope("appEngineDataScope")
appData.configure { extendsFrom(appDataScope.get()) }
dependencies { add(appDataScope.name, project(mapOf("path" to ":app", "configuration" to "engineData"))) }

// what a run over the app's data reads (data, punctuation table, pkgdata, strings, fixtures): uatTest's
fun <T> T.appData() where T : Task, T : JavaForkOptions {
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    val punctuation = rootProject.layout.projectDirectory.file("app/src/main/host-assets/pkgdata/punctuation/punc.mb.zh_CN")
    inputs.file(punctuation).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("punctuation")
    systemProperty("uat.punctuation", punctuation.asFile.absolutePath)
    // read when the task runs: the directories are the tasks' outputs, known once the configuration resolves
    jvmArgumentProviders.add(CommandLineArgumentProvider { listOf("-Duat.assets=" + data.files.joinToString(File.pathSeparator) { it.absolutePath }) })
    // fcitx's own data the app ships, for the host replay's quick input and Unicode
    val pkgdata = rootProject.layout.projectDirectory.dir("app/src/main/host-assets/pkgdata")
    inputs.dir(pkgdata).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("pkgdata")
    systemProperty("uat.fcitx5", pkgdata.asFile.absolutePath)
    // the app's string resources: the parity replay's host texts in the devices' language
    val res = rootProject.layout.projectDirectory.dir("app/src/main/res")
    inputs.files(res.file("values/strings.xml"), res.file("values-zh-rCN/strings.xml")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("strings")
    systemProperty("uat.res", res.asFile.absolutePath)
    val fixtures = rootProject.layout.projectDirectory.dir("uat/fixtures")
    inputs.dir(fixtures).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("fixtures")
    systemProperty("uat.fixtures", fixtures.asFile.absolutePath)
    // the data is mapped, not read in; the sentence models' weights and the word indexes are on the heap
    maxHeapSize = "2g"
}

val uatTest = tasks.register<Test>("uatTest") {
    description = "The uat/ cases replayed through the engine with the app's data."
    group = "verification"
    testClassesDirs = uatTestSources.output.classesDirs
    classpath = uatTestSources.runtimeClasspath
    appData()
}

// the app's data and the work a key does, checked by youmo-eval (`-Pcargo=<path>` where cargo is not on the PATH)
val engineRs = rootProject.layout.projectDirectory.dir("lib/engine-rs")
val cargoEval = tasks.register<Exec>("cargoEval") {
    description = "The measuring tool (youmo-eval), in the profile the bindings' host library is built in."
    workingDir = engineRs.asFile
    val cargo = providers.gradleProperty("cargo").getOrElse("cargo")
    commandLine(cargo, "build", "--profile", "android-dev", "--locked", "-p", "youmo-eval")
    // a toolchain's cargo given by path finds its rustc beside it
    File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
    // cargo's target directory is one build's at a time
    mustRunAfter(":lib:engine-binding:cargoHostFfi")
}

val dataCheck = tasks.register<Exec>("dataCheck") {
    description = "What the app's compiled data must hold (youmo-eval data-check)."
    group = "verification"
    val eval = engineRs.file("target/android-dev/youmo-eval").asFile
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    dependsOn(cargoEval)
    doFirst { commandLine(listOf(eval.absolutePath, "data-check") + data.files.map { it.absolutePath }) }
}

val keyWork = tasks.register<Exec>("keyWork") {
    description = "The work a key does with neighbours read and on 双拼's keyboards, under its ceilings (youmo-eval key-work)."
    group = "verification"
    val eval = engineRs.file("target/android-dev/youmo-eval").asFile
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    val sets = layout.projectDirectory.dir("data")
    dependsOn(cargoEval)
    doFirst { commandLine(eval.absolutePath, "key-work", data.files.first { File(it, "engine/pinyin.data").isFile }.path + "/engine/pinyin.data", sets.asFile.path) }
}

val shuangpinAbbreviations = tasks.register<Exec>("shuangpinAbbreviations") {
    description = "双拼 typed whole reads with 简拼 in the middle as without, on every keyboard (youmo-eval sp-abbreviations)."
    group = "verification"
    val eval = engineRs.file("target/android-dev/youmo-eval").asFile
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    val chat = layout.projectDirectory.file("data/pinyin-chat.tsv").asFile
    dependsOn(cargoEval)
    doFirst {
        val has = { name: String -> data.files.map { File(it, "engine/$name") }.first { it.isFile } }
        commandLine(
            eval.absolutePath, "sp-abbreviations", has("pinyin.data").path, chat.path,
            "--tier", "medium", "--models", has("sentence-model.safetensors").parent,
        )
    }
}

val learnUx = tasks.register<Exec>("learnUx") {
    description = "The scripted behaviour of learning (data/learn-ux) as the learning spec has it (youmo-eval learn-ux --gate)."
    group = "verification"
    val eval = engineRs.file("target/android-dev/youmo-eval").asFile
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    val scripts = layout.projectDirectory.dir("data/learn-ux")
    dependsOn(cargoEval)
    doFirst {
        val has = { name: String -> data.files.map { File(it, "engine/$name") }.first { it.isFile } }
        // the tier a phone starts on
        commandLine(
            eval.absolutePath, "learn-ux", has("pinyin.data").path, scripts.asFile.path, "--gate",
            "--tier", "medium", "--models", has("sentence-model.safetensors").parent,
        )
    }
}

uatTest.configure { dependsOn(dataCheck, keyWork, shuangpinAbbreviations, learnUx) }

dependencies {
    "uatTestImplementation"(project(":lib:ime-core"))
    "uatTestImplementation"(libs.kotlinx.serialization.json)
    "uatTestImplementation"(libs.junit)
    // @Uat, which uat.py jvm reads
    "uatTestImplementation"(testFixtures(project(":lib:ime-core")))
}

// the uat cases through the engine's bindings (a block: hostLib is this task's alone)
run {
    val hostLib = rootProject.file("lib/engine-rs/target/android-dev/" + System.mapLibraryName("youmo_engine_ffi"))
    dependencies {
        "uatTestImplementation"(project(":lib:engine-binding"))
        "uatTestImplementation"(libs.jna)
    }
    uatTest.configure {
        dependsOn(":lib:engine-binding:cargoHostFfi")
        systemProperty("jna.library.path", hostLib.parent)
        // a change to the engine alone runs the cases again, rather than leaving them up to date
        inputs.file(hostLib).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
    }
}

tasks.withType<Test>().configureEach {
    workingDir = projectDir
    // an edit to data/ alone runs them again, rather than leaving them up to date (or from the cache)
    inputs.dir("data").withPathSensitivity(PathSensitivity.RELATIVE)
    testLogging {
        events("failed")
    }
}

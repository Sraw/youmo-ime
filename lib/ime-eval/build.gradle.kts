/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// Measures input engines against the evaluation sets in data/; a host-side tool. `./gradlew :lib:ime-eval:run` lists the commands.
plugins {
    application
    alias(libs.plugins.kotlin.jvm)
}

application {
    mainClass.set("org.fcitx.fcitx5.android.eval.MainKt")
}

tasks.named<JavaExec>("run") {
    // relative paths in --args resolve against this module, where data/ lives
    workingDir = projectDir
}

// uatTest: uat/ cases replayed on the app's own data; not in `test` or `check`, as it reads the large data :app compiles.
val uatTestSources = sourceSets.create("uatTest") {
    compileClasspath += sourceSets["main"].output
    runtimeClasspath += sourceSets["main"].output
}
// the replay writes each case's script in EngineDump's lines (ScriptedEngines), so it reads ime-eval's internals as its tests do
kotlin.target.compilations.getByName("uatTest").associateWith(kotlin.target.compilations.getByName("main"))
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

val uatScripts = layout.buildDirectory.dir("uat-scripts")
// uatRust's copy of the scripts, with its report and both engines' lines: written into uatTest's own output, they would
// change it and make the next uatRust replay every case again
val uatRustDir = layout.buildDirectory.dir("uat-rust")

val uatTest = tasks.register<Test>("uatTest") {
    description = "The uat/ cases replayed through the engine with the app's data."
    group = "verification"
    testClassesDirs = uatTestSources.output.classesDirs
    classpath = uatTestSources.runtimeClasspath
    appData()
    // as :lib:ime-core's tests: an engines' call off the thread that made it fails the case
    systemProperty("youmo.engines.hostThreadStrict", "true")
    // each case's calls into Engines as EngineDump's script (ScriptedEngines), for uatRust
    systemProperty("uat.record", uatScripts.get().asFile.absolutePath)
    outputs.dir(uatScripts).withPropertyName("scripts")
}

// the Rust engine's command line, which uatRust drives (`-Pcargo=<path>` where cargo is not on the PATH)
val engineRs = rootProject.layout.projectDirectory.dir("lib/engine-rs")
val cargoEngine = tasks.register<Exec>("cargoEngine") {
    description = "The Rust engine's command line (youmo-engine), built for release."
    workingDir = engineRs.asFile
    val cargo = providers.gradleProperty("cargo").getOrElse("cargo")
    commandLine(cargo, "build", "--release", "--locked", "-p", "youmo-engine-cli")
    // a toolchain's cargo given by path finds its rustc beside it
    File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
    inputs.property("rustc", rustcVersion(cargo, engineRs.asFile))
    inputs.files(
        fileTree(engineRs) { include("Cargo.*", "core/Cargo.toml", "core/src/**", "voice/Cargo.toml", "voice/src/**", "cli/Cargo.toml", "cli/src/**") },
        // what core reads with include_str!
        fileTree(rootProject.layout.projectDirectory.dir("lib/ime-core/src/main/resources")) { include("**/lattice/coarse.txt", "**/english/misspellings.txt") },
    )
        .withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sources")
    outputs.file(engineRs.file("target/release/youmo-engine"))
}

interface FileOps {
    @get:javax.inject.Inject
    val fs: FileSystemOperations
}
val fileOps = objects.newInstance<FileOps>()

// uatTest's cases replayed by the Rust engine, held line by line to the Kotlin one (specs/rust-engine.md)
tasks.register<JavaExec>("uatRust") {
    description = "The uat/ cases uatTest replayed, through the Rust engine's Engines, held to the Kotlin engine's answers."
    group = "verification"
    dependsOn(uatTest, cargoEngine)
    classpath = sourceSets["main"].runtimeClasspath
    mainClass.set("org.fcitx.fcitx5.android.eval.MainKt")
    val data = appData.get()
    inputs.files(data).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("data")
    doFirst {
        fileOps.fs.sync {
            from(uatScripts)
            into(uatRustDir)
        }
    }
    argumentProviders.add(CommandLineArgumentProvider {
        listOf(
            "uat-rust", uatRustDir.get().asFile.absolutePath, engineRs.file("target/release/youmo-engine").asFile.absolutePath,
            data.files.joinToString(File.pathSeparator) { it.absolutePath },
        )
    })
    maxHeapSize = "2g"
}

tasks.test {
    systemProperty("youmo.engines.hostThreadStrict", "true")
    // voice-post --engine rust held to the Kotlin run (VoicePostRunTest)
    dependsOn(cargoEngine)
    systemProperty("youmo.engine.cli", engineRs.file("target/release/youmo-engine").asFile.absolutePath)
    // the Rust engine's golden files (RustParityTest): `-Pparity.record=true` writes them anew
    val parity = rootProject.file("lib/engine-rs/parity")
    systemProperty("parity.dir", parity.absolutePath)
    systemProperty("parity.record", providers.gradleProperty("parity.record").getOrElse("false"))
    inputs.dir(parity).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("parity")
    // the polish golden VoiceParityTest reads from ime-core: by path, not the working directory; an edit to it runs it again
    val polishGolden = rootProject.file("lib/ime-core/src/test/resources/voice/polish-golden.tsv")
    systemProperty("voice.polishGolden", polishGolden.absolutePath)
    inputs.file(polishGolden).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("polishGolden")
    // the OpenCC dictionaries, read from disk (ChineseConverterGoldenTest): an edit to them alone runs it again
    inputs.dir(rootProject.file("lib/ime-dict-tool/opencc")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("opencc")
    // what the parity tests read from the repository besides parity/, as the Rust tests do: user-imports' fixtures and
    // word lists (UserImportParityTest, UserWordListParityTest), the simplifier's tables (HabitsParityTest)
    inputs.dir(rootProject.file("lib/ime-core/src/test/resources/libime")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("libimeFixtures")
    inputs.dir(rootProject.file("uat/fixtures")).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("uatFixtures")
    // the recorded touches (XR), TouchParityTest's
    val boards = rootProject.file("app/src/test/resources/board")
    systemProperty("board.dir", boards.absolutePath)
    inputs.dir(boards).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("boards")
    inputs.files(rootProject.file("app/src/main/assets/learn/TSCharacters.txt"), rootProject.file("app/src/main/assets/learn/STCharacters.txt"))
        .withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("simplifier")
}

dependencies {
    implementation(project(":lib:ime-core"))
    implementation(libs.kotlinx.serialization.json)
    "uatTestImplementation"(libs.junit)
    // @Uat, which uat.py jvm reads
    "uatTestImplementation"(testFixtures(project(":lib:ime-core")))
    testImplementation(libs.junit)
    // the engine's handwriting test data, rather than a copy to drift
    testImplementation(testFixtures(project(":lib:ime-core")))
}

// the uat cases through the Rust engine's bindings (a block: hostLib is these tasks' alone)
run {
    val hostLib = rootProject.file("lib/engine-rs/target/android-dev/" + System.mapLibraryName("youmo_engine_ffi"))
    dependencies {
        "uatTestImplementation"(project(":lib:engine-binding"))
        "uatTestImplementation"(libs.jna)
    }
    uatTest.configure {
        dependsOn(":lib:engine-binding:cargoHostFfi")
        systemProperty("jna.library.path", hostLib.parent)
        // a change to the Rust engine alone runs `-Puat.engine=rust` again, rather than leaving it up to date
        inputs.file(hostLib).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
        // `-Puat.engine=rust`: every case on the Rust engine (UatEngines.rust)
        providers.gradleProperty("uat.engine").orNull?.let { systemProperty("uat.engine", it) }
        filter { excludeTestsMatching("*.DoorFuzzTest") }
    }
    // G9: random typists on both engines at the door, minutes an input method (DoorFuzzTest; `-Puat.fuzz.seeds=`, `-Puat.fuzz.actions=`)
    tasks.register<Test>("uatFuzz") {
        description = "Random typists on Kotlin's engine and the Rust one's side by side, every step held equal."
        group = "verification"
        testClassesDirs = uatTestSources.output.classesDirs
        classpath = uatTestSources.runtimeClasspath
        appData()
        filter { includeTestsMatching("*.DoorFuzzTest") }
        dependsOn(":lib:engine-binding:cargoHostFfi")
        systemProperty("jna.library.path", hostLib.parent)
        inputs.file(hostLib).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
        systemProperty("youmo.engines.hostThreadStrict", "true")
        listOf("uat.fuzz.seeds", "uat.fuzz.actions").forEach { p -> providers.gradleProperty(p).orNull?.let { systemProperty(p, it) } }
        maxHeapSize = "3g"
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

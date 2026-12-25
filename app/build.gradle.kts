import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.time.Duration
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter
import java.util.jar.JarFile
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    id("youmo.app-convention")
    id("youmo.native-app-convention")
    id("youmo.build-metadata")
    id("youmo.engine-data")
    id("youmo.voice-data")
    id("youmo.handwriting-data")
    id("youmo.asset-packs")
    id("youmo.unit-test-resources")
    alias(libs.plugins.kotlin.parcelize)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.ksp)
    alias(libs.plugins.kover)
    alias(libs.plugins.roborazzi)
}

// Which of [of] shards (1..of) a test class is in, by its outer class's path: a nested class goes with it, and a new class
// needs no list. Two halves of a CI run's time came to 1126 and 1137 s of classes (2026-12)
fun testShard(path: String, of: Int) = Math.floorMod(path.removeSuffix(".class").substringBefore('$').hashCode(), of) + 1

// AGP's unit test tasks and testDebugUnitTestAt29 alike
fun Test.unitTestSettings() {
    maxHeapSize = "3g"
    forkEvery = 40
    // CI's runner has 16 GB: a JVM was seen at 4.2 GB resident and Gradle's at 4, so not three
    maxParallelForks = project.findProperty("testForks")?.toString()?.let {
        it.toIntOrNull()?.takeIf { n -> n >= 1 } ?: error("-PtestForks=<n>: a whole number, 1 or more, not '$it'")
    } ?: 2
    // -PskipExhaustive: KeyMarksEverywhereUatTest left out, half a run's time; CI runs it in key_marks.yml.
    // Not with --tests naming it: the exclusion wins, "No tests found"
    if (project.hasProperty("skipExhaustive")) filter.excludeTestsMatching("org.fcitx.fcitx5.android.uat.KeyMarksEverywhereUatTest")
    // -PtestShard=<k>/<n>: that part of the classes alone, for CI's jobs side by side (checkTestShards holds them to all)
    project.findProperty("testShard")?.toString()?.let { asked ->
        val (k, n) = asked.split('/').mapNotNull { it.toIntOrNull() }.takeIf { it.size == 2 && it[0] in 1..it[1] }
            ?: error("-PtestShard=<k>/<n>: k from 1 to n, not '$asked'")
        exclude { !it.isDirectory && testShard(it.path, n) != k }
    }
    // mockk's agent loaded when the JVM starts: ByteBuddy's attach from a second process at times failed under a full
    // run's load and took every mockk test of that JVM with it; the attach settings stay for an IDE's run without it
    jvmArgs(
        "-Djdk.attach.allowAttachSelf=true", "-XX:+EnableDynamicAgentLoading",
        "-Dsun.tools.attach.attachTimeout=60000",
        // Robolectric's ParcelFileDescriptor reads FileDescriptor.fd by reflection (DetachableFdShadow): at SDK 29 the
        // module system refused it
        "--add-opens=java.base/java.io=ALL-UNNAMED",
    )
    // a test JVM out of memory writes its heap here for the cause; a dir a run, named when it starts (the configuration
    // cache would keep one name); the newest two runs' dirs kept, so the run after an OOM does not take its dump with it
    val oom = layout.buildDirectory.dir("test-oom/$name").get().asFile
    val gcLog = project.hasProperty("testGcLog")
    var run: File? = null
    doFirst {
        val dir = File(oom, LocalDateTime.now().format(DateTimeFormatter.ofPattern("yyyyMMdd-HHmmss")))
        dir.mkdirs()
        run = dir
        oom.listFiles { f -> f.isDirectory }.orEmpty().sortedByDescending { it.lastModified() }.drop(2).forEach { it.deleteRecursively() }
        oom.listFiles { f -> f.name.endsWith(".hprof") }?.forEach { it.delete() }
    }
    jvmArgs("-XX:+ExitOnOutOfMemoryError", "-XX:+HeapDumpOnOutOfMemoryError")
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        val dir = run ?: error("the run's dump dir not made (doFirst)")
        // -PtestGcLog: the test JVM's GC a line a collection, for a leak's trend
        listOf("-XX:HeapDumpPath=${dir.path}/") + if (gcLog) listOf("-Xlog:gc:file=${dir.path}/gc-%p.log:uptime") else emptyList()
    })
    // a run that hangs (one spun in GC with no end) stops
    timeout.set(Duration.ofMinutes(40))
    val test = this
    // the version mockk resolved to
    jvmArgumentProviders.add(CommandLineArgumentProvider {
        // AGP 9.5 lists a second jar of each name, its resources alone: the agent is the one with the manifest's entry
        val agents = test.classpath.files.filter { f ->
            f.name.startsWith("byte-buddy-agent-") &&
                JarFile(f).use { j -> j.manifest?.mainAttributes?.getValue("Premain-Class") != null }
        }
        val agent = agents.singleOrNull()
            ?: error("${test.name}: one byte-buddy-agent expected on the classpath, found ${agents.map { f -> f.name }} (mockk's dependency changed?)")
        listOf("-javaagent:${agent.path}")
    })
    // fixtures found from any working directory (an IDE's run too)
    systemProperty("uat.fixtures", rootProject.file("uat/fixtures").path)
    // read from disk, not the classpath: each an input, so an edit to it alone runs the tests again
    inputs.dir(rootProject.file("uat/fixtures")).withPropertyName("uatFixtures")
        .withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    // the strokes' names, the docs' settings tables, iOS's and HarmonyOS's symbols, the punctuation table the app ships
    // (assets are not on the unit tests' classpath)
    inputs.files(
        rootProject.file("lexicon/stroke-order.tsv"), rootProject.file("docs/settings.md"), rootProject.file("docs/words.md"), rootProject.file("docs/faq.md"), rootProject.file("docs/kb/settings.tsv"), rootProject.file("docs/kb/toolbar.tsv"),
        rootProject.file("ios/Keyboard/Symbols.swift"), rootProject.file("harmony/entry/src/main/ets/ime/Symbols.ets"),
        file("src/main/host-assets/pkgdata/punctuation/punc.mb.zh_CN"),
    ).withPropertyName("repoFiles").withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    inputs.dir(file("schemas")).withPropertyName("roomSchemas")
        .withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    // the theme maker's shared cases (ThemeMakerRulesTest): compared, or with -PupdateThemeMaker written
    systemProperty("themeMaker.testdata", rootProject.file("web/theme-maker/test/testdata").path)
    systemProperty("enginePaint.out", layout.buildDirectory.dir("w1-pixel").get().asFile.path)
    systemProperty("themeMaker.update", project.hasProperty("updateThemeMaker").toString())
    // the group bot's settings map (BotKbSettingsExportTest): compared, or with -PupdateBotKb written
    systemProperty("botKb.dir", rootProject.file("docs/kb").path)
    systemProperty("botKb.update", project.hasProperty("updateBotKb").toString())
    // the golden files the app's tests read; `-Pparity.record=true` writes CandidateFramesParityTest's anew
    systemProperty("parity.dir", rootProject.file("lib/engine-rs/parity").path)
    inputs.dir(rootProject.file("lib/engine-rs/parity")).withPropertyName("parity")
        .withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    systemProperty("parity.record", providers.gradleProperty("parity.record").getOrElse("false"))
    // the built-in themes' files and the scene's test data
    systemProperty("scene.src", rootProject.file("lib/keyboard-scene/src").path)
    inputs.dir(rootProject.file("lib/keyboard-scene/src/commonTest/data")).withPropertyName("sceneTestData")
        .withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    // a change there is a reason to run again, not an up-to-date skip
    inputs.dir(rootProject.file("web/theme-maker")).withPropertyName("themeMaker")
        .withPathSensitivity(org.gradle.api.tasks.PathSensitivity.RELATIVE)
    // ThemeLookScreenshotTest's whole set for the eye: -PthemeShots=<dir>
    systemProperty("themeShots.dir", project.findProperty("themeShots")?.toString().orEmpty())
    // not read through 30 s into a test: PacksUatTest does it itself
    systemProperty("youmo.packs.verify", "off")
}

android {
    namespace = "org.fcitx.fcitx5.android"

    defaultConfig {
        applicationId = "io.github.sraw.youmo"
        // the id without the build type's suffix (.debug): UserDataOrigin's root, for importing backups
        buildConfigField("String", "APPLICATION_ID_ROOT", "\"$applicationId\"")
        // where 这一版已超过半年 sends the user for a newer one: Play's build links to no download outside Play
        buildConfigField("String", "UPDATES_URL", "\"https://github.com/Sraw/youmo-ime/releases\"")
        // Google Play's build (src/play, PlayHooks); a constant, so the other builds compile its branches away
        buildConfigField("boolean", "PLAY", "false")
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        manifestPlaceholders["profileableShell"] = buildProfileable.toString()
    }

    buildFeatures {
        viewBinding = true
        resValues = true
    }

    buildTypes {
        release {
            resValue("mipmap", "app_icon", "@mipmap/ic_launcher")
            resValue("mipmap", "app_icon_round", "@mipmap/ic_launcher_round")
            resValue("string", "app_name", "@string/app_name_release")
            proguardFile("proguard-rules.pro")
        }
        debug {
            resValue("mipmap", "app_icon", "@mipmap/ic_launcher_debug")
            resValue("mipmap", "app_icon_round", "@mipmap/ic_launcher_round_debug")
            resValue("string", "app_name", "@string/app_name_debug")
        }
        // what a release runs like, for the instrumented performance tests: not debuggable, R8's, but the debug key and its
        // own id. Nothing is removed (benchmark-rules.pro): the tests reach members only they use
        create("benchmark") {
            initWith(getByName("release"))
            applicationIdSuffix = ".bench"
            signingConfig = signingConfigs.getByName("debug")
            isDebuggable = false
            isShrinkResources = false
            matchingFallbacks += listOf("release")
            resValue("string", "app_name", "@string/app_name_bench")
            proguardFile("benchmark-rules.pro")
        }
        // Google Play's: the release with the text pack as a fast-follow asset pack (:textpack), arm64's AAB (bundlePlay),
        // imported once Play has downloaded it by src/play's BundledPackProvider
        create("play") {
            initWith(getByName("release"))
            matchingFallbacks += listOf("release")
            buildConfigField("String", "UPDATES_URL", "\"https://play.google.com/store/apps/details?id=io.github.sraw.youmo\"")
            buildConfigField("boolean", "PLAY", "true")
        }
    }
    assetPacks += ":textpack"
    testBuildType = providers.gradleProperty("youmo.testBuildType").getOrElse("debug")

    // No network permission at all. The big data is in the resource packs the user imports (AssetPacksPlugin).

    // lib/handwriting and lib/funasr each ship the NDK's libc++_shared, the same file from the same NDK
    packaging.jniLibs.pickFirsts += "**/libc++_shared.so"

    androidResources {
        // Android 13's per-app languages are xml/locales_config.xml: generated, they would offer the partial translations too
        @Suppress("UnstableApiUsage")
        generateLocaleConfig = false
        // zh-HK/zh-MO still resolve to values-zh-rTW through Android's Hant script matching
        localeFilters += listOf("en") + Versions.translations.map { it.replace("_", "-r") }
    }

    testOptions {
        unitTests {
            // Off on purpose: a plain JVM test that reaches an android.jar stub fails loudly instead of getting false/0/null
            // back and passing for the wrong reason. Anything that needs the framework runs under Robolectric.
            isReturnDefaultValues = false
            // Also off: on, :app:test depended on the merged-assets pipeline; the resources reach Robolectric without the assets
            // instead (unit-test-resources).
            isIncludeAndroidResources = false
            // Robolectric keeps what each test's keyboard left in the app's objects till the JVM ends: the heap and forkEvery
            // are in unitTestSettings (top of this file), which testDebugUnitTestAt29 gets too
            all { it.unitTestSettings() }
        }
    }
    // fcitx's built-in data the Kotlin host reads (host-assets.md)
    sourceSets.getByName("main").assets.srcDir("src/main/host-assets")
    // the evaluation sets, for EngineEvalRunner (lib/ime-eval/run-on-device.sh)
    sourceSets.getByName("androidTest").assets.srcDir("../lib/ime-eval/data")
    // what the JVM tests and the instrumented ones both run
    sourceSets.getByName("test").kotlin.srcDir("src/sharedTest/java")
    sourceSets.getByName("androidTest").kotlin.srcDir("src/sharedTest/java")
    // the benchmark build types into debug's field (TypingHostActivity) and has its manifest; voice clips are heard only
    // in a debug build (BuildConfig.DEBUG)
    sourceSets.getByName("benchmark") {
        kotlin.srcDir("src/debug/java")
        manifest.srcFile("src/debug/AndroidManifest.xml")
    }
}

// 0.3.x's native host put fcitx's data here, untracked, so an old checkout still has them and they would be packed.
// Stop rather than filter.
listOf("src/main/assets/usr", "src/main/assets/descriptor.json").map(::file).filter { it.exists() }.let { left ->
    check(left.isEmpty()) { "0.3.x leftovers would go into the APK, delete them: ${left.joinToString()}" }
}

// TablesSettingsUatTest runs the real engine on build/generated's blobs, and TestShelves links them into the tests'
// text pack: as inputs they are built first (a fresh checkout had none and the test's lookups failed quietly)
tasks.withType<Test>().matching { it.name.endsWith("UnitTest") || it.name.endsWith("UnitTestAt29") }.configureEach {
    inputs.files(tasks.named("compileEngineData"), tasks.named("compileEngineTables"))
        .withPathSensitivity(PathSensitivity.RELATIVE)
}

// unit_test.yml runs testDebugUnitTest in shards: each class in exactly one of those it names, or this fails
tasks.register("checkTestShards") {
    group = "verification"
    description = "Every debug unit test class is in exactly one of CI's shards"
    val workflow = rootProject.file(".github/workflows/unit_test.yml")
    val classes = files(provider { tasks.named<Test>("testDebugUnitTest").get().testClassesDirs }).asFileTree
    inputs.file(workflow).withPathSensitivity(PathSensitivity.NONE)
    inputs.files(classes).withPathSensitivity(PathSensitivity.RELATIVE)
    doLast {
        val shards = Regex("""-PtestShard=(\d+)/(\d+)""").findAll(workflow.readText())
            .map { it.groupValues[1].toInt() to it.groupValues[2].toInt() }.toList()
        val count = shards.associateWith { 0 }.toMutableMap()
        val wrong = mutableListOf<String>()
        classes.matching { include("**/*.class") }.visit {
            if (isDirectory) return@visit
            val of = shards.filter { (k, n) -> testShard(path, n) == k }
            if (of.size == 1) count.merge(of[0], 1, Int::plus) else wrong += "$path: $of"
        }
        check(wrong.isEmpty()) { "${wrong.size} test classes not in exactly one of $workflow's shards $shards:\n" + wrong.take(20).joinToString("\n") }
        check(count.values.sum() > 0) { "no test classes found" }
        logger.lifecycle("test classes by shard: $count")
    }
}

// Android 10 (minSdk 29) must keep working, so every Robolectric test runs at 29 as well as 35. One SDK a JVM:
// robolectric.enabledSdks puts 29 in :app:testDebugUnitTestAt29 (both in one JVM ran out of memory and broke
// native SQLite across the sandboxes). A pin outside 29..36 then runs in neither, unreported.
tasks.withType<Test>().matching { it.name.endsWith("UnitTest") }.configureEach {
    systemProperty("robolectric.enabledSdks", "30,31,32,33,34,35,36")
}
tasks.register<Test>("testDebugUnitTestAt29") {
    group = "verification"
    description = "The debug unit tests at SDK 29 (minSdk) alone"
    // a benchmark testBuildType (perf.py) has no debug unit tests, and realizing every Test task reaches this one
    val base = tasks.findByName("testDebugUnitTest") as Test?
    if (base == null) {
        // otherwise verifyApp29 would pass on no tests at all
        check(providers.gradleProperty("youmo.testBuildType").getOrElse("debug") != "debug") {
            "testDebugUnitTest is missing: testDebugUnitTestAt29 would run nothing"
        }
        return@register
    }
    testClassesDirs = base.testClassesDirs
    classpath = base.classpath
    unitTestSettings()
    systemProperty("robolectric.enabledSdks", "29")
    // one sandbox a JVM: another graphics mode in the same JVM found Robolectric's native runtime loaded into the first
    // one's class loader (UnsatisfiedLinkError). Nothing is compared at 29, so every test there draws natively.
    systemProperty("robolectric.graphicsMode", "NATIVE")
    useJUnit()
}

// The layouts the scene engine draws and the built-in themes: one copy, lib/keyboard-scene's; raw resources, so
// Robolectric reads them too (the unit tests get the app's resources, not its assets)
abstract class SceneLayoutsTask : DefaultTask() {
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val layouts: ConfigurableFileCollection

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NAME_ONLY)
    abstract val themes: ConfigurableFileCollection

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun copy() {
        val raw = outputDir.get().dir("raw").asFile
        raw.deleteRecursively()
        raw.mkdirs()
        // a resource's name has no `-`: grouped-bottom.xml is scene_layout_grouped_bottom (SceneLayouts.RAW)
        layouts.forEach { it.copyTo(File(raw, "scene_layout_${it.name.replace('-', '_')}")) }
        themes.forEach { it.copyTo(File(raw, "scene_theme_${it.name.replace('-', '_')}")) }
    }
}

val sceneLayouts = tasks.register<SceneLayoutsTask>("copySceneLayouts") {
    layouts.from(rootProject.fileTree("lib/keyboard-scene/src/commonMain/layouts") { include("*.xml") })
    themes.from(rootProject.fileTree("lib/keyboard-scene/src/commonMain/themes") { include("*.xml") })
    outputDir.set(layout.buildDirectory.dir("generated/scene-layouts"))
}

androidComponents {
    // the benchmark build is timed on a device only: its unit tests would be release's again
    beforeVariants(selector().withBuildType("benchmark")) { variant ->
        variant.hostTests[com.android.build.api.variant.HostTestBuilder.UNIT_TEST_TYPE]?.enable = false
    }
    // the asset pack's src/main/assets is read with no task behind it (textpack/build.gradle.kts)
    onVariants(selector().withBuildType("play")) { variant ->
        val name = variant.name.replaceFirstChar(Char::uppercase)
        tasks.matching { (it.name.contains("AssetPack", ignoreCase = true) && it.name.contains(name)) || it.name == "bundle$name" }
            .configureEach { dependsOn(":textpack:syncTextPack") }
        // Play never takes a version code twice: a release rebuilt after its AAB was uploaded goes up by this (-Pyoumo.playVersionCodeBump=1)
        providers.gradleProperty("youmo.playVersionCodeBump").orNull?.toInt()?.let { bump ->
            variant.outputs.forEach { it.versionCode.set(Versions.playVersionCode(bump)) }
        }
    }
    // src/play has no unit test and the rest is release's: verifyPlay compiles it
    beforeVariants(selector().withBuildType("play")) { variant ->
        variant.hostTests[com.android.build.api.variant.HostTestBuilder.UNIT_TEST_TYPE]?.enable = false
    }
    onVariants { variant ->
        variant.sources.res?.addGeneratedSourceDirectory(sceneLayouts, SceneLayoutsTask::outputDir)
        // The build type's resValues point at launcher resources in the app's own resource set; copied into the androidTest
        // APK they cannot be resolved and linking fails. The test APK has no launcher, so drop them there.
        variant.androidTest?.resValues?.empty()
    }
}

ksp {
    arg("room.schemaLocation", "$projectDir/schemas")
}

dependencies {
    "playImplementation"(libs.play.assetDelivery)
    implementation(project(":lib:ime-core"))
    implementation(project(":lib:funasr"))
    ksp(project(":codegen"))
    implementation(libs.kotlinx.coroutines)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.androidx.activity)
    implementation(libs.androidx.appcompat)
    implementation(libs.androidx.autofill)
    implementation(libs.androidx.constraintlayout)
    implementation(libs.androidx.coordinatorlayout)
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.viewmodel)
    implementation(libs.androidx.lifecycle.livedata)
    implementation(libs.androidx.lifecycle.runtime)
    implementation(libs.androidx.lifecycle.common)
    implementation(libs.androidx.lifecycle.service)
    implementation(libs.androidx.navigation.fragment)
    implementation(libs.androidx.navigation.ui)
    implementation(libs.androidx.paging)
    implementation(libs.androidx.preference)
    implementation(libs.androidx.recyclerview)
    ksp(libs.androidx.room.compiler)
    implementation(libs.androidx.room.runtime)
    implementation(libs.androidx.room.ktx)
    implementation(libs.androidx.room.paging)
    implementation(libs.androidx.startup)
    implementation(libs.androidx.viewpager2)
    implementation(libs.material)
    implementation(libs.flexbox)
    implementation(libs.dependency)
    implementation(libs.timber)
    implementation(libs.splitties.bitflags)
    implementation(libs.splitties.dimensions)
    implementation(libs.splitties.resources)
    implementation(libs.splitties.views.dsl)
    implementation(libs.splitties.views.dsl.appcompat)
    implementation(libs.splitties.views.dsl.constraintlayout)
    implementation(libs.splitties.views.dsl.coordinatorlayout)
    implementation(libs.splitties.views.dsl.recyclerview)
    implementation(libs.splitties.views.recyclerview)
    implementation(libs.aboutlibraries.core)
    testImplementation(libs.junit)
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.mockk)
    testImplementation(libs.turbine)
    testImplementation(libs.robolectric)
    testImplementation(libs.roborazzi)
    testImplementation(libs.roborazzi.junit.rule)
    testImplementation(testFixtures(project(":lib:ime-core")))
    androidTestImplementation(libs.androidx.test.runner)
    androidTestImplementation(libs.androidx.test.rules)
    androidTestImplementation(libs.androidx.test.core)
    androidTestImplementation(libs.androidx.test.uiautomator)
    androidTestImplementation(libs.androidx.lifecycle.testing)
    androidTestImplementation(libs.junit)
}

configurations {
    all {
        exclude(group = "androidx.profileinstaller", module = "profileinstaller")
        exclude(group = "com.louiscad.splitties", module = "splitties-appctx")
        exclude(group = "com.louiscad.splitties", module = "splitties-systemservices")
    }
}

// The Rust engine's binding for an ABI's NDK target (lib/engine-rs/ffi), each ABI's .so under outputDir as jniLibs
// lays them out; the copy there keeps its symbols for simpleperf, the APK's is stripped when packed
abstract class CargoNdkTask : DefaultTask() {
    @get:Inject
    abstract val exec: ExecOperations

    @get:Input
    abstract val cargo: Property<String>

    /** The compiler's version: a new one builds again, as cargo itself would. */
    @get:Input
    abstract val rustc: Property<String>

    @get:Input
    abstract val profile: Property<String>

    /** The debug and benchmark builds' seams (slowed writes), which a release's binding leaves out. */
    @get:Input
    abstract val seams: Property<Boolean>

    @get:Input
    abstract val abis: ListProperty<String>

    @get:Input
    abstract val ndk: Property<String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val workspace: DirectoryProperty

    /** [builtPathNames]: this machine's alone, so no input: what is built is the same without them. */
    @get:Internal
    abstract val pathNames: ListProperty<String>

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun build() {
        val out = outputDir.get().asFile
        out.deleteRecursively()
        val cargo = cargo.get()
        exec.exec {
            workingDir = workspace.get().asFile
            commandLine(
                listOf(cargo, "ndk") + abis.get().flatMap { listOf("-t", it) } +
                    listOf("-P", Versions.minSdk.toString(), "-o", out.path) +
                    listOf("build", "--locked", "--profile", profile.get(), "--lib", "-p", "youmo-engine-ffi") +
                    if (seams.get()) listOf("--features", "debug-seams") else emptyList(),
            )
            environment("ANDROID_NDK_HOME", ndk.get())
            // the encoded form, since a path may have a space; cargo then reads no RUSTFLAGS, so what it says goes along
            val given = System.getenv("CARGO_ENCODED_RUSTFLAGS")?.split(FLAG_END) ?: System.getenv("RUSTFLAGS").orEmpty().split(' ')
            environment("CARGO_ENCODED_RUSTFLAGS", (given.filter { it.isNotEmpty() } + pathNames.get().map { "--remap-path-prefix=$it" }).joinToString(FLAG_END))
            // a toolchain's cargo given by path finds its rustc beside it; cargo-ndk is found in cargo's own bin
            File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
        }
    }

    private companion object {
        const val FLAG_END = "\u001f"
    }
}

// The licences of the crates in the engine's library, with their texts, as the licences page shows them (raw/rust_licenses.json)
abstract class RustLicensesTask : DefaultTask() {
    @get:Inject
    abstract val exec: ExecOperations

    @get:Input
    abstract val cargo: Property<String>

    @get:InputFiles
    @get:PathSensitive(PathSensitivity.RELATIVE)
    abstract val sources: ConfigurableFileCollection

    @get:Internal
    abstract val script: RegularFileProperty

    @get:OutputDirectory
    abstract val outputDir: DirectoryProperty

    @TaskAction
    fun write() {
        val raw = outputDir.get().dir("raw").asFile
        raw.mkdirs()
        val cargo = cargo.get()
        exec.exec {
            commandLine("python3", script.get().asFile.path, "android", File(raw, "rust_licenses.json").path)
            environment("CARGO", cargo)
            File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
        }
    }
}

// Every ABI of the APK (or Play's AAB) has the engine's library and JNA's, without which no Chinese is typed, and every
// library there loads on 16 KB pages. The ELF headers are read, not zipalign's: legacy packaging compresses the .so, which
// `zipalign -P 16` skips.
abstract class CheckEngineLibsTask : DefaultTask() {
    @get:Optional
    @get:InputFiles
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val apkDir: DirectoryProperty

    /** An AAB, in place of [apkDir]'s APKs. */
    @get:Optional
    @get:InputFile
    @get:PathSensitive(PathSensitivity.NONE)
    abstract val bundle: RegularFileProperty

    @get:Internal
    abstract val loader: Property<com.android.build.api.variant.BuiltArtifactsLoader>

    /**
     * A released build's: the directories it was built from, which nothing in the package may name ([builtPathNames]), and its
     * libraries have to be stripped of their line tables. Empty for another build's: neither is looked for.
     */
    @get:Input
    abstract val directories: ListProperty<String>

    @get:OutputFile
    abstract val report: RegularFileProperty

    @TaskAction
    fun check() {
        val aab = bundle.orNull?.asFile
        val archives = aab?.let(::listOf) ?: loader.get().load(apkDir.get())?.elements?.map { File(it.outputFile) }.orEmpty()
        if (archives.isEmpty()) throw GradleException("no APK in ${apkDir.get().asFile}")
        val problems = archives.flatMap { file -> problemsIn(file, if (aab == null) "lib" else "base/lib").map { "${file.name}: $it" } } +
            archives.flatMap { file -> naming(file).map { "${file.name}: $it" } }
        if (problems.isNotEmpty()) throw GradleException("the app's libraries:\n" + problems.joinToString("\n"))
        report.get().asFile.writeText(archives.joinToString("\n", postfix = "\n") { it.name })
    }

    // a piece at a time, since the AAB's text pack is hundreds of MB; each begins with the last one's end, where a path may be cut
    private fun naming(archive: File): List<String> = ZipFile(archive).use { zip ->
        val sought = directories.get().map { "$it/" }
        val chunk = ByteArray(CHUNK)
        fun found(entry: ZipEntry): String? {
            zip.getInputStream(entry).use { input ->
                var end = ""
                var read = input.readNBytes(chunk, 0, CHUNK)
                while (read > 0) {
                    // a byte a character, so a path is found in any file
                    val text = end + String(chunk, 0, read, Charsets.ISO_8859_1)
                    sought.map(text::indexOf).filter { it >= 0 }.minOrNull()?.let { at -> return text.drop(at).take(120).takeWhile { it in ' '..'~' } }
                    end = text.takeLast(sought.maxOf { it.length } - 1)
                    read = input.readNBytes(chunk, 0, CHUNK)
                }
            }
            return null
        }
        if (sought.isEmpty()) return emptyList()
        zip.entries().asSequence().filterNot { it.isDirectory || LISTS.matches(it.name) }
            .mapNotNull { entry -> found(entry)?.let { "${entry.name} names $it" } }.toList()
    }

    private fun problemsIn(archive: File, root: String): List<String> = ZipFile(archive).use { zip ->
        val libs = zip.entries().asSequence().mapNotNull { Regex("$root/([^/]+)/([^/]+\\.so)").matchEntire(it.name)?.destructured }
            .groupBy({ (abi, _) -> abi }, { (_, name) -> name }).toSortedMap()
        if (libs.isEmpty()) return@use listOf("no $root/<abi>/ at all")
        libs.flatMap { (abi, names) ->
            (LIBS + names).distinct().mapNotNull { name ->
                val entry = zip.getEntry("$root/$abi/$name") ?: return@mapNotNull "$root/$abi/$name missing"
                val library = zip.getInputStream(entry).use { it.readBytes() }
                val aligns = loadAligns(library)
                when {
                    aligns == null -> "$root/$abi/$name is no ELF"
                    aligns.isEmpty() -> "$root/$abi/$name has no PT_LOAD"
                    // 16 KB pages are 64-bit devices' alone; the NDK links 32-bit ABIs at 4 KB
                    "64" in abi && aligns.any { it < PAGE } -> "$root/$abi/$name PT_LOAD p_align ${aligns.min()} < $PAGE"
                    // AGP packs a library as it is, with a warning alone, where it finds no strip
                    directories.get().isNotEmpty() && hasLineTables(library) -> "$root/$abi/$name is not stripped"
                    else -> null
                }
            }
        }
    }

    // by the section's name in the table of names: the text ".debug_line" is in the engine's own data as well
    private fun hasLineTables(b: ByteArray): Boolean {
        val wide = b[4].toInt() == 2
        val buf = ByteBuffer.wrap(b).order(if (b[5].toInt() == 2) ByteOrder.BIG_ENDIAN else ByteOrder.LITTLE_ENDIAN)
        val headers = (if (wide) buf.getLong(40) else buf.getInt(32).toLong()).toInt()
        fun half(at: Int) = buf.getShort(at).toInt() and 0xffff
        val (size, count, names) = (if (wide) 58 else 46).let { Triple(half(it), half(it + 2), half(it + 4)) }
        if (headers == 0 || count == 0) return false
        fun word(section: Int, at: Int) = buf.getInt(headers + section * size + at)
        val table = if (wide) buf.getLong(headers + names * size + 24).toInt() else word(names, 16)
        return (0 until count).any { section ->
            val at = table + word(section, 0)
            LINES.indices.all { b[at + it] == LINES[it].code.toByte() }
        }
    }

    // each PT_LOAD's p_align; null for no ELF (a header or program-header table cut short too)
    private fun loadAligns(b: ByteArray): List<Long>? {
        if (b.size < 52 || b[0] != 0x7f.toByte() || b[1] != 'E'.code.toByte() || b[2] != 'L'.code.toByte() || b[3] != 'F'.code.toByte()) return null
        val wide = b[4].toInt() == 2
        if (wide && b.size < 64) return null
        val buf = ByteBuffer.wrap(b).order(if (b[5].toInt() == 2) ByteOrder.BIG_ENDIAN else ByteOrder.LITTLE_ENDIAN)
        val phoff = if (wide) buf.getLong(32) else buf.getInt(28).toLong() and 0xffffffffL
        val phentsize = buf.getShort(if (wide) 54 else 42).toInt() and 0xffff
        val phnum = buf.getShort(if (wide) 56 else 44).toInt() and 0xffff
        if (phoff < 0 || phoff + phnum.toLong() * phentsize > b.size || phentsize < (if (wide) 56 else 32)) return null
        return (0 until phnum).map { phoff.toInt() + it * phentsize }.filter { buf.getInt(it) == PT_LOAD }
            .map { if (wide) buf.getLong(it + 48) else buf.getInt(it + 28).toLong() and 0xffffffffL }
    }

    private companion object {
        const val LINES = ".debug_line"
        const val CHUNK = 1 shl 20

        // the entries' own names, base/root/... among them, which a home of /root would find
        val LISTS = Regex("META-INF/[^/]+\\.(MF|SF)")
        val LIBS = listOf("libyoumo_engine_ffi.so", "libjnidispatch.so")
        const val PAGE = 16_384L
        const val PT_LOAD = 1
    }
}

// A released build with what reads its crash reports, R8's mapping and the libraries before they are stripped, kept by
// tools/keep-release.sh, which fails where one is missing
abstract class KeepReleaseTask : DefaultTask() {
    @get:Inject
    abstract val exec: ExecOperations

    @get:Optional
    @get:InputFiles
    abstract val apkDir: DirectoryProperty

    /** An AAB, in place of [apkDir]'s APKs. */
    @get:Optional
    @get:InputFile
    abstract val bundle: RegularFileProperty

    @get:Internal
    abstract val loader: Property<com.android.build.api.variant.BuiltArtifactsLoader>

    @get:InputFiles
    abstract val mapping: RegularFileProperty

    @get:InputFiles
    abstract val libraries: DirectoryProperty

    @get:Input
    abstract val platform: Property<String>

    @get:Input
    abstract val versionName: Property<String>

    @get:Input
    abstract val versionCode: Property<Int>

    @get:Input
    abstract val tools: Property<String>

    @get:Internal
    abstract val script: RegularFileProperty

    @TaskAction
    fun keep() {
        val packages = bundle.orNull?.asFile?.let(::listOf) ?: loader.get().load(apkDir.get())?.elements?.map { File(it.outputFile) }.orEmpty()
        // several ABIs' APKs together, in their directory
        val kept = packages.singleOrNull() ?: apkDir.get().asFile
        // an AAB's name is the same either way
        val unsigned = if (bundle.isPresent) !signed(kept) else packages.any { it.name.endsWith("-unsigned.apk") }
        exec.exec {
            commandLine(
                script.get().asFile.path, platform.get(), versionName.get(), "${versionCode.get()}" + if (unsigned) "-unsigned" else "", kept.path,
                mapping.get().asFile.path, libraries.get().asFile.path,
            )
            environment("KEEP_TOOLS", tools.get())
        }
    }

    private fun signed(bundle: File) = ZipFile(bundle).use { zip -> zip.entries().asSequence().any { SIGNATURE.matches(it.name) } }

    private companion object {
        val SIGNATURE = Regex("META-INF/[^/]+\\.(RSA|EC|DSA)")
    }
}

// The Rust engine is every build's (`-Pcargo=<path>` where cargo is not on the PATH): its .so for each build type's ABIs,
// release's from cargo's release profile without the test seams
run {
    val engineRs = rootProject.layout.projectDirectory.dir("lib/engine-rs")
    // not a CI machine's home: the prebuilt onnxruntime was built in GitHub's /home/runner too
    val builtFrom = builtPathNames.map { it.substringBeforeLast('=') }.filter { it != System.getProperty("user.home") || !providers.environmentVariable("CI").isPresent } +
        gradle.gradleUserHomeDir.path
    val cargoNdk = mapOf("debug" to "android-dev", "benchmark" to "android-bench", "release" to "release", "play" to "release").mapValues { (buildType, cargoProfile) ->
        tasks.register<CargoNdkTask>("cargoNdk" + buildType.replaceFirstChar { it.uppercase() }) {
            description = "The Rust engine's binding for the $buildType build, cargo profile $cargoProfile."
            cargo.set(providers.gradleProperty("cargo").orElse("cargo"))
            rustc.set(rustcVersion(providers.gradleProperty("cargo").getOrElse("cargo"), engineRs.asFile))
            profile.set(cargoProfile)
            seams.set(buildType != "release" && buildType != "play")
            abis.set(Versions.buildABIs(buildAbiOverride).toList())
            ndk.set(androidComponents.sdkComponents.ndkDirectory.map { it.asFile.path })
            sources.from(fileTree(engineRs) { include("Cargo.*", "*/Cargo.toml", "core/src/**", "kernel/src/**", "ffi/src/**", "ffi/build.rs", "host/src/**", "board/src/**", "scene/src/**", "settings/src/**",
                "backup/src/**", "backup/door/**", "zip/src/**", "pack/src/**", "pack/build.rs", "replay/src/**", "voice/src/**") })
            // what core reads with include_str!
            sources.from(fileTree(rootProject.layout.projectDirectory.dir("lib/ime-core/src/main/resources")) { include("**/lattice/coarse.txt", "**/english/misspellings.txt") })
            // what youmo-pack's build.rs reads: the trusted keys and the formats
            sources.from(fileTree(rootProject.layout.projectDirectory.dir("app")) { include("pack-keys/*.pub", "packs.properties") })
            sources.from(fileTree(rootProject.layout.projectDirectory.dir("lib/keyboard-scene/src/commonMain")) { include("layouts/*.xml", "themes/*.xml") })
            workspace.set(engineRs)
            pathNames.set(builtPathNames)
            outputDir.set(layout.buildDirectory.dir("rust/$buildType/jniLibs"))
        }
    }
    val rustLicenses = tasks.register<RustLicensesTask>("rustLicenses") {
        cargo.set(providers.gradleProperty("cargo").orElse("cargo"))
        script.set(layout.projectDirectory.file("licenses/licenses.py"))
        sources.from(script, fileTree("licenses/texts"), fileTree(engineRs) { include("Cargo.*", "*/Cargo.toml") })
        outputDir.set(layout.buildDirectory.dir("generated/rust-licenses"))
    }
    androidComponents.onVariants { variant ->
        variant.sources.res?.addGeneratedSourceDirectory(rustLicenses, RustLicensesTask::outputDir)
        cargoNdk[variant.buildType]?.let { variant.sources.jniLibs?.addGeneratedSourceDirectory(it, CargoNdkTask::outputDir) }
        val name = variant.name.replaceFirstChar { it.uppercase() }
        val released = variant.buildType == "release" || variant.buildType == "play"
        val check = tasks.register<CheckEngineLibsTask>("check${name}EngineLibs") {
            if (released) directories.set(builtFrom)
            description = "The $name APK's libraries: the engine's for each ABI, all 16 KB aligned."
            apkDir.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.APK))
            loader.set(variant.artifacts.getBuiltArtifactsLoader())
            report.set(layout.buildDirectory.file("intermediates/engine-libs/$name.txt"))
            // it writes beside the APK, which this reads as a directory
            mustRunAfter(tasks.matching { it.name == "generateBuildMetadata$name" })
        }
        tasks.matching { it.name == "assemble$name" }.configureEach { dependsOn(check) }
        fun keep(task: String, what: String, configure: KeepReleaseTask.() -> Unit) = tasks.register<KeepReleaseTask>(task) {
            description = "The $name $what with its symbols, kept in releases/ (tools/keep-release.sh)."
            mapping.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.OBFUSCATION_MAPPING_FILE))
            libraries.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.MERGED_NATIVE_LIBS))
            versionName.set(variant.outputs.first().versionName)
            versionCode.set(variant.outputs.first().versionCode)
            tools.set("NDK ${android.ndkVersion}, build tools ${android.buildToolsVersion}, Gradle ${gradle.gradleVersion}")
            script.set(rootProject.layout.projectDirectory.file("tools/keep-release.sh"))
            configure()
        }
        if (variant.buildType == "release") {
            val keep = keep("keep$name", "APK without packs") {
                platform.set("android")
                apkDir.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.APK))
                loader.set(variant.artifacts.getBuiltArtifactsLoader())
                dependsOn(check)
            }
            tasks.matching { it.name == "assemble$name" || it.name == "releaseBundles" }.configureEach { dependsOn(keep) }
        }
        // the build Google Play gets is an AAB, which no assemble task makes
        if (variant.buildType == "play") {
            val bundleCheck = tasks.register<CheckEngineLibsTask>("check${name}BundleLibs") {
                description = "The $name AAB's libraries: the engine's for each ABI, all 16 KB aligned."
                bundle.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.BUNDLE))
                directories.set(builtFrom)
                report.set(layout.buildDirectory.file("intermediates/engine-libs/${name}Bundle.txt"))
            }
            val keep = keep("keep${name}Bundle", "AAB") {
                platform.set("play")
                bundle.set(variant.artifacts.get(com.android.build.api.artifact.SingleArtifact.BUNDLE))
                dependsOn(bundleCheck)
            }
            tasks.matching { it.name == "bundle$name" }.configureEach { dependsOn(keep) }
        }
    }
    dependencies {
        implementation(project(":lib:engine-binding"))
        implementation(variantOf(libs.jna) { artifactType("aar") })
        // the JVM tests load the host's build (cargoHostFfi) through JNA's jar
        testImplementation(libs.jna)
    }
    val hostLib = engineRs.file("target/android-dev/" + System.mapLibraryName("youmo_engine_ffi")).asFile
    tasks.withType<Test>().configureEach {
        dependsOn(":lib:engine-binding:cargoHostFfi")
        systemProperty("jna.library.path", hostLib.parent)
        // a change to the engine alone leaves the generated Kotlin as it was: the library itself runs them again
        inputs.file(hostLib).withPathSensitivity(PathSensitivity.NONE).withPropertyName("library")
    }
}

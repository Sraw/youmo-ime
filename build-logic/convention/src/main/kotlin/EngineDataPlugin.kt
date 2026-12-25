/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import com.android.build.api.dsl.ApplicationExtension
import com.android.build.api.variant.ApplicationAndroidComponentsExtension
import org.gradle.api.DefaultTask
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.Directory
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFile
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.provider.ListProperty
import org.gradle.api.provider.Property
import org.gradle.api.provider.Provider
import org.gradle.api.tasks.CacheableTask
import org.gradle.api.tasks.Exec
import org.gradle.api.tasks.Input
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.OutputFile
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.api.tasks.TaskProvider
import org.gradle.kotlin.dsl.configure
import org.gradle.kotlin.dsl.getByType
import org.gradle.kotlin.dsl.named
import org.gradle.kotlin.dsl.register
import org.gradle.process.ExecOperations
import org.gradle.work.DisableCachingByDefault
import java.io.File
import java.util.Properties
import javax.inject.Inject

/** Compiles the engine's data into `engine/`, stored uncompressed so the engine maps it out of the APK. */
class EngineDataPlugin : Plugin<Project> {

    private class Download(val url: String, val sha256: String, val file: String)

    private class Source(val name: String, sha256: String, val files: List<String>) {
        val download = Download(BASE_URL + name, sha256, name)
    }

    companion object {
        const val COMPILE_TASK = "compileEngineData"

        /** The app's consumable configuration of the engine data's directories (`project(":app", DATA_CONFIGURATION)`). */
        const val DATA_CONFIGURATION = "engineData"
        const val DOWNLOADS_TASK = "downloadEngineData"
        private const val BASE_URL = "https://download.fcitx-im.org/data/"
        private const val RELEASES_URL = "https://github.com/Sraw/youmo-ime/releases/download/"

        // as libime's data/CMakeLists.txt had them (libime 1.1.15-14-g65003b6)
        private val DICT = Source(
            "dict-20260703.tar.zst",
            "c686cab6df8964c48d596f57d205bac31fc72870b06a83017e44503df8c09697",
            listOf("dict_sc.txt", "dict_extb.txt"),
        )
        private val TABLE = Source(
            "table-20240108.tar.zst",
            "3e9d87b04a393f131723472c8eaa860dd23c378a3d4f6a9005513b2a95b3614b",
            listOf("cj", "erbi", "wbpy", "wbx", "zrm").map { "$it.txt" },
        )
        // the language model engine-data.sh made, as the tar CMake unpacks; a fixed tag, not "latest"
        private const val LM_RELEASE = "engine-data-20261005-3"
        private val LM = Download(
            "$RELEASES_URL$LM_RELEASE/lm.tar.zst",
            "be95e2528a7c3e0b0d466e9547399a72b05c21131e09f156ac10fa5d84052b67",
            "engine-data/$LM_RELEASE-lm.tar.zst",
        )
        private const val LM_FILE = "lm.arpa"
        private const val WORDS_TASK = "downloadEngineWords"
        // the curated new words (lexicon/add.tsv) packed for that model: a layer of pinyin.data
        private const val WORDS_RELEASE = "words-202612"
        private val WORDS = Download(
            "$RELEASES_URL$WORDS_RELEASE/youmo-new.words",
            "5f86ffd67f064f031684fca67f389723ca6ca8f186334299ddc80a4c4f08502f",
            "engine-data/$WORDS_RELEASE-youmo-new.words",
        )

        // rime-stroke (LGPL-3.0): the check of charinfo.data's orders; stroke-kinds.tsv was derived from it
        private const val STROKES_COMMIT = "1e8fff9b9494ddec23b0cbc526bcfd8171a6fd48"
        private val STROKES = Download(
            "https://raw.githubusercontent.com/rime/rime-stroke/$STROKES_COMMIT/stroke.dict.yaml",
            "b3e93dce89c185f45c3d6e189b86b3a8626913352cc85e1094c786579a665791",
            "engine-data/stroke-$STROKES_COMMIT.dict.yaml",
        )
        // 98五笔小组's 98 五笔 table with its words (Unlicense); the path is its own name, percent-encoded
        private const val WUBI98_COMMIT = "6b8b6fb9d3c34e0d5e3b17211e1f1c100e7eb697"
        private val WUBI98 = Download(
            "https://raw.githubusercontent.com/yanhuacuo/98wubi-tables/$WUBI98_COMMIT/" +
                "98%E4%BA%94%E7%AC%94%E5%90%AB%E8%AF%8D%E8%A1%A8-%E3%80%90%E5%8D%95%E4%B9%89%E3%80%91.txt",
            "1b5a4c22eddae08d8e0e6aa8f926f92d45d6cdaa591e5cee0e8aad29271da1cc",
            "engine-data/98wubi-tables-$WUBI98_COMMIT.txt",
        )
        // the tones: Unihan via mozillazg/pinyin-data and phrase-pinyin-data (MIT); not large_pinyin.txt, which has share-alike and unlicensed data
        private const val UNIHAN_COMMIT = "fe29ad32bdf352b31a02b9936e537f575432e9a6"
        private val UNIHAN = listOf(
            "kMandarin" to "643c38f4a533ac6f25d16390c3b09df41bac8e8f476da88cd18371fdb299198a",
            "kHanyuPinlu" to "260ef08aef066ae5e798ed9933e305094d03a87a5d0bcbced6d740cb9084f2f8",
            "kXHC1983" to "7ade5b5750c92d39dec2151075ebcca323afe6af452349f54438d950b1dd4eeb",
            "kTGHZ2013" to "83be5ecdfe0b8fcc1202ae45882a2f983c013db87ba68369d94a4dad775382bb",
            "kHanyuPinyin" to "edb91d53e81b158242ecc2ea779c70a4ae9391054300eafe7fa60d18ad237504",
        ).map { (name, sha256) ->
            Download(
                "https://raw.githubusercontent.com/mozillazg/pinyin-data/$UNIHAN_COMMIT/$name.txt",
                sha256,
                "engine-data/pinyin-data-$UNIHAN_COMMIT-$name.txt",
            )
        }
        private const val PHRASES_COMMIT = "4afa3226ce53c9138b939e83c3bb294dbe0da511"
        private val PHRASES = Download(
            "https://raw.githubusercontent.com/mozillazg/phrase-pinyin-data/$PHRASES_COMMIT/pinyin.txt",
            "5d4d86b1337bb2fca95bc5135564a821bfdb40597481ee3e3871bf52d4668622",
            "engine-data/phrase-pinyin-data-$PHRASES_COMMIT-pinyin.txt",
        )
        const val ENGLISH_TASK = "compileEnglishData"
        // FineWeb's English pages counted by english-lm and pruned: the arpa the tool compiles
        private const val ENGLISH_RELEASE = "english-data-20261015"
        private val ENGLISH = Download(
            "$RELEASES_URL$ENGLISH_RELEASE/english.tar.zst",
            "e582610acbc45bf9b70667c893fd80dd605c7484aa1e64577ef7c6e7ae32b4d0",
            "engine-data/$ENGLISH_RELEASE-english.tar.zst",
        )
        private const val ENGLISH_FILE = "english.arpa"
        const val EMOJI_TASK = "compileEmojiData"
        // the emoji and the panel's groups (emoji-test.txt) and their Chinese words (CLDR, corrected by lexicon/emoji.tsv)
        private val EMOJI_TEST = Download(
            "https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt",
            "1d8a944f88d7952f7ef7c5167fef3c67995bcae24543949710231b03a201acda",
            "engine-data/emoji-test-17.0.0.txt",
        )
        private const val CLDR_RELEASE = "release-48-2"
        private val EMOJI_WORDS = Download(
            "https://raw.githubusercontent.com/unicode-org/cldr/$CLDR_RELEASE/common/annotations/zh.xml",
            "92389f71659998736530c72d4dcc86e453fe0be170cde5c5ad27094cab2a2de8",
            "engine-data/cldr-$CLDR_RELEASE-annotations-zh.xml",
        )

        const val CHAIZI_TASK = "compileChaiziData"
        private const val HANDWRITING_PLUGIN = "youmo.handwriting-data"
        // characters by their parts, the open 汉语拆字字典 (CC BY 3.0)
        private const val CHAIZI_COMMIT = "e177ab54ce4edf255315a60593ffecbd8167e96b"
        private val CHAIZI = Download(
            "https://raw.githubusercontent.com/kfcd/chaizi/$CHAIZI_COMMIT/chaizi-jt.txt",
            "c341a99fc6a4a4f3169279c451ca55057a22603a5d7a520094378f65e817ad26",
            "engine-data/chaizi-${CHAIZI_COMMIT.take(8)}-jt.txt",
        )

        const val AUX_CODE_TASK = "compileAuxCode"
        // 自然码辅助码: 万象拼音's ZRM-wanxiang.txt (amzxyz/rime_wanxiang, CC BY 4.0) as rime-lua-aux-code (MIT) keeps it
        private const val AUX_CODE_COMMIT = "f9780033396f8998697c2a004d40bd543c46308b"
        private val AUX_CODE = Download(
            "https://raw.githubusercontent.com/HowcanoeWang/rime-lua-aux-code/$AUX_CODE_COMMIT/aux_code/ZRM-wanxiang.txt",
            "fafc0706d37626f2882bc9eabc1c95d2ca45572f834995ae7c5001a9206dc1eb",
            "engine-data/rime-lua-aux-code-${AUX_CODE_COMMIT.take(8)}-ZRM-wanxiang.txt",
        )

        // 魔然's codes: components/chars/source/moran_chai.txt, whose own header says CC BY-NC-SA 4.0 (the repository's GPL v3
        // is for files that say nothing)
        private const val MORAN_COMMIT = "f8fe2551f9d25399c7771fd145cd525d01985551"
        private val MORAN = Download(
            "https://raw.githubusercontent.com/rimeinn/rime-moran/$MORAN_COMMIT/components/chars/source/moran_chai.txt",
            "76f41967d87d56a13f7ef13de95d688413ef87b756d01afd6c020a16cd58073a",
            "engine-data/rime-moran-${MORAN_COMMIT.take(8)}-moran_chai.txt",
        )
        // 墨奇码 from its author (MIT): 万象's column of it is the same for 99.9% of its characters and has half as many
        private const val MOQI_COMMIT = "405a7ca94886f265a00df45dcac2fed245b5bbe1"
        private val MOQI = Download(
            "https://raw.githubusercontent.com/gaboolic/moqima-tables/$MOQI_COMMIT/moqima_gb18030.txt",
            "66deab4aaba1285e3c85eb3a364c21bc08db1911b61df8e934f0d006ca7e7923",
            "engine-data/moqima-tables-${MOQI_COMMIT.take(8)}-moqima_gb18030.txt",
        )
        // 万象拼音's table of several codes, a column each (the file CC BY 4.0; 鹤形's and 虎码's own authors state no licence)
        private const val WANXIANG_COMMIT = "146600ef7fe021e42fd8800ff0acffe86388d1ad"
        private val WANXIANG_AUX = Download(
            "https://raw.githubusercontent.com/amzxyz/rime-wanxiang/$WANXIANG_COMMIT/custom/aux_code.csv",
            "7c53eb354fc1fc4fb7a7b87a9aea0c6204346234ed70bb36375957f80c8c7131",
            "engine-data/rime-wanxiang-${WANXIANG_COMMIT.take(8)}-aux_code.csv",
        )

        /** A 辅助码 table of the text pack, `engine/table/auxcode-[id].data` (the engine's `AuxScheme.file`): how the tool reads its source, and its first line. */
        private class AuxTable(val id: String, val note: String, vararg val form: String) {
            val task = "$AUX_CODE_TASK${id.replaceFirstChar(Char::uppercase)}"
        }

        private const val WANXIANG_NOTE =
            "from custom/aux_code.csv of 万象拼音 https://github.com/amzxyz/rime-wanxiang, which gives the file out under CC BY 4.0, " +
                "converted; the codes' own authors state no licence; removed if they ask"
        private val AUX_TABLES = listOf(
            AuxTable(
                "moran",
                "魔然 (C) 2024-2026 Project Moran https://github.com/rimeinn/rime-moran moran_chai.txt, CC BY-NC-SA 4.0 " +
                    "https://creativecommons.org/licenses/by-nc-sa/4.0/, converted, under the same terms",
                "--form", "tabbed",
            ),
            AuxTable("moqi", "墨奇码 Copyright (c) 2024 gaboolic https://github.com/gaboolic/moqima-tables, MIT License, converted", "--form", "tabbed"),
            AuxTable("hexing", "鹤形 (何海峰's 小鹤音形 https://flypy.cc, characters divided by qqj-jj/yehe) $WANXIANG_NOTE", "--form", "column", "--column", "野鹤"),
            AuxTable("huma", "虎码首末 (虎码 https://www.tiger-code.com) $WANXIANG_NOTE", "--form", "column", "--column", "虎码首末"),
            AuxTable("wubi86", "五笔 86's full codes' first two letters", "--form", "wubi"),
            AuxTable("wubi98", "五笔 98's full codes' first two letters", "--form", "wubi"),
        )

        /** The tasks that make them, one each: a pack goes without a table by leaving its task out. */
        val AUX_TABLE_TASKS = AUX_TABLES.map { it.task }
        const val AUX_MORAN_TASK = "${AUX_CODE_TASK}Moran"

        const val CHAR_INFO_TASK = "compileCharInfo"
        // each character's radical and strokes for its card: Unihan's kRSUnicode and kTotalStrokes
        private val UNIHAN_ZIP = Download(
            "https://www.unicode.org/Public/17.0.0/ucd/Unihan.zip",
            "f7a48b2b545acfaa77b2d607ae28747404ce02baefee16396c5d2d7a8ef34b5e",
            "engine-data/Unihan-17.0.0.zip",
        )
        private val RADICALS = Download(
            "https://www.unicode.org/Public/17.0.0/ucd/CJKRadicals.txt",
            "826f83be25cd18fb8a5015a514704504e1982e840ea14d058bf583e1cc620c83",
            "engine-data/CJKRadicals-17.0.0.txt",
        )
        const val OPENCC_TASK = "compileOpenccData"
        // each character's group for 生僻字屏蔽 (Unihan kTGH, OpenCC); in the APK, as the groups go with the app's version
        const val CHAR_LEVELS_TASK = "compileCharLevels"

        const val MODEL_TASK = "copySentenceModels"
        // a fixed tag, not "latest": what is downloaded is what was measured
        private const val MODELS_RELEASE = "sentence-models-20261001"
        private const val MODEL_URL = "$RELEASES_URL$MODELS_RELEASE/"
        // asset name (the release's and the app's) to SHA-256
        private val MODELS = mapOf(
            "sentence-model.safetensors" to "342ae775e1ee64b6c42af782f55f736c5bf58b904f3b880ee77a576e2268e7fb",
            "sentence-model-large.safetensors" to "6f7fcb724738e2fbe4c26db70fd53aa5b5729cb4af7ce7f1e7bfea73003e669a",
        )
        const val TABLES_TASK = "compileEngineTables"
        private const val TOOL_TASK = "cargoDataTool"

        /** The tool, built when a task takes it. */
        internal fun tool(target: Project): Provider<RegularFile> {
            val file = target.rootProject.layout.projectDirectory.file("lib/engine-rs/target/android-dev/youmo-dict")
            return target.tasks.named(TOOL_TASK).map { file }
        }
    }

    override fun apply(target: Project) {
        // every download registerDownload makes and the APK's VAD, none of the packs': engine_downloads.yml fills its cache with it
        target.tasks.register(DOWNLOADS_TASK)
        val sourcesDir = target.layout.buildDirectory.dir("engine-sources")
        val downloadsDir = target.rootProject.layout.projectDirectory.dir(".gradle/engine-downloads")
        val components = target.extensions.getByType<ApplicationAndroidComponentsExtension>()
        val dict = registerSource(target, DICT, downloadsDir, sourcesDir)
        val table = registerSource(target, TABLE, downloadsDir, sourcesDir)
        val lmDownload = registerDownload(target, "downloadEngineModel", LM, downloadsDir)
        val lm = registerExtract(target, "extractEngineModel", lmDownload, sourcesDir.map { it.dir("lm_mixed") })
        val words = registerDownload(target, WORDS_TASK, WORDS, downloadsDir)
        val strokes = registerDownload(target, "downloadStrokes", STROKES, downloadsDir)
        val wubi98Download = registerDownload(target, "downloadWubi98", WUBI98, downloadsDir)
        val unihan = UNIHAN.map { registerDownload(target, "downloadUnihan" + it.file.substringAfterLast("-k").substringBefore("."), it, downloadsDir) }
        val phrases = registerDownload(target, "downloadPhraseTones", PHRASES, downloadsDir)
        val englishDownload = registerDownload(target, "downloadEnglishModel", ENGLISH, downloadsDir)
        val englishLm = registerExtract(target, "extractEnglishModel", englishDownload, sourcesDir.map { it.dir("english") })
        val emojiTest = registerDownload(target, "downloadEmojiTest", EMOJI_TEST, downloadsDir)
        val emojiWords = registerDownload(target, "downloadEmojiWords", EMOJI_WORDS, downloadsDir)
        val chaiziDownload = registerDownload(target, "downloadChaizi", CHAIZI, downloadsDir)
        val auxCodeDownload = registerDownload(target, "downloadAuxCode", AUX_CODE, downloadsDir)
        val moranDownload = registerDownload(target, "downloadAuxCodeMoran", MORAN, downloadsDir)
        val moqiDownload = registerDownload(target, "downloadAuxCodeMoqi", MOQI, downloadsDir)
        val wanxiangDownload = registerDownload(target, "downloadAuxCodeWanxiang", WANXIANG_AUX, downloadsDir)
        val unihanZip = registerDownload(target, "downloadUnihanZip", UNIHAN_ZIP, downloadsDir)
        val radicals = registerDownload(target, "downloadCjkRadicals", RADICALS, downloadsDir)

        val engineRs = target.rootProject.layout.projectDirectory.dir("lib/engine-rs")
        val cargo = target.providers.gradleProperty("cargo").getOrElse("cargo")
        target.tasks.register<Exec>(TOOL_TASK) {
            description = "The tool that compiles the engine's data (lib/engine-rs/dict), built for this machine."
            workingDir = engineRs.asFile
            // the profile of the JVM tests' binding, whose core crate it shares
            commandLine(cargo, "build", "--locked", "--profile", "android-dev", "-p", "youmo-dict")
            // a toolchain's cargo given by path finds its rustc beside it
            File(cargo).parentFile?.let { environment("PATH", it.path + File.pathSeparator + System.getenv("PATH")) }
            inputs.files(
                target.fileTree(engineRs) { include("Cargo.*", "*/Cargo.toml", "core/src/**", "dict/src/**", "host/src/**", "kernel/src/**", "zip/src/**") },
                // what core reads with include_str!
                target.fileTree(target.rootProject.layout.projectDirectory.dir("lib/ime-core/src/main/resources")) {
                    include("**/lattice/coarse.txt", "**/english/misspellings.txt")
                },
            ).withPathSensitivity(PathSensitivity.RELATIVE).withPropertyName("sources")
            inputs.property("rustc", target.rustcVersion(cargo, engineRs.asFile))
            outputs.file(engineRs.file("target/android-dev/youmo-dict"))
        }
        val tool = tool(target)
        val compile = target.tasks.register<CompileEngineData>(COMPILE_TASK) {
            this.tool.set(tool)
            this.lm.set(lm.flatMap { it.outputDir.file(LM_FILE) })
            dictionaries.from(DICT.files.map { name -> dict.flatMap { it.outputDir.file(name) } })
            dictionaries.from(words.flatMap { it.outputFile })
            // the base layer as this project corrects it: libime's words wrongly there, readings put right
            val lexicon = target.rootProject.layout.projectDirectory.dir("lexicon")
            remove.set(lexicon.file("remove.tsv"))
            reject.set(lexicon.file("reject.tsv"))
            apart.set(lexicon.file("apart.tsv"))
            together.set(lexicon.file("together.tsv"))
            readings.set(lexicon.file("readings.tsv"))
            misreadings.set(lexicon.file("misreadings.tsv"))
            charReadings.set(lexicon.file("char-readings.tsv"))
            unihan.forEach { download -> charTones.from(download.flatMap { it.outputFile }) }
            phraseTones.set(phrases.flatMap { it.outputFile })
            tones.set(lexicon.file("tones.tsv"))
            // the Latin words typed inside Chinese (iPhone, APP), a layer of their own: lexicon/tools/latin.py
            dictionaries.from(lexicon.file("latin.words"))
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-assets"))
        }
        val english = target.tasks.register<CompileEnglishData>(ENGLISH_TASK) {
            this.tool.set(tool)
            this.lm.set(englishLm.flatMap { it.outputDir.file(ENGLISH_FILE) })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-english"))
        }
        val emoji = target.tasks.register<CompileEmojiData>(EMOJI_TASK) {
            this.tool.set(tool)
            test.set(emojiTest.flatMap { it.outputFile })
            annotations.set(emojiWords.flatMap { it.outputFile })
            edits.set(target.rootProject.layout.projectDirectory.dir("lexicon").file("emoji.tsv"))
            pinyin.set(compile.flatMap { it.outputDir.file("engine/pinyin.data") })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-emoji"))
        }
        val chaizi = target.tasks.register<CompileChaiziData>(CHAIZI_TASK) {
            this.tool.set(tool)
            source.set(chaiziDownload.flatMap { it.outputFile })
            pinyin.set(compile.flatMap { it.outputDir.file("engine/pinyin.data") })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-chaizi"))
        }
        // the engine reads the table as it is: the same format as one the user imports
        val auxCode = target.tasks.register<CopyAuxCode>(AUX_CODE_TASK) {
            source.set(auxCodeDownload.flatMap { it.outputFile })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-auxcode"))
        }
        val charInfo = target.tasks.register<CompileCharInfo>(CHAR_INFO_TASK) {
            this.tool.set(tool)
            this.unihan.set(unihanZip.flatMap { it.outputFile })
            this.radicals.set(radicals.flatMap { it.outputFile })
            this.chaizi.set(chaiziDownload.flatMap { it.outputFile })
            this.strokes.set(strokes.flatMap { it.outputFile })
            // the mainland's stroke orders, this project's (first taken from cnchar, MIT)
            this.orders.set(target.rootProject.layout.projectDirectory.dir("lexicon").file("stroke-order.tsv"))
            pinyin.set(compile.flatMap { it.outputDir.file("engine/pinyin.data") })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-charinfo"))
        }
        // the characters handwriting knows, each of which must have a card: HandwritingDataPlugin's, applied after this
        target.pluginManager.withPlugin(HANDWRITING_PLUGIN) {
            charInfo.configure {
                cover.set(target.tasks.named<ExtractTask>(HandwritingDataPlugin.EXTRACT_TASK).flatMap { it.outputDir.file("handwriting/chars.txt") })
            }
        }
        val charLevels = target.tasks.register<CompileCharLevels>(CHAR_LEVELS_TASK) {
            this.tool.set(tool)
            this.unihan.set(unihanZip.flatMap { it.outputFile })
            traditional.set(target.layout.projectDirectory.file("src/main/assets/learn/TSCharacters.txt"))
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-charlevels"))
        }
        // OpenCC 1.2.0's s2tw dictionaries, committed: frozen data
        val opencc = target.tasks.register<CompileOpenccData>(OPENCC_TASK) {
            this.tool.set(tool)
            val dir = target.rootProject.layout.projectDirectory.dir("lib/ime-dict-tool/opencc")
            dictionaries.from(listOf("STPhrases", "STCharacters", "TWVariants").map { dir.file("$it.txt") })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-opencc"))
        }
        val wubi98 = target.tasks.register<ConvertWubi98>("convertWubi98") {
            this.tool.set(tool)
            source.set(wubi98Download.flatMap { it.outputFile })
            wbpy.set(table.flatMap { it.outputDir.file("wbpy.txt") })
            outputDir.set(sourcesDir.map { it.dir("wubi98") })
        }
        val compileTables = target.tasks.register<CompileTables>(TABLES_TASK) {
            this.tool.set(tool)
            tables.from(TABLE.files.map { name -> table.flatMap { it.outputDir.file(name) } })
            tables.from(ConvertWubi98.FILES.map { name -> wubi98.flatMap { it.outputDir.file(name) } })
            this.words.set(words.flatMap { it.outputFile })
            // each character's one stroke order, this project's (stroke-kinds.tsv made by lexicon/tools/stroke_kinds.py)
            strokeOrders.set(target.rootProject.layout.projectDirectory.dir("lexicon").file("stroke-order.tsv"))
            strokeKinds.set(target.rootProject.layout.projectDirectory.dir("lexicon").file("stroke-kinds.tsv"))
            remove.set(target.rootProject.layout.projectDirectory.dir("lexicon").file("remove.tsv"))
            pinyin.set(compile.flatMap { it.outputDir.file("engine/pinyin.data") })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-tables"))
        }
        val auxTables = AUX_TABLES.map { aux ->
            target.tasks.register<CompileAuxTable>(aux.task) {
                this.tool.set(tool)
                source.set(
                    when (aux.id) {
                        "moran" -> moranDownload.flatMap { it.outputFile }
                        "moqi" -> moqiDownload.flatMap { it.outputFile }
                        "wubi86" -> table.flatMap { it.outputDir.file("wbx.txt") }
                        "wubi98" -> wubi98.flatMap { it.outputDir.file("wbx98.txt") }
                        else -> wanxiangDownload.flatMap { it.outputFile }
                    },
                )
                form.set(aux.form.toList() + listOf("--note", aux.note))
                file.set("table/auxcode-${aux.id}.data")
                outputDir.set(target.layout.buildDirectory.dir("generated/engine-auxcode-${aux.id}"))
            }
        }
        val models = MODELS.entries.mapIndexed { i, (name, sha) ->
            registerDownload(target, "downloadSentenceModel$i", Download(MODEL_URL + name, sha, "sentence-models/$name"), downloadsDir)
        }
        val copyModels = target.tasks.register<CopyModels>(MODEL_TASK) {
            files.from(models.map { task -> task.flatMap { it.outputFile } })
            outputDir.set(target.layout.buildDirectory.dir("generated/engine-models"))
        }

        target.extensions.configure<ApplicationExtension> {
            // a plain suffix: "data" alone would catch charselectdata; openFd cannot read a compressed sentence model
            androidResources.noCompress += listOf(".data", ".safetensors")
            defaultConfig.buildConfigField("String", "ENGINE_DATA", "\"$LM_RELEASE\"")
            defaultConfig.buildConfigField("String", "ENGINE_WORDS", "\"$WORDS_RELEASE\"")
            defaultConfig.buildConfigField("String", "SENTENCE_MODELS", "\"$MODELS_RELEASE\"")
            defaultConfig.buildConfigField("String", "ENGLISH_DATA", "\"$ENGLISH_RELEASE\"")
        }
        // in the APK only the small data its code changes with; the rest is the text pack's (AssetPacksPlugin)
        components.onVariants { variant ->
            variant.sources.assets?.addGeneratedSourceDirectory(emoji, CompileEmojiData::outputDir)
            variant.sources.assets?.addGeneratedSourceDirectory(chaizi, CompileChaiziData::outputDir)
            variant.sources.assets?.addGeneratedSourceDirectory(auxCode, CopyAuxCode::outputDir)
            variant.sources.assets?.addGeneratedSourceDirectory(charInfo, CompileCharInfo::outputDir)
            variant.sources.assets?.addGeneratedSourceDirectory(charLevels, CompileCharLevels::outputDir)
            variant.sources.assets?.addGeneratedSourceDirectory(opencc, CompileOpenccData::outputDir)
        }
        // every directory of the engine's data, for :lib:ime-eval's replay: a data task added here too, or uatTest misses it
        target.configurations.consumable(DATA_CONFIGURATION)
        listOf(
            compile.flatMap { it.outputDir }, english.flatMap { it.outputDir }, emoji.flatMap { it.outputDir },
            chaizi.flatMap { it.outputDir }, charInfo.flatMap { it.outputDir }, compileTables.flatMap { it.outputDir },
            copyModels.flatMap { it.outputDir }, opencc.flatMap { it.outputDir }, charLevels.flatMap { it.outputDir },
            auxCode.flatMap { it.outputDir },
        ).plus(auxTables.map { t -> t.flatMap { it.outputDir } }).forEach { target.artifacts.add(DATA_CONFIGURATION, it) }
    }

    private fun stem(source: Source) = source.name.substringBefore('-').substringBefore('.')

    private fun taskName(source: Source) = stem(source).split('_').joinToString("") { it.replaceFirstChar(Char::uppercase) }

    private fun registerDownload(target: Project, name: String, download: Download, downloads: Directory) =
        target.tasks.register<DownloadTask>(name) {
            url.set(download.url)
            sha256.set(download.sha256)
            outputFile.set(downloads.file(download.file))
        }.also { task -> target.tasks.named(DOWNLOADS_TASK).configure { dependsOn(task) } }

    private fun registerExtract(target: Project, name: String, download: TaskProvider<DownloadTask>, into: Provider<Directory>) =
        target.tasks.register<ExtractTask>(name) {
            archive.set(download.flatMap { it.outputFile })
            cmake.set(target.sdkCmake)
            outputDir.set(into)
        }

    private fun registerSource(target: Project, source: Source, downloads: Directory, sources: Provider<Directory>): TaskProvider<ExtractTask> {
        val download = registerDownload(target, "download" + taskName(source), source.download, downloads)
        return registerExtract(target, "extract" + taskName(source), download, sources.map { it.dir(stem(source)) })
    }

    @CacheableTask
    abstract class CompileEngineData : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val lm: RegularFileProperty

        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val dictionaries: ConfigurableFileCollection

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val remove: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val reject: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val apart: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val together: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val readings: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val misreadings: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val charReadings: RegularFileProperty

        // in order: a character's first reading is its usual one
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val charTones: ConfigurableFileCollection

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val phraseTones: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val tones: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("pinyin.data") {
                listOf(
                    "pinyin", "-o", it, "--lm", lm.get().asFile.path,
                    "--remove", remove.get().asFile.path, "--reject", reject.get().asFile.path,
                    "--apart", apart.get().asFile.path, "--together", together.get().asFile.path,
                    "--readings", readings.get().asFile.path,
                    "--misreadings", misreadings.get().asFile.path,
                    "--char-readings", charReadings.get().asFile.path,
                    "--char-tones", charTones.files.joinToString(File.pathSeparator) { file -> file.path },
                    "--phrase-tones", phraseTones.get().asFile.path, "--tones", tones.get().asFile.path,
                ) + dictionaries.files.map { file -> file.path }
            }
        }
    }

    @DisableCachingByDefault(because = "an abstract base; each compile says whether it is kept")
    abstract class ToolDataTask : DefaultTask() {
        @get:Inject
        abstract val exec: ExecOperations

        /** Keyed on the tool as built: an edit to the engine that leaves the tool as it was compiles nothing again. */
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val tool: RegularFileProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        protected fun runTool(name: String, command: (output: String) -> List<String>) {
            val output = outputDir.get().asFile.resolve("engine/$name")
            output.parentFile.mkdirs()
            runTool(command(output.path))
        }

        protected fun runTool(command: List<String>) {
            exec.exec { commandLine(listOf(tool.get().asFile.path) + command) }
        }
    }

    /** 98 五笔's table as fcitx text, alone and with wbpy.txt's pinyin entries (98 五笔拼音), for [CompileTables]. */
    @CacheableTask
    abstract class ConvertWubi98 : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val source: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val wbpy: RegularFileProperty

        @TaskAction
        fun convert() {
            val dir = outputDir.get().asFile.apply { mkdirs() }
            val (wbx, wbpy98) = FILES.map { dir.resolve(it).path }
            runTool(listOf("wubi98", "-o", wbx, source.get().asFile.path))
            runTool(listOf("wubi98", "-o", wbpy98, source.get().asFile.path, wbpy.get().asFile.path))
        }

        companion object {
            /** Compiled to engine/table/ under the same names (InputMethodCatalog.VERSIONS). */
            val FILES = listOf("wbx98.txt", "wbpy98.txt")
        }
    }

    @CacheableTask
    abstract class CompileEnglishData : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val lm: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("english.data") { listOf("english", "-o", it, "--lm", lm.get().asFile.path) }
        }
    }

    /** The emoji panel's groups and the Chinese words emoji stand for (EmojiData). */
    @CacheableTask
    abstract class CompileEmojiData : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val test: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val annotations: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val edits: RegularFileProperty

        /** The compiled pinyin data: each word's pinyin for the panel's search, and how common it is. */
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val pinyin: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("emoji.data") {
                listOf(
                    "emoji", "-o", it, "--test", test.get().asFile.path, "--lexicon", edits.get().asFile.path,
                    "--pinyin", pinyin.get().asFile.path, annotations.get().asFile.path,
                )
            }
        }
    }

    @CacheableTask
    abstract class CompileChaiziData : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val source: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val pinyin: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("chaizi.data") { listOf("chaizi", "-o", it, "--pinyin", pinyin.get().asFile.path, source.get().asFile.path) }
        }
    }

    /** `engine/charinfo.data`: each character's radical, strokes, parts and stroke order, checked against its sources. */
    @CacheableTask
    abstract class CompileCharInfo : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val unihan: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val radicals: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val chaizi: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val strokes: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val orders: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val pinyin: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val cover: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("charinfo.data") {
                listOf(
                    "charinfo", "-o", it, "--unihan", unihan.get().asFile.path, "--radicals", radicals.get().asFile.path,
                    "--chaizi", chaizi.get().asFile.path, "--strokes", strokes.get().asFile.path,
                    "--orders", orders.get().asFile.path, "--pinyin", pinyin.get().asFile.path, "--cover", cover.get().asFile.path,
                )
            }
        }
    }

    /** `engine/charlevels.data`: a kTGH that is not the table's 8,105 ranked once each fails. */
    @CacheableTask
    abstract class CompileCharLevels : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val unihan: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val traditional: RegularFileProperty

        @TaskAction
        fun compile() {
            runTool("charlevels.data") { listOf("charlevels", "-o", it, "--unihan", unihan.get().asFile.path, traditional.get().asFile.path) }
        }
    }

    /** `engine/opencc-s2tw.data`: OpenCC 1.2.0's three s2tw dictionaries, in that order. */
    @CacheableTask
    abstract class CompileOpenccData : ToolDataTask() {
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val dictionaries: ConfigurableFileCollection

        // the order is the tool's argument order, which @InputFiles' fingerprint ignores
        @get:Input
        val dictionaryOrder: List<String>
            get() = dictionaries.files.map { it.name }

        @TaskAction
        fun compile() {
            runTool("opencc-s2tw.data") { listOf("opencc", "-o", it) + dictionaries.files.map { f -> f.path } }
        }
    }

    /** 自然码辅助码's table into `engine/auxcode.data`, as downloaded. */
    @DisableCachingByDefault(because = "copying is quicker than the cache would be")
    abstract class CopyAuxCode : DefaultTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val source: RegularFileProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        @TaskAction
        fun copy() {
            val out = outputDir.get().asFile.resolve("engine")
            out.deleteRecursively()
            out.mkdirs()
            source.get().asFile.copyTo(out.resolve("auxcode.data"), overwrite = true)
        }
    }

    /** One of [AUX_TABLES], as [form] has the tool read [source]. */
    @CacheableTask
    abstract class CompileAuxTable : ToolDataTask() {
        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val source: RegularFileProperty

        @get:Input
        abstract val form: ListProperty<String>

        @get:Input
        abstract val file: Property<String>

        @TaskAction
        fun compile() = runTool(file.get()) { listOf("auxcode", "-o", it) + form.get() + source.get().asFile.path }
    }

    @DisableCachingByDefault(because = "copying is quicker than the cache would be")
    abstract class CopyModels : DefaultTask() {
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val files: ConfigurableFileCollection

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        @TaskAction
        fun copy() {
            val out = outputDir.get().asFile.resolve("engine")
            out.deleteRecursively()
            out.mkdirs()
            for (file in files.files) file.copyTo(out.resolve(file.name), overwrite = true)
        }
    }

    /** Each code table into `engine/table/<name>.data` and the strokes into `engine/stroke.data`, their words into `engine/table/stroke-words.data`. */
    @CacheableTask
    abstract class CompileTables : ToolDataTask() {
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val tables: ConfigurableFileCollection

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val words: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val remove: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NONE)
        abstract val pinyin: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val strokeOrders: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val strokeKinds: RegularFileProperty

        @TaskAction
        fun compile() {
            val out = outputDir.get().asFile.resolve("engine/table")
            out.deleteRecursively()
            out.mkdirs()
            for (table in tables.files) {
                runTool(
                    listOf(
                        "table", "-o", out.resolve(table.nameWithoutExtension + ".data").path,
                        "--remove", remove.get().asFile.path, "--words", words.get().asFile.path, "--pinyin", pinyin.get().asFile.path, table.path,
                    ),
                )
            }
            runTool("stroke.data") { listOf("strokes", "-o", it, strokeOrders.get().asFile.path, strokeKinds.get().asFile.path) }
            // 笔画's words ready ranked, which took seconds on a phone
            val strokes = outputDir.get().asFile.resolve("engine/stroke.data").path
            runTool("table/stroke-words.data") { listOf("stroke-words", "-o", it, "--pinyin", pinyin.get().asFile.path, strokes) }
        }
    }
}

/** The CMake that unpacks the downloads: [localCmake], else the SDK's of [cmakeVersion]. */
internal val Project.sdkCmake: Provider<RegularFile>
    get() {
        val sdk = extensions.getByType<ApplicationAndroidComponentsExtension>().sdkComponents.sdkDirectory
        val version = cmakeVersion
        return localCmake.orElse(sdk.map { it.file("cmake/$version/bin/cmake") })
    }

/** The CMake in the directory local.properties' `cmake.dir` names, which AGP's native build takes too. */
internal val Project.localCmake: Provider<RegularFile>
    get() {
        val local = providers.fileContents(rootProject.layout.projectDirectory.file("local.properties")).asText
        val dir = local.map { text -> Properties().apply { load(text.reader()) }.getProperty("cmake.dir") }
        return layout.file(dir.map { File(it, "bin/cmake") })
    }

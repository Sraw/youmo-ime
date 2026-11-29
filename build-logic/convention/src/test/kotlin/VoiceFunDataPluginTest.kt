/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
import org.gradle.api.GradleException
import org.gradle.testfixtures.ProjectBuilder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.nio.file.Files

class VoiceFunDataPluginTest {

    @get:Rule
    val folder = TemporaryFolder()

    private fun dir(name: String, files: List<String>): File = folder.newFolder(name).apply { files.forEach { resolve(it).writeText(it) } }

    private fun listingOf(fun_: File, tagger: File, name: String = "voice-fun-pack-v9.sha256"): File = folder.root.resolve(name).apply {
        writeText(
            "# the pack's model files\n" +
                VoiceFunDataPlugin.MODEL_FILES.joinToString("") { "${sha256Of(fun_.resolve(it))}  $it\n" } +
                VoiceDataPlugin.TAGGER_FILES.joinToString("") { "${sha256Of(tagger.resolve(it))}  $it\n" },
        )
    }

    private fun task(local: File?, tagger: File?, listing: File, out: File = folder.root.resolve("assets")): VoiceFunDataPlugin.CopyVoiceFunModels {
        val project = ProjectBuilder.builder().withProjectDir(folder.newFolder()).build()
        val task = project.tasks.register("copyVoiceFunModels", VoiceFunDataPlugin.CopyVoiceFunModels::class.java).get()
        local?.let(task.local::set)
        tagger?.let(task.tagger::set)
        task.expected.set(listing)
        task.vad.set(folder.newFile().apply { writeText("vad") })
        task.outputDir.set(out)
        return task
    }

    @Test
    fun theTwoModelsTheTaggerTheVadAndTheNoticeAndNothingElse() {
        val fun_ = dir("fun", VoiceFunDataPlugin.MODEL_FILES + "funasr-encoder-f16.gguf")
        val tagger = dir("tagger", VoiceDataPlugin.TAGGER_FILES + "encoder.ort")
        task(fun_, tagger, listingOf(fun_, tagger)).copy()
        val out = folder.root.resolve("assets/voice")
        for (name in VoiceFunDataPlugin.MODEL_FILES) assertTrue(name, Files.isSameFile(fun_.resolve(name).toPath(), out.resolve(name).toPath()))
        for (name in VoiceDataPlugin.TAGGER_FILES) assertTrue(name, Files.isSameFile(tagger.resolve(name).toPath(), out.resolve(name).toPath()))
        assertEquals("vad", out.resolve("silero_vad.onnx").readText())
        // no hotwords: a word list made the model's CER several times worse
        assertEquals(
            (VoiceFunDataPlugin.MODEL_FILES + VoiceDataPlugin.TAGGER_FILES + listOf("silero_vad.onnx", VoiceFunDataPlugin.NOTICE)).toSet(),
            out.list()!!.toSet(),
        )
        val notice = out.resolve(VoiceFunDataPlugin.NOTICE).readText()
        for (said in listOf("Fun-ASR-Nano-2512", "Apache License", "Qwen3-0.6B", "Modified", "58033", "CC BY-NC-SA", "Silero", "MIT")) {
            assertTrue(said, said in notice)
        }
    }

    // the directories' other files (the GGUF variants of several GB) are no input: the task would hash them and go stale for them
    @Test
    fun onlyTheListedFilesOfTheTwoDirectoriesAreInputs() {
        val fun_ = dir("fun", VoiceFunDataPlugin.MODEL_FILES + "funasr-encoder-f16.gguf")
        val tagger = dir("tagger", VoiceDataPlugin.TAGGER_FILES + "encoder.ort")
        val inputs = task(fun_, tagger, listingOf(fun_, tagger)).inputs.files.files
        assertEquals(VoiceFunDataPlugin.MODEL_FILES.toSet(), inputs.filter { it.parentFile.name == fun_.name }.map { it.name }.toSet())
        assertEquals(VoiceDataPlugin.TAGGER_FILES.toSet(), inputs.filter { it.parentFile.name == tagger.name }.map { it.name }.toSet())
    }

    @Test
    fun withoutEitherDirectoryTheBuildSaysWhichProperty() {
        val fun_ = dir("fun", VoiceFunDataPlugin.MODEL_FILES)
        val tagger = dir("tagger", VoiceDataPlugin.TAGGER_FILES)
        val listing = listingOf(fun_, tagger)
        val noFun = assertThrows(IllegalStateException::class.java) { task(null, tagger, listing).copy() }
        assertTrue(noFun.message, VoiceFunDataPlugin.LOCAL_PROPERTY in noFun.message!!)
        val noTagger = assertThrows(IllegalStateException::class.java) { task(fun_, null, listing).copy() }
        assertTrue(noTagger.message, VoiceDataPlugin.LOCAL_PROPERTY in noTagger.message!!)
    }

    // either directory at another version: the build fails rather than ship it
    @Test
    fun aFileNotTheListedOneBuildsNoPack() {
        val rows = listOf<Pair<String, (File, File) -> String>>(
            "another LLM" to { f, _ -> f.resolve(VoiceFunDataPlugin.LLM).writeText("other"); VoiceFunDataPlugin.LOCAL_PROPERTY },
            "the encoder missing" to { f, _ -> f.resolve(VoiceFunDataPlugin.ENCODER).delete(); VoiceFunDataPlugin.LOCAL_PROPERTY },
            "another tagger" to { _, t -> t.resolve("polish-tagger.ort").writeText("old"); VoiceDataPlugin.LOCAL_PROPERTY },
        )
        val wrong = rows.mapIndexedNotNull { i, (why, change) ->
            val fun_ = dir("fun$i", VoiceFunDataPlugin.MODEL_FILES)
            val tagger = dir("tagger$i", VoiceDataPlugin.TAGGER_FILES)
            val listing = listingOf(fun_, tagger, "voice-fun-pack-v$i.sha256")
            val property = change(fun_, tagger)
            val e = runCatching { task(fun_, tagger, listing, folder.root.resolve("out$i")).copy() }.exceptionOrNull()
            if (e is GradleException && property in e.message!!) null else "$why: $e"
        }
        assertEquals(emptyList<String>(), wrong)
    }

    // contract: app/packs.properties' voice-fun.version has its gradle/voice-fun-pack-v<n>.sha256, the tagger as the voice pack's listing has it
    @Test
    fun theEnhancedPacksVersionHasItsListingWithTheVoicePacksTagger() {
        val root = File(System.getProperty("user.dir")).let { generateSequence(it) { d -> d.parentFile }.first { d -> d.resolve("app/packs.properties").isFile } }
        fun version(id: String) = root.resolve("app/packs.properties").readLines().single { it.startsWith("$id.version=") }.substringAfter('=').trim().toInt()
        fun sums(path: String) = root.resolve(path).readLines().filter { it.isNotBlank() && !it.startsWith("#") }
            .associate { it.trim().split(Regex("\\s+")).let { (sum, name) -> name to sum } }
        val listed = sums(VoiceFunDataPlugin.listing(version("voice-fun")))
        assertEquals((VoiceFunDataPlugin.MODEL_FILES + VoiceDataPlugin.TAGGER_FILES).toSet(), listed.keys)
        val voice = sums(VoiceDataPlugin.listing(version("voice")))
        for (name in VoiceDataPlugin.TAGGER_FILES) assertEquals(name, voice[name], listed[name])
    }
}

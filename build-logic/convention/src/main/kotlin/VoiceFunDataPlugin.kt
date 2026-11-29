/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

import org.gradle.api.DefaultTask
import org.gradle.api.Plugin
import org.gradle.api.Project
import org.gradle.api.file.ConfigurableFileCollection
import org.gradle.api.file.DirectoryProperty
import org.gradle.api.file.RegularFileProperty
import org.gradle.api.tasks.InputFile
import org.gradle.api.tasks.InputFiles
import org.gradle.api.tasks.Internal
import org.gradle.api.tasks.OutputDirectory
import org.gradle.api.tasks.PathSensitive
import org.gradle.api.tasks.PathSensitivity
import org.gradle.api.tasks.TaskAction
import org.gradle.kotlin.dsl.named
import org.gradle.kotlin.dsl.register
import org.gradle.work.DisableCachingByDefault

/**
 * The enhanced voice pack's `voice/` (listing id `voice-fun`, engine `fun`): Fun-ASR-Nano's two GGUF files from
 * [LOCAL_PROPERTY]'s directory, the polish tagger and VAD the voice pack has, all held to [listing]. VoiceDataPlugin applies it.
 */
class VoiceFunDataPlugin : Plugin<Project> {

    companion object {
        const val COPY_TASK = "copyVoiceFunModels"

        /** A machine's own directory of the Fun-ASR-Nano GGUF files, given on the command line or in ~/.gradle/gradle.properties. */
        const val LOCAL_PROPERTY = "youmo.voiceFunModelDir"

        internal const val ENCODER = "funasr-encoder-q8_0.gguf"
        internal const val LLM = "qwen3-0.6b-q4_k_m-trim20k.gguf"
        internal val MODEL_FILES = listOf(ENCODER, LLM)
        internal const val NOTICE = "NOTICE-models.txt"

        /** the files enhanced voice pack [version] takes from the two local directories, by SHA-256 (the root project's) */
        internal fun listing(version: Int) = "gradle/voice-fun-pack-v$version.sha256"

        // Apache-2.0 §4(b): the modified files say so; the tagger's BY-NC-SA makes the whole pack non-commercial, as the voice pack
        internal val NOTICE_TEXT = """
            Youmo IME enhanced voice pack: the models in it and their licences.

            funasr-encoder-q8_0.gguf, qwen3-0.6b-q4_k_m-trim20k.gguf
              Fun-ASR-Nano-2512 by Tongyi Lab (FunAudioLLM), https://huggingface.co/FunAudioLLM/Fun-ASR-Nano-2512
              Licensed under the Apache License, Version 2.0. Its language model is based on Qwen3-0.6B
              (Qwen team, Alibaba Cloud, https://huggingface.co/Qwen/Qwen3-0.6B, Apache License 2.0).
              Modified by Youmo IME: the audio encoder and adaptor converted to GGUF and quantized to q8_0; the
              language model converted to GGUF with its vocabulary trimmed to 58033 tokens, its embeddings stored
              once, and quantized to Q4_K_M. The model names are kept to say where they come from.

            polish-tagger.ort, polish-tagger.json
              Youmo IME's voice polish tagger, trained on data under CC BY-NC-SA 4.0: licensed under
              CC BY-NC-SA 4.0. Because of it this pack as a whole is for non-commercial use only.

            silero_vad.onnx
              Silero VAD, https://github.com/snakers4/silero-vad, MIT License, Copyright (c) 2020-present Silero Team.

            The full text of the Apache License 2.0 is at https://www.apache.org/licenses/LICENSE-2.0, of
            CC BY-NC-SA 4.0 at https://creativecommons.org/licenses/by-nc-sa/4.0/legalcode.
        """.trimIndent() + "\n"
    }

    override fun apply(target: Project) {
        val localDir = target.providers.gradleProperty(LOCAL_PROPERTY)
        val taggerDir = target.providers.gradleProperty(VoiceDataPlugin.LOCAL_PROPERTY)
        val version = packsProperty(packsProperties(target), "voice-fun.version")
        val home = System.getProperty("user.home")
        target.tasks.register<CopyVoiceFunModels>(COPY_TASK) {
            // without either directory copy() fails, saying which property
            if (localDir.isPresent) local.set(target.layout.projectDirectory.dir(homed(localDir.get(), home)))
            if (taggerDir.isPresent) tagger.set(target.layout.projectDirectory.dir(homed(taggerDir.get(), home)))
            expected.set(target.rootProject.layout.projectDirectory.file(listing(version)))
            vad.set(target.tasks.named<DownloadTask>(VoiceDataPlugin.VAD_TASK).flatMap { it.outputFile })
            outputDir.set(target.layout.buildDirectory.dir("generated/voice-fun-assets"))
        }
    }

    /** The GGUF files (from [local]) and the tagger (from [tagger]) as [expected] lists them, the VAD and the models' notice. */
    @DisableCachingByDefault(because = "linking is quicker than the cache would be")
    abstract class CopyVoiceFunModels : DefaultTask() {
        @get:Internal
        abstract val local: DirectoryProperty

        /** VoiceDataPlugin's [VoiceDataPlugin.LOCAL_PROPERTY] directory: the same tagger as the voice pack. */
        @get:Internal
        abstract val tagger: DirectoryProperty

        /** What of [local] and [tagger] the pack takes: they hold other quantizations of several GB, which Gradle would otherwise hash. */
        @get:InputFiles
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val listed: ConfigurableFileCollection

        init {
            listed.from(
                local.map { d -> MODEL_FILES.map { d.file(it) } }.orElse(emptyList()),
                tagger.map { d -> VoiceDataPlugin.TAGGER_FILES.map { d.file(it) } }.orElse(emptyList()),
            )
        }

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val expected: RegularFileProperty

        @get:InputFile
        @get:PathSensitive(PathSensitivity.NAME_ONLY)
        abstract val vad: RegularFileProperty

        @get:OutputDirectory
        abstract val outputDir: DirectoryProperty

        @TaskAction
        fun copy() {
            val out = outputDir.get().asFile.resolve("voice")
            out.deleteRecursively()
            out.mkdirs()
            val local = checkNotNull(local.orNull?.asFile) {
                "voice-fun: the Fun-ASR-Nano models come from $LOCAL_PROPERTY (-P$LOCAL_PROPERTY=<dir>, or ~/.gradle/gradle.properties)"
            }
            val tagger = checkNotNull(tagger.orNull?.asFile) {
                "voice-fun: the polish tagger comes from ${VoiceDataPlugin.LOCAL_PROPERTY} (in ~/.gradle/gradle.properties), as for the voice pack"
            }
            val listing = expected.get().asFile
            checkListed("voice-fun", LOCAL_PROPERTY, local, MODEL_FILES, listing)
            checkListed("voice-fun", VoiceDataPlugin.LOCAL_PROPERTY, tagger, VoiceDataPlugin.TAGGER_FILES, listing)
            for (name in MODEL_FILES) linkModel(local.resolve(name), out.resolve(name))
            for (name in VoiceDataPlugin.TAGGER_FILES) linkModel(tagger.resolve(name), out.resolve(name))
            vad.get().asFile.copyTo(out.resolve("silero_vad.onnx"))
            out.resolve(NOTICE).writeText(NOTICE_TEXT)
        }
    }
}

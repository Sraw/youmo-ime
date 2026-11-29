/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.funasr.FunAsr
import org.fcitx.fcitx5.android.input.voice.funasr.FunCores
import org.fcitx.fcitx5.android.input.voice.funasr.FunPace
import org.fcitx.fcitx5.android.input.voice.funasr.FunRecognizer
import org.fcitx.fcitx5.android.input.voice.funasr.FunResult
import org.fcitx.fcitx5.android.input.voice.funasr.FunTalk
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.util.concurrent.Executors

/** The enhanced voice pack's Fun-ASR-Nano: its files, its thread, and [FunAsr] as FunTalk calls it. */
object FunEngine {

    const val ENCODER = "funasr-encoder-q8_0.gguf"
    const val LLM = "qwen3-0.6b-q4_k_m-trim20k.gguf"

    // a tick keeps the last result but its last tokens, which the new audio most often changes
    const val KEEP = 6

    private val CPUS = Runtime.getRuntime().availableProcessors()

    // as X-ASR: 3 leave a big core to the UI
    private val THREADS = minOf(3, CPUS - 1).coerceAtLeast(1)

    /**
     * Every talk's recognizing, one call at a time on one native context; apart from [VoiceEngine.decoder], which
     * polishes and shows the text meanwhile. FunTalk.work blocks it while a talk waits for audio.
     */
    val thread: CoroutineDispatcher = Executors.newSingleThreadExecutor { Thread(it, "voice-fun").apply { isDaemon = true } }
        .asCoroutineDispatcher()

    /** Throws IllegalStateException saying why (a file, the CPU, memory); an Error if the library does not load. */
    fun open(path: (String) -> String): FunAsr = FunAsr.open(
        appContext.applicationInfo.nativeLibraryDir, path(ENCODER), path(LLM), THREADS, cores(), FunAsr.REPACK_ENC or FunAsr.REPACK_LLM,
    ).also {
        // a throw here would lose the model just opened, hundreds of MB native
        cpu = runCatching { FunAsr.cpuInfo() }.getOrElse { "unreadable (${it.javaClass.simpleName})" }
        Timber.i("fun cpu: %s", cpu)
    }

    /**
     * The CPU's features and the ggml variant and repack the last open loaded, for the log: a kernel path wrong on
     * one family of phones shows as theirs. Null until the model opens in this process.
     */
    @Volatile
    var cpu: String? = null
        private set

    // the fastest cores by their top clock: a little core holds every tick back; unreadable, the threads go anywhere
    private fun cores(): Long {
        val freqs = LongArray(minOf(CPUS, Long.SIZE_BITS)) { maxFreq(it) }
        return FunCores.pick(freqs, if (freqs.size == Long.SIZE_BITS) -1L else (1L shl freqs.size) - 1, THREADS)
    }

    private fun maxFreq(cpu: Int): Long = try {
        File("/sys/devices/system/cpu/cpu$cpu/cpufreq/cpuinfo_max_freq").readText().trim().toLong()
    } catch (@Suppress("SwallowedException") e: java.io.IOException) {
        0L
    } catch (@Suppress("SwallowedException") e: NumberFormatException) {
        0L
    }

    /** A runaway repeat stops here: 4 tokens and 8 a second of audio, the runtime taking a tick's kept prefix off it. */
    fun maxTokens(samples: Int, rate: Int = VoiceEngine.SAMPLE_RATE): Int = MIN_TOKENS + (TOKENS_PER_S * samples.toLong() / rate).toInt()

    /**
     * [asr] as FunTalk calls it, each call's pace told through [hints]; how long each call took is measured here,
     * around the whole native call.
     */
    internal class Recognizer(
        private val asr: FunAsr,
        private val hints: FunHints,
        private val clock: () -> Long = System::nanoTime,
    ) : FunRecognizer {
        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult? =
            timed { asr.tick(audio, from, n, KEEP, maxTokens(n), final) }

        override fun partEnd() = asr.partEnd()

        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>): FunResult? =
            timed { asr.decodeWhole(audio, from, n, draft, banned.toTypedArray(), hotwords.toTypedArray(), maxTokens(n)) }

        override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>): FunResult? =
            timed { asr.decodeSeam(audio, from, n, prefix, draft, banned.toTypedArray(), hotwords.toTypedArray(), maxTokens(n)) }

        override fun abort() = asr.abort()

        override fun resetAbort() = asr.resetAbort()

        override fun pace(pace: FunPace, draftMs: Long) =
            hints.before(if (BuildConfig.DEBUG && !VoiceDebug.adpf) FunPace.NONE else pace, draftMs)

        private inline fun timed(call: () -> FunAsr.Result): FunResult? {
            val at = clock()
            val result = call()
            val ms = (clock() - at) / NS_PER_MS
            hints.after(if (result.code >= 0) ms else -1)
            return funResult(result, ms)
        }
    }

    /** Null when aborted, as FunTalk takes it; a native failure is the talk's failure. */
    internal fun funResult(result: FunAsr.Result, ms: Long): FunResult? = when {
        result.code == FunAsr.ABORTED -> null
        result.code < 0 -> throw IllegalStateException("Fun-ASR failed: ${result.code}")
        else -> FunResult(result.text, ms, result.hitCap)
    }

    private const val MIN_TOKENS = 4
    private const val TOKENS_PER_S = 8
    private const val NS_PER_MS = 1_000_000L
}

/**
 * [talk]'s work on [thread] while [use] takes what it tells; [use]'s null or throw cancels the talk. Returns only once
 * the work has stopped: the models are let go after, and freeing the native context under a running call crashes.
 */
internal suspend fun <T : Any> workingOn(
    scope: CoroutineScope,
    thread: CoroutineDispatcher,
    talk: FunTalk,
    failed: (Throwable) -> Unit,
    ended: () -> Unit,
    use: suspend () -> T?,
): T? {
    val working = scope.launch(thread) {
        try {
            while (talk.work()) Unit
        } catch (e: CancellationException) {
            throw e
        } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
            failed(e)
        }
    }
    // also when cancelled before it ran: the texts' end never left waiting
    working.invokeOnCompletion { ended() }
    var result: T? = null
    try {
        result = use()
        return result
    } finally {
        if (result == null) talk.cancel()
        withContext(NonCancellable) { working.join() }
    }
}

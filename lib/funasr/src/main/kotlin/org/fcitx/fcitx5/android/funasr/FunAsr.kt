/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.funasr

/**
 * Fun-ASR-Nano through its C interface (`src/main/cpp/funasr/fa.h`): one recognizer, its calls on one thread but
 * [abort], from any. Audio is 16 kHz mono, [tick]'s, [decodeWhole]'s and [decodeSeam]'s `n` samples of `pcm` from `offset`.
 */
class FunAsr private constructor(@Volatile private var ptr: Long) : AutoCloseable {

    /** [code]: the UTF-8 bytes of [text], or [ABORTED] / [ERROR] with [text] empty; [drafted] and [accepted]: draft tokens checked and taken. */
    @Suppress("LongParameterList") // made by the JNI from fa_stats as it is
    class Result(
        val text: String,
        val code: Int,
        val encMs: Float,
        val prefillMs: Float,
        val decMs: Float,
        val tokens: Int,
        val drafted: Int,
        val accepted: Int,
        val hitCap: Boolean,
        val loopCut: Boolean,
    )

    // abort may come from another thread while close frees the context
    private val lock = Any()

    /** The current part from its start; [keep]: the last result's tokens dropped from its prefix; [final]: the part ended. */
    @Suppress("LongParameterList") // fa_tick's own
    fun tick(pcm: FloatArray, offset: Int, n: Int, keep: Int, maxTokens: Int, final: Boolean): Result {
        checkRange(pcm, offset, n)
        return nativeTick(open(), pcm, offset, n, keep, maxTokens, final)
    }

    fun partEnd() = nativePartEnd(open())

    /** The Linux thread ids a call made on this thread runs on, this one first; empty where unknown. On the recognizer thread. */
    fun threads(): IntArray = nativeThreads(open())

    /**
     * A whole block; [draft]: what was shown of it, ignored when anything is [banned]; [hotwords]: the user's words it
     * may hold, put in the prompt.
     */
    @Suppress("LongParameterList") // fa_decode_whole's own
    fun decodeWhole(
        pcm: FloatArray, offset: Int, n: Int, draft: String?, banned: Array<String>, hotwords: Array<String>, maxTokens: Int,
    ): Result {
        checkRange(pcm, offset, n)
        return nativeDecodeWhole(open(), pcm, offset, n, draft, banned, hotwords, maxTokens)
    }

    /**
     * A block with the untyped end of the one before: `pcm` from that one's start; [prefix] what is typed of it, forced
     * as the text's start. The text after [prefix] only; the rest as [decodeWhole].
     */
    @Suppress("LongParameterList") // fa_decode_seam's own
    fun decodeSeam(
        pcm: FloatArray, offset: Int, n: Int, prefix: String, draft: String?, banned: Array<String>, hotwords: Array<String>,
        maxTokens: Int,
    ): Result {
        checkRange(pcm, offset, n)
        return nativeDecodeSeam(open(), pcm, offset, n, prefix, draft, banned, hotwords, maxTokens)
    }

    /** From any thread: the call under way returns [ABORTED] soon, and so does every later one till [resetAbort]. */
    fun abort() = synchronized(lock) {
        if (ptr != 0L) nativeAbort(ptr)
    }

    /**
     * Calls run again. FunCalls makes it before each call under its own lock, the one it aborts under, so no abort is
     * lost or lands on the next; this object's lock only orders it against [close].
     */
    fun resetAbort() = synchronized(lock) {
        if (ptr != 0L) nativeResetAbort(ptr)
    }

    /** On the recognizer thread, with no call under way. */
    override fun close() = synchronized(lock) {
        if (ptr != 0L) nativeClose(ptr)
        ptr = 0L
    }

    private fun open(): Long = ptr.also { check(it != 0L) { "closed" } }

    // the native side reads the range as given
    private fun checkRange(pcm: FloatArray, offset: Int, n: Int) =
        require(offset >= 0 && n >= 0 && offset <= pcm.size - n) { "$offset+$n outside ${pcm.size}" }

    companion object {
        const val ABORTED = -1
        const val ERROR = -2
        const val REPACK_ENC = 1
        const val REPACK_LLM = 2

        init {
            System.loadLibrary("funasr-jni")
        }

        /** fa.h's FA_CPU_* bits this CPU lacks; 0: it runs here. */
        fun cpuMissing(): Int = nativeCpuMissing()

        /** fa.h's fa_cpu_info: the CPU's features and, once [open] loaded it, the CPU backend's variant; names only. */
        fun cpuInfo(): String = nativeCpuInfo()

        /** [backendDir]: the app's native library directory; [cpuMask] 0: any core. Throws [IllegalStateException] saying why it failed. */
        @Suppress("LongParameterList") // fa_open's own
        fun open(backendDir: String, encoder: String, llm: String, threads: Int, cpuMask: Long, flags: Int): FunAsr =
            FunAsr(nativeOpen(backendDir, encoder, llm, threads, cpuMask, flags))

        @JvmStatic
        private external fun nativeCpuMissing(): Int

        @JvmStatic
        private external fun nativeCpuInfo(): String

        @JvmStatic
        @Suppress("LongParameterList")
        private external fun nativeOpen(backendDir: String, encoder: String, llm: String, threads: Int, cpuMask: Long, flags: Int): Long

        @JvmStatic
        private external fun nativeClose(ptr: Long)

        @JvmStatic
        @Suppress("LongParameterList")
        private external fun nativeTick(ptr: Long, pcm: FloatArray, offset: Int, n: Int, keep: Int, maxTokens: Int, final: Boolean): Result

        @JvmStatic
        private external fun nativePartEnd(ptr: Long)

        @JvmStatic
        @Suppress("LongParameterList")
        private external fun nativeDecodeWhole(
            ptr: Long, pcm: FloatArray, offset: Int, n: Int, draft: String?, banned: Array<String>, hotwords: Array<String>,
            maxTokens: Int,
        ): Result

        @JvmStatic
        @Suppress("LongParameterList")
        private external fun nativeDecodeSeam(
            ptr: Long, pcm: FloatArray, offset: Int, n: Int, prefix: String, draft: String?, banned: Array<String>,
            hotwords: Array<String>, maxTokens: Int,
        ): Result

        @JvmStatic
        private external fun nativeThreads(ptr: Long): IntArray

        @JvmStatic
        private external fun nativeAbort(ptr: Long)

        @JvmStatic
        private external fun nativeResetAbort(ptr: Long)
    }
}

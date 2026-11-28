/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/**
 * Fun-ASR-Nano as [FunTalk] calls it, on the recognizer thread only but for [abort] and [resetAbort]: the app's wraps the native
 * runtime, a test's is a script under a fake clock. Audio is 16 kHz mono, [from] and [n] in samples of [audio].
 */
interface FunRecognizer {

    /** The current part from its start to now, again; [final]: the part ended. Null: aborted. */
    fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean): FunResult?

    /** The part is done: what the next tick may keep of the last is dropped. */
    fun partEnd()

    /**
     * A whole block at once, nothing kept from ticks; [draft] what was shown of it, [banned] phrases it may not write,
     * [hotwords] the user's words it may hold. Null: aborted.
     */
    @Suppress("LongParameterList") // fa_decode_whole's own
    fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>): FunResult?

    /**
     * A block with the end of the one before that is not typed yet: [from] at the earlier audio's start, [prefix] what
     * is typed of it, which the text goes on from and leaves out. The rest as [whole]. Null: aborted.
     */
    @Suppress("LongParameterList") // fa_decode_seam's own
    fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>): FunResult?

    /** From any thread: the call under way returns null soon, and so does any started before [resetAbort]. */
    fun abort()

    /** Calls run again; [FunTalk] makes it as it picks a job, under the lock it aborts under, so no abort is lost or stale. */
    fun resetAbort()
}

/** [ms]: how long it took; [hitCap]: it stopped at its token limit, so its end may be a runaway repeat. */
class FunResult(val text: String, val ms: Long, val hitCap: Boolean)

/** What a result becomes when it holds a phrase the user blocked; the app's writes it another way that sounds the same, if it can. */
fun interface FunBlocked {
    fun fix(text: String): Fix
}

sealed class Fix {
    /** Nothing blocked left in [text]. */
    class Clean(val text: String) : Fix()

    /** No other writing found: recognize again with these [phrases] banned; [text] the one judged, held-back characters written. */
    class Redecode(val phrases: List<String>, val text: String) : Fix()
}

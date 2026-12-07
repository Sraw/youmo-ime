/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import java.util.concurrent.TimeUnit
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * [inner] [k] times slower, for the debug switch that stands in for a slower phone: after each call it sleeps
 * (k − 1) times what the call took and says it took k times as long. An abort cuts the sleep short.
 */
class SlowedRecognizer(private val inner: FunRecognizer, private val k: Double) : FunRecognizer {

    private val lock = ReentrantLock()
    private val woken = lock.newCondition()
    private var aborted = false

    override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean) = slowed { inner.tick(audio, from, n, final) }

    override fun partEnd() = inner.partEnd()

    override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>) =
        slowed { inner.whole(audio, from, n, draft, banned, hotwords) }

    override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>) =
        slowed { inner.seam(audio, from, n, prefix, draft, banned, hotwords) }

    // the phone is told the inner call's time, FunTalk sees k times it: ticksLate counts against the latter
    override fun pace(pace: FunPace, draftMs: Long) = inner.pace(pace, draftMs)

    // the inner one told first: a call woken here returns to a caller that goes on as if the runtime had been aborted
    override fun abort() {
        inner.abort()
        lock.withLock {
            aborted = true
            woken.signalAll()
        }
    }

    override fun resetAbort() {
        lock.withLock { aborted = false }
        inner.resetAbort()
    }

    private fun slowed(call: () -> FunResult?): FunResult? {
        val result = call() ?: return null
        var left = TimeUnit.MILLISECONDS.toNanos(((k - 1) * result.ms).toLong())
        lock.withLock {
            while (!aborted && left > 0) left = woken.awaitNanos(left)
            if (aborted) return null
        }
        return FunResult(result.text, (result.ms * k).toLong(), result.hitCap)
    }
}

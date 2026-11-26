/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/** Ticks while speaking, or each part's text only once it ends; never back up within a talk once down. */
enum class Tier { STREAM, PART_BY_PART }

/** The status line's sentences, each told at most once a talk. */
enum class FunNotice {
    /** The phone is hot: each part's text comes once it ends. */
    HOT,

    /** Far behind: the end will be slow. */
    BEHIND,

    /** So far behind the microphone stopped. */
    STOPPED,
}

/** One talk's numbers for `voice timing:`; [releaseMs] from the release to the last text, -1 if not released. */
class FunTiming(
    val tier: Tier,
    val ticks: Int,
    val partEnds: Int,
    val wholes: Int,
    val wholesDropped: Int,
    val wholesAborted: Int,
    val releaseMs: Long,
)

/**
 * One talk recognized by Fun-ASR-Nano: the capture thread hands it audio and VAD odds ([heard]), the recognizer thread
 * calls [work] till it says the talk is done, and [out] gets text as `VoiceSegments` gives it ([Out.closed] a block's
 * final text, [Out.live] the block being spoken), so `VoiceLive` takes it as it is.
 *
 * This one has no blocks, parts or ticks yet: the talk is recognized once, whole, at the release.
 */
@Suppress("LongParameterList") // each is a value the app passes in, the ime-core way
class FunTalk(
    private val recognizer: FunRecognizer,
    private val clock: () -> Long,
    private val config: FunConfig,
    private val calibration: FunCalibration.State,
    private val blocked: FunBlocked,
    private val quiet: VoiceQuiet,
    private val out: Out,
) {
    interface Out {
        fun live(text: String)
        fun closed(text: String)
        fun notice(n: FunNotice)
        fun timing(t: FunTiming)
    }

    private val lock = ReentrantLock()
    private val wake = lock.newCondition()
    private var audio = FloatArray(config.sampleRate)
    private var count = 0
    private var tier = Tier.STREAM
    private var releasedAt = -1L
    private var cancelled = false
    private var done = false

    /** On the capture thread, so cheap: [prob] is silero's for these samples. */
    fun heard(samples: FloatArray, @Suppress("UNUSED_PARAMETER") prob: Float) {
        lock.withLock {
            if (releasedAt >= 0 || cancelled) return
            if (count + samples.size > audio.size) audio = audio.copyOf(maxOf(audio.size * 2, count + samples.size))
            samples.copyInto(audio, count)
            count += samples.size
        }
    }

    fun heat(tier: Tier) = lock.withLock {
        if (tier > this.tier) this.tier = tier
    }

    fun release() = lock.withLock {
        if (releasedAt < 0) releasedAt = clock()
        wake.signalAll()
    }

    /** Nothing more is typed; a recognition under way is aborted. */
    fun cancel() {
        lock.withLock {
            cancelled = true
            wake.signalAll()
        }
        recognizer.abort()
    }

    /** On the recognizer thread, again till false: the talk is done. Waits while there is nothing to do. */
    fun work(): Boolean {
        val pcm: FloatArray
        val n: Int
        val at: Long
        lock.withLock {
            while (releasedAt < 0 && !cancelled) wake.await()
            if (cancelled || done) return false
            done = true
            pcm = audio
            n = count
            at = releasedAt
        }
        val first = recognizer.whole(pcm, 0, n, null, emptyList())
        val text = first?.let { typed(it.text, pcm, n) }
        lock.withLock {
            if (cancelled) return false
        }
        if (!text.isNullOrEmpty() && quiet.keeps(text, 0, n.toLong())) out.closed(text)
        out.timing(FunTiming(lock.withLock { tier }, 0, 0, if (first != null) 1 else 0, 0, 0, clock() - at))
        return false
    }

    // a phrase still blocked after the second try is dropped with its text, never typed
    private fun typed(text: String, pcm: FloatArray, n: Int): String? = when (val fix = blocked.fix(text)) {
        is Fix.Clean -> fix.text
        is Fix.Redecode -> recognizer.whole(pcm, 0, n, null, fix.phrases)?.let { (blocked.fix(it.text) as? Fix.Clean)?.text }
    }

    /** What this talk taught of the phone's speed, for the app to keep. */
    val calibrationAfter: FunCalibration.State
        get() = calibration
}

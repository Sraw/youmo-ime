/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/**
 * How fast this phone recognizes: [stored] as the app kept it per device and pack version, then what this talk
 * measures. A sample taken hot, or [FunConfig.slowed] times slower than [stored] says, is not learnt from.
 */
class FunCalibration(private val stored: State, private val slowed: Double = FunConfig().slowed) {

    /**
     * A tick of a part [s] seconds long takes [tickMs0] + [tickMsPerS]·s; a whole block [wholeMsPerS] a second of audio.
     * [samples]: how many talks taught it; 0 is [NONE], nothing known yet.
     */
    data class State(val tickMs0: Double, val tickMsPerS: Double, val wholeMsPerS: Double, val samples: Int) {
        fun tickMs(seconds: Double) = tickMs0 + tickMsPerS * seconds
        fun wholeMs(seconds: Double) = wholeMsPerS * seconds

        companion object {
            val NONE = State(0.0, 0.0, 0.0, 0)

            /** Before anything is known: a flagship's guess, three times a Mac's with the encoder repacked and drafts checked. */
            val GUESS = State(42.0, 66.0, 75.0, 0)
        }
    }

    private val base = if (stored.samples > 0) stored else State.GUESS
    private val tickSeconds = ArrayList<Double>()
    private val tickMillis = ArrayList<Double>()
    private var wholeSeconds = 0.0
    private var wholeMillis = 0.0
    private var slowInARow = 0

    /** What this talk measured so far, else [stored], else [State.GUESS]. */
    var now = base
        private set

    /**
     * Learns from a tick of [seconds] that took [ms] unless [hot]; true once two in a row came slowed. [pacedMs]: the
     * time the phone was told it may take (ADPF), 0 if not told; no wider than the line, as not told.
     */
    fun tick(seconds: Double, ms: Long, hot: Boolean, pacedMs: Long = 0): Boolean {
        // within room it was given, the clocks were lowered on purpose: learnt, the line would slow with every talk. Nor
        // does it say the phone is not hot, so the calls around it still make a streak. Without room, the faster half of
        // ticks at full speed left out would raise the line instead
        if (ms <= pacedMs && pacedMs > now.tickMs(seconds) * (1 + ROOM)) return false
        if (judge(ms, stored.tickMs(seconds), hot)) {
            tickSeconds += seconds
            tickMillis += ms.toDouble()
            refit()
        }
        return slowInARow >= SLOW_IN_A_ROW
    }

    /** The same for a whole block of [seconds]. */
    fun whole(seconds: Double, ms: Long, hot: Boolean): Boolean {
        if (judge(ms, stored.wholeMs(seconds), hot)) {
            wholeSeconds += seconds
            wholeMillis += ms
            refit()
        }
        return slowInARow >= SLOW_IN_A_ROW
    }

    // one slow sample (a GC, a notification drawn) is not heat yet, but is not learnt from either. A short part's tens of
    // ms against a line fitted through the origin would read as slow without the slack
    private fun judge(ms: Long, expected: Double, hot: Boolean): Boolean {
        val slow = stored.samples > 0 && ms > slowed * expected + SLACK_MS
        slowInARow = if (slow) slowInARow + 1 else 0
        return !slow && !hot
    }

    private fun refit() {
        val (ms0, perS) = fitTicks()
        // no whole block measured yet: as much slower than the base as the ticks are
        val c = if (wholeSeconds > 0) wholeMillis / wholeSeconds else base.wholeMsPerS * (ms0 + perS * MID_S) / base.tickMs(MID_S)
        now = State(ms0, perS, c, base.samples)
    }

    private fun fitTicks(): Pair<Double, Double> {
        val n = tickSeconds.size
        if (n == 0) return base.tickMs0 to base.tickMsPerS
        if (n >= FIT_MIN && tickSeconds.max() - tickSeconds.min() >= FIT_SPREAD_S) {
            val mx = tickSeconds.average()
            val my = tickMillis.average()
            var sxy = 0.0
            var sxx = 0.0
            for (i in 0 until n) {
                sxy += (tickSeconds[i] - mx) * (tickMillis[i] - my)
                sxx += (tickSeconds[i] - mx) * (tickSeconds[i] - mx)
            }
            val slope = maxOf(0.0, sxy / sxx)
            val ms0 = my - slope * mx
            if (ms0 >= 0) return ms0 to slope
            // through the origin rather than a negative fixed cost
            return 0.0 to (0 until n).sumOf { tickSeconds[it] * tickMillis[it] } / tickSeconds.sumOf { it * it }
        }
        // too few or too alike to fit a line: the base's line, scaled
        val k = tickMillis.sum() / tickSeconds.sumOf { base.tickMs(it) }
        return base.tickMs0 * k to base.tickMsPerS * k
    }

    /** For the app to keep: [stored] moved towards this talk, or as it was if nothing was learnt. */
    val after: State
        get() {
            if (tickSeconds.isEmpty() && wholeSeconds == 0.0) return stored
            val talk = now
            if (stored.samples == 0) return talk.copy(samples = 1)
            fun ema(old: Double, new: Double) = old + EMA * (new - old)
            return State(
                ema(stored.tickMs0, talk.tickMs0), ema(stored.tickMsPerS, talk.tickMsPerS),
                ema(stored.wholeMsPerS, talk.wholeMsPerS), stored.samples + 1,
            )
        }

    private companion object {
        const val SLOW_IN_A_ROW = 2

        // a target this much over the line at least gave the clocks room to go down
        const val ROOM = 0.05

        const val FIT_MIN = 3
        const val FIT_SPREAD_S = 2.0
        const val MID_S = 5.0
        const val EMA = 0.3
        const val SLACK_MS = 100
    }
}

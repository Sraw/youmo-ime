/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/**
 * Time between ticks: [FunConfig.tickMs] at least, longer so ticks and the part ends that must be done keep within
 * [FunConfig.duty] of the time. Whole blocks are left out: they give way, so they must not stretch it.
 */
class FunInterval(private val config: FunConfig) {

    // each part end's finish time and length, for the last [WINDOW_MS]
    private val ends = ArrayDeque<Long>()
    private val costs = ArrayDeque<Long>()

    fun partEnd(at: Long, ms: Long) {
        ends.addLast(at)
        costs.addLast(ms)
    }

    /** What part ends took of the last [WINDOW_MS] up to [now]. */
    fun share(now: Long): Double {
        while (ends.isNotEmpty() && ends.first() < now - WINDOW_MS) {
            ends.removeFirst()
            costs.removeFirst()
        }
        return costs.sum().toDouble() / WINDOW_MS
    }

    /** For a tick predicted to take [tickMs]; no upper bound: a part shorter than it simply has no tick. */
    fun ms(now: Long, tickMs: Double): Long {
        val left = maxOf(config.duty - share(now), LEAST_LEFT)
        return maxOf(config.tickMs, (tickMs / left).toLong())
    }

    /**
     * What a tick [every] ms apart, predicted to take [tickMs] at full speed, may take where the phone is told:
     * [FunConfig.tickTargetShare] less what part ends take, so a tick slowed to it keeps them both within the duty; never
     * less than the tick itself.
     */
    fun tickTargetMs(now: Long, every: Long, tickMs: Double): Long =
        maxOf((config.tickTargetShare - share(now)) * every, tickMs).toLong()

    private companion object {
        const val WINDOW_MS = 30_000L

        // past the duty in part ends alone: ticks a minute apart, no division by zero
        const val LEAST_LEFT = 0.01
    }
}

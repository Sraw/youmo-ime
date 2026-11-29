/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/**
 * A minute of dictation with pauses on a phone [k] times slower than a Mac (its ticks 55/90/157/218/289 ms at
 * 1/2/4/6/8 s, whole blocks 25 ms a second), first use: the stream keeps ticking and most blocks get done whole.
 */
class FunDictationTest {

    private fun dictation(k: Double): FunSim {
        val sim = FunSim(tickCost = { s, _ -> (k * FunSim.mac(s)).toLong() }, wholeCost = { (k * FunSim.MAC_WHOLE_MS_PER_S * it).toLong() })
        val random = Random(20261126)
        // under 0.6 s, a segment's end, under 1.2 s, a block's end
        val pauses = doubleArrayOf(0.3, 0.8, 1.0, 1.5, 2.5)
        while (sim.scriptMs < 60_000) {
            repeat(sim.windows(1.5 + random.nextDouble() * 8.0)) {
                sim.odds(if (random.nextInt(40) == 0) 0.1f else 0.6f + 0.4f * random.nextFloat())
            }
            sim.silence(pauses[random.nextInt(pauses.size)])
        }
        return sim.run()
    }

    private fun check(k: Double) {
        val sim = dictation(k)
        val t = sim.timing!!
        val blocks = sim.talk.blocks
        val audio = blocks.sumOf { it.to - it.from }.toDouble()
        val wholeAudio = blocks.filter { it.whole != null }.sumOf { it.to - it.from }.toDouble()
        val share = wholeAudio / audio
        val parts = blocks.flatMap { it.parts }
        val ticks = sim.kinds('t').filter { it.done }
        assertSame(Tier.STREAM, t.tier)
        assertFalse(t.slowed)
        // ticks all through the talk, and in every part long enough for one
        val third = t.audioMs / 3
        for (i in 0 until 3) assertTrue(ticks.any { it.at in i * third until (i + 1) * third })
        assertTrue(parts.filter { it.to - it.from >= 3 * sim.config.sampleRate }.all { it.ticks > 0 })
        assertTrue(share > 0.5)
        // the release is planned on the calibration learnt so far, not on what the calls take: a second for its error
        assertTrue(t.releaseMs <= sim.config.releaseBudgetMs + 1000)
    }

    @Test
    fun `a minute of dictation on slower phones`() = assertRows(
        "three times a Mac" to { check(3.0) },
        "4.3 times a Mac" to { check(4.3) },
    )
}

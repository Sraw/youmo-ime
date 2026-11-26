/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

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
                sim.odds(if (random.nextInt(40) == 0) 0.3f else 0.6f + 0.4f * random.nextFloat())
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
        // a block done whole is at the blocks' CER, one left with its parts' text at the stream's
        val cer = WHOLE_CER * share + STREAM_CER * (1 - share)
        val busy = (t.tickMs + t.partEndMs + t.wholeMs).toDouble() / sim.now
        val parts = blocks.flatMap { it.parts }
        val ticks = sim.kinds('t').filter { it.done }
        println(
            (
                "dictation ×%.1f: audio %.1f s, blocks %d, parts %d, ticks %d (per part %s), interval %d–%d ms, " +
                    "wholes done %d/%d (audio share %.3f), aborted %d, dropped %d, release %d ms, busy %.3f " +
                    "(ticks %.3f, part ends %.3f, wholes %.3f), CER ≈ %.2f"
                ).format(
                    k, t.audioMs / 1000.0, blocks.size, parts.size, t.ticks, parts.map { it.ticks }, t.intervalMinMs,
                    t.intervalMaxMs, blocks.count { it.whole != null }, blocks.size, share, t.wholesAborted, t.wholesDropped,
                    t.releaseMs, busy, t.tickMs.toDouble() / sim.now, t.partEndMs.toDouble() / sim.now, t.wholeMs.toDouble() / sim.now, cer,
                ),
        )
        assertSame(Tier.STREAM, t.tier)
        assertFalse(t.slowed)
        // ticks all through the talk, and in every part long enough for one
        val third = t.audioMs / 3
        for (i in 0 until 3) assertTrue(ticks.any { it.at in i * third until (i + 1) * third })
        assertTrue(parts.filter { it.to - it.from >= 3 * sim.config.sampleRate }.all { it.ticks > 0 })
        assertTrue(cer in WHOLE_CER..STREAM_CER)
        assertTrue(share > 0.5)
        assertTrue(t.releaseMs <= sim.config.releaseBudgetMs + 1000)
    }

    @Test
    fun `a minute at three times a Mac`() = check(3.0)

    @Test
    fun `a minute at 4_3 times a Mac`() = check(4.3)

    private companion object {
        const val WHOLE_CER = 5.44
        const val STREAM_CER = 5.76
    }
}

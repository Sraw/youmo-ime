/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.voice.VoiceMarks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** fun-test1-issues.md §6.5: a block after a short pause recognized with the untyped end of the one before. */
class FunSeamTest {

    private val seam = VoiceMarks.SEAM

    // the first block's text, the second's alone, and the two as a seam writes them
    private fun sim(
        pause: Double, first: Double = 3.0, second: Double = 3.0,
        calibration: FunCalibration.State = FunCalibration.State.NONE, wholePerS: Double = 25.0,
        texts: Triple<String, String, String> = Triple("今天天气不错，我们去。", "公园散步。", "我们去公园散步。"),
    ) = FunSim(FunConfig(), calibration, tickCost = { _, _ -> 50 }, wholeCost = { (wholePerS * it).toLong() }).apply {
        say = { kind, from, _, _ ->
            when {
                kind == 'S' -> texts.third
                kind == 'W' && from == 0 -> texts.first
                kind == 'W' -> texts.second
                else -> "听"
            }
        }
        speech(first).silence(pause).speech(second)
    }

    @Test
    @Uat("VO-70")
    fun `a block after a pause under 3 s is recognized with the end before it, typed only up to its last clause`() {
        val sim = sim(2.9).silence(2.0).run()
        val s = sim.kinds('S').single()
        assertTrue(s.done)
        // from the first block's start, what of it was typed as the prefix, the held end and the second's ticks as draft
        assertEquals(0, s.from)
        assertEquals("今天天气不错，", s.prefix)
        assertEquals("我们去听", s.draft)
        // typed text is never taken back: the first block typed its head only, the seam's text replaced its end
        assertEquals(listOf("今天天气不错，", "我们去公园散步。"), sim.closed)
        val t = sim.timing!!
        assertEquals(listOf(0, 1, 0, 0), listOf(t.seamsMid, t.seamsLast, t.seamDownsMid, t.seamDownsLast))
        assertEquals(1, t.wholes)
        assertTrue(t.seamMs > 0)
    }

    @Test
    fun `past 3 s the end held is typed as it is and the next block is recognized alone`() {
        val sim = sim(3.1).silence(2.0).run()
        assertTrue(sim.kinds('S').isEmpty())
        assertEquals(listOf("今天天气不错，", "我们去。", "公园散步。"), sim.closed)
        val t = sim.timing!!
        assertEquals(listOf(0, 0, 0, 0), listOf(t.seamsMid, t.seamsLast, t.seamDownsMid, t.seamDownsLast))
        // nor held past the talk's end
        val alone = FunSim(FunConfig(), tickCost = { _, _ -> 50 }, wholeCost = { 50 }).apply { say = { _, _, _, _ -> "今天天气不错，我们去。" } }
        assertEquals(listOf("今天天气不错，", "我们去。"), alone.speech(3.0).silence(1.5).run().closed)
    }

    @Test
    fun `not past 40 s from the first block's start, the 。 taken out all the same`() {
        assertEquals(1, sim(1.5, 19.0, 19.0).silence(2.0).run().kinds('S').size)
        val far = sim(2.5, 19.0, 19.0).silence(2.0).run()
        assertTrue(far.kinds('S').isEmpty())
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), far.closed)
        assertEquals(1, far.timing!!.seamDownsLast)
    }

    @Test
    fun `the block before not final yet, the next is recognized alone at once and joined, the 。 left to the polish`() {
        // the first's whole cut short twice by the second's ticks (3 s, not the 150 ms foretold): it waits for the release
        val sim = sim(1.5, second = 6.0, calibration = FunCalibration.State(0.0, 20.0, 50.0, 3))
        sim.wholeCost = { if (it < 3.5) 3000 else 50 }
        sim.silence(2.0).run()
        val wholes = sim.kinds('W')
        assertEquals(listOf(false, false), wholes.filter { it.from == 0 }.take(2).map { it.done })
        assertTrue(wholes.first { it.from > 0 }.at < wholes.first { it.from == 0 && it.done }.at)
        assertTrue(sim.kinds('S').isEmpty())
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), sim.closed)
        assertEquals(1, sim.timing!!.seamDownsLast)
    }

    @Test
    fun `only the block alone fits before the next tick, alone, nothing fits, put off to the release`() {
        val calibration = FunCalibration.State(0.0, 20.0, 200.0, 3)
        // 600 ms, then 1200 ms alone fits the ~1.7 s before a tick would be due, 2200 ms with the end before does not
        val alone = sim(2.0, second = 6.0, calibration = calibration, wholePerS = 200.0).silence(2.0).run()
        assertTrue(alone.kinds('S').isEmpty())
        assertTrue(alone.kinds('W').all { it.at < alone.releaseAt })
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), alone.closed)
        // 1800 ms alone does not fit either: recognized at the release, where 2800 ms is past the budget
        val late = sim(2.0, second = 9.0, calibration = calibration, wholePerS = 200.0).silence(2.0).run()
        assertTrue(late.kinds('S').isEmpty())
        assertTrue(late.kinds('W').last().at >= late.releaseAt)
        assertEquals(1, late.timing!!.seamDownsLast)
    }

    @Test
    fun `a tick due aborts a seam and it counts, aborted twice it waits for the release`() {
        val sim = sim(1.5, calibration = FunCalibration.State(0.0, 20.0, 50.0, 3))
        // a seam's 7.5 s takes 5 s, not the 375 ms foretold; a block alone its 50 ms
        sim.wholeCost = { if (it > 7) 5000 else 50 }
        sim.silence(1.5).speech(6.0).run()
        val seams = sim.kinds('S').filter { it.from == 0 && it.n == sim.kinds('S').first().n }
        assertEquals(listOf(false, false, true), seams.map { it.done })
        // cut short by the third block's ticks, then tried at the release
        assertTrue(seams.take(2).all { s -> sim.kinds('t').any { it.at > s.at && it.at < s.at + s.ms } })
        assertTrue(seams[2].at >= sim.releaseAt)
        assertEquals(2, sim.timing!!.wholesAborted)
        assertEquals("今天天气不错，", sim.closed.first())
    }

    @Test
    fun `at the release the last block takes the end before it if what the plan left pays for it`() {
        // released as the second ends: 300 ms alone, 800 ms with the end before, of the 2 s
        val cheap = sim(2.0, calibration = FunCalibration.State(0.0, 20.0, 100.0, 3), wholePerS = 100.0).run()
        assertTrue(cheap.kinds('S').single().at >= cheap.releaseAt)
        assertEquals(listOf("今天天气不错，", "我们去公园散步。"), cheap.closed)
        assertEquals(1, cheap.timing!!.seamsLast)
        // 1200 ms alone, 2200 ms with it: alone, the 。 left to the polish
        val dear = sim(2.0, second = 6.0, calibration = FunCalibration.State(0.0, 20.0, 200.0, 3), wholePerS = 200.0).run()
        assertTrue(dear.kinds('S').isEmpty())
        assertTrue(dear.kinds('W').last().at >= dear.releaseAt)
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), dear.closed)
        assertEquals(listOf(0, 1), listOf(dear.timing!!.seamsLast, dear.timing!!.seamDownsLast))
    }

    @Test
    fun `a blocked phrase in a seam's text is recognized again as a seam without it`() {
        val sim = FunSim(
            FunConfig(),
            blocked = { if ("坏" in it) Fix.Redecode(listOf("坏词"), it) else Fix.Clean(it) },
            tickCost = { _, _ -> 50 },
            wholeCost = { 50 },
        )
        sim.say = { kind, from, _, banned ->
            when {
                kind == 'S' -> if (banned.isEmpty()) "我们去坏词公园。" else "我们去怀此公园。"
                kind == 'W' && from == 0 -> "今天天气不错，我们去。"
                else -> "听"
            }
        }
        sim.speech(3.0).silence(2.0).speech(3.0).silence(2.0).run()
        assertEquals(listOf(emptyList(), listOf("坏词")), sim.kinds('S').map { it.banned })
        assertEquals("今天天气不错，", sim.kinds('S')[1].prefix)
        assertEquals(listOf("今天天气不错，", "我们去怀此公园。"), sim.closed)
    }

    @Test
    fun `a block with no clause to type holds it all and the seam starts with no prefix`() {
        val sim = sim(2.0, texts = Triple("我们去", "公园散步。", "我们去公园散步。")).silence(2.0).run()
        val s = sim.kinds('S').single()
        assertEquals(0, s.from)
        assertEquals("", s.prefix)
        assertEquals(listOf("我们去公园散步。"), sim.closed)
    }

    @Test
    fun `seams chain, the third goes back to the first's start with all typed of it as the prefix`() {
        val sim = sim(1.5)
        val second = sim.windows(7.5) * 512
        sim.say = { kind, from, n, _ ->
            when {
                kind == 'S' && n <= second + 512 -> "我们去公园，散步。"
                kind == 'S' -> "散步好吗？"
                kind == 'W' && from == 0 -> "今天天气不错，我们去。"
                else -> "听"
            }
        }
        sim.silence(1.5).speech(3.0).silence(2.0).run()
        val seams = sim.kinds('S')
        assertEquals(listOf(0, 0), seams.map { it.from })
        assertEquals(listOf("今天天气不错，", "今天天气不错，我们去公园，"), seams.map { it.prefix })
        assertEquals(listOf("今天天气不错，", "我们去公园，", "散步好吗？"), sim.closed)
        val t = sim.timing!!
        assertEquals(listOf(1, 1, 0, 0), listOf(t.seamsMid, t.seamsLast, t.seamDownsMid, t.seamDownsLast))
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.voice.VoiceLive
import org.fcitx.fcitx5.android.input.voice.VoiceMarks
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A block after a short pause recognized with the untyped end of the one before. */
class FunSeamTest {
    // the first block recognized whole after its part's end, the whole line learnt from it as the plan is costed
    private val wholeAfter = FunConfig(wholeAtPartEnd = false)

    private val seam = VoiceMarks.SEAM

    // the first block's text, the second's alone, and the two as a seam writes them
    private fun sim(
        pause: Double, first: Double = 3.0, second: Double = 3.0,
        calibration: FunCalibration.State = FunCalibration.State.NONE, wholePerS: Double = 25.0,
        texts: Triple<String, String, String> = Triple("今天天气不错，我们去。", "公园散步。", "我们去公园散步。"),
        config: FunConfig = FunConfig(),
    ) = FunSim(config, calibration, tickCost = { _, _ -> 50 }, wholeCost = { (wholePerS * it).toLong() }).apply {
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
        // the first block of one part took its end's text, recognized whole
        assertEquals(listOf(0, 1), listOf(t.wholes, t.wholesAtPartEnd))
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

    // 18.8 s: with its 0.5 s lead and 0.6 s pause a block of 19 s would pass 20 s and be split
    @Test
    fun `not past 40 s from the first block's start, the 。 taken out all the same`() {
        assertEquals(1, sim(1.5, 18.8, 18.8).silence(2.0).run().kinds('S').size)
        val far = sim(2.5, 18.8, 18.8).silence(2.0).run()
        assertTrue(far.kinds('S').isEmpty())
        // and typed with the held end: no seam can reach back past it
        assertEquals(listOf("今天天气不错，", "我们去$seam", "公园散步。"), far.closed)
        assertEquals(1, far.timing!!.seamDownsLast)
    }

    @Test
    fun `the block before not final yet, the next is recognized alone at once and joined, the 。 left to the polish`() {
        // the first's whole cut short twice by the second's ticks (3 s, not the 150 ms foretold): it waits for the release
        val sim = sim(1.5, second = 6.0, calibration = FunCalibration.State(0.0, 20.0, 50.0, 3), config = wholeAfter)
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
        val alone = sim(2.0, second = 6.0, calibration = calibration, wholePerS = 200.0, config = wholeAfter).silence(2.0).run()
        assertTrue(alone.kinds('S').isEmpty())
        assertTrue(alone.kinds('W').all { it.at < alone.releaseAt })
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), alone.closed)
        // 1800 ms alone does not fit either: recognized at the release, where 2800 ms is past the budget
        val late = sim(2.0, second = 9.0, calibration = calibration, wholePerS = 200.0, config = wholeAfter).silence(2.0).run()
        assertTrue(late.kinds('S').isEmpty())
        assertTrue(late.kinds('W').last().at >= late.releaseAt)
        assertEquals(1, late.timing!!.seamDownsLast)
    }

    @Test
    fun `a tick due aborts a seam and it counts, then the block is recognized alone`() {
        val sim = sim(1.5, calibration = FunCalibration.State(0.0, 20.0, 50.0, 3))
        // a seam's 7.5 s takes 5 s, not the 375 ms foretold; a block alone its 50 ms
        sim.wholeCost = { if (it > 7) 5000 else 50 }
        sim.silence(1.5).speech(6.0).run()
        val first = sim.kinds('S').first()
        assertEquals(0, first.from)
        assertFalse(first.done)
        // cut short by the third block's ticks, then the second alone before the release, not a seam again
        assertTrue(sim.kinds('t').any { it.at > first.at && it.at < first.at + first.ms })
        assertEquals(1, sim.kinds('S').count { it.n == first.n })
        val alone = sim.kinds('W').first { it.from > 0 && it.at > first.at }
        assertTrue(alone.done && alone.at < sim.releaseAt)
        assertEquals(1, sim.timing!!.wholesAborted)
        // the third block's seam at the release goes back to the first's start, nothing of the second typed yet
        assertEquals(listOf("今天天气不错，", "我们去公园散步。"), sim.closed)
    }

    @Test
    fun `at the release the last block takes the end before it if what the plan left pays for it`() {
        // released as the second ends: 300 ms alone, 800 ms with the end before, of the 2 s
        val cheap = sim(2.0, calibration = FunCalibration.State(0.0, 20.0, 100.0, 3), wholePerS = 100.0, config = wholeAfter).run()
        assertTrue(cheap.kinds('S').single().at >= cheap.releaseAt)
        assertEquals(listOf("今天天气不错，", "我们去公园散步。"), cheap.closed)
        assertEquals(1, cheap.timing!!.seamsLast)
        // 1200 ms alone, 2200 ms with it: alone, the 。 left to the polish
        val dear = sim(2.0, second = 6.0, calibration = FunCalibration.State(0.0, 20.0, 200.0, 3), wholePerS = 200.0, config = wholeAfter).run()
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
        val second = sim.windows(7.5) * 512 + 4800 // the pad after its speech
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

    @Test
    fun `typed with an end held, the text and what is typed of it are as before seams`() {
        // tapping the microphone types only VoiceLive's settled part, which ended at the same clause
        val old = VoiceLive().closed("今天天气不错，我们去。")
        val now = VoiceLive().run {
            closed("今天天气不错，", held = true)
            heard("我们去。")
        }
        assertEquals(old.whole, now.whole)
        assertEquals(old.whole.substring(0, old.settled), now.whole.substring(0, now.settled))
        // and the held end shows among what is said, with the next block's ticks after it
        assertTrue(sim(2.9).silence(2.0).run().lives.any { it.startsWith("我们去。听") })
    }

    @Test
    fun `a seam with no text of its own leaves the end held as it was`() {
        val sim = sim(2.0, texts = Triple("今天天气不错，我们去。", "公园散步。", "")).silence(2.0).run()
        assertEquals(1, sim.kinds('S').size)
        assertEquals(listOf("今天天气不错，", "我们去。"), sim.closed)
    }

    @Test
    fun `seams are told the user's words as whole blocks are, a second try by its first text`() {
        val sim = FunSim(
            FunConfig(),
            blocked = { if ("坏" in it) Fix.Redecode(listOf("坏词"), it) else Fix.Clean(it) },
            tickCost = { _, _ -> 50 },
            wholeCost = { 50 },
            hotwords = { listOf(it) },
        )
        sim.say = { kind, from, _, banned ->
            when {
                kind == 'S' -> if (banned.isEmpty()) "我们去坏词公园。" else "我们去怀此公园。"
                kind == 'W' && from == 0 -> "今天天气不错，我们去。"
                else -> "听"
            }
        }
        sim.speech(3.0).silence(2.0).speech(3.0).silence(2.0).run()
        assertEquals(listOf(listOf("我们去听"), listOf("我们去公园。")), sim.kinds('S').map { it.hotwords })
    }

    @Test
    fun `seams are not learnt from as whole blocks, being cheaper a second`() {
        val sim = sim(2.9, config = wholeAfter).apply { wholeCost = { (if (it > 5) 10.0 * it else 25.0 * it).toLong() } }.silence(2.0).run()
        assertEquals(1, sim.kinds('S').size)
        assertEquals(25.0, sim.talk.calibrationAfter.wholeMsPerS, 0.5)
    }

    @Test
    fun `a downgrade keeps the 。 between two numbers or English words`() {
        val digits = sim(2.5, 18.8, 18.8, texts = Triple("价格是100。", "200块的那个也行", "")).silence(2.0).run()
        assertTrue(digits.kinds('S').isEmpty())
        assertEquals("价格是100。200块的那个也行", digits.closed.joinToString(""))
        val words = sim(2.5, 18.8, 18.8, texts = Triple("我买了iPhone。", "15很好", "")).silence(2.0).run()
        assertEquals("我买了iPhone。15很好", words.closed.joinToString(""))
    }

    @Test
    fun `a blocked phrase the two ends make at a downgrade is cleaned`() {
        val sim = FunSim(
            FunConfig(),
            blocked = { Fix.Clean(it.replace("坏词", "怀此")) },
            tickCost = { _, _ -> 50 },
            wholeCost = { 50 },
        )
        sim.say = { kind, from, _, _ -> if (kind == 'W' && from == 0) "今天天气不错，我们去坏。" else if (kind == 'W') "词公园。" else "听" }
        sim.speech(18.8).silence(2.5).speech(18.8).silence(2.0).run()
        assertEquals("今天天气不错，我们去怀此公园。", sim.closed.joinToString(""))
    }

    // a seam may go 6.5 s back
    private fun near(vararg says: Pair<Char, String>, blocked: FunBlocked = FunBlocked { Fix.Clean(it) }) =
        FunSim(FunConfig(seamMaxMs = 6500), blocked = blocked, tickCost = { _, _ -> 50 }, wholeCost = { 50 }).apply {
            say = { kind, from, _, _ ->
                when {
                    kind == 'S' -> says.first { it.first == 'S' }.second
                    kind == 'W' && from == 0 -> says.first { it.first == '1' }.second
                    kind == 'W' -> says.first { it.first == '2' }.second
                    else -> "听"
                }
            }
            speech(3.0).silence(1.5).speech(3.0).silence(1.5).speech(0.8).silence(2.0)
        }

    @Test
    fun `after a downgrade typed into its own text, the next seam starts at its start with that as the prefix`() {
        val sim = near('1' to "今天天气不错，我们去。", '2' to "公园，散步。", 'S' to "散步好吗？").run()
        val s = sim.kinds('S').single()
        assertTrue(s.from > 0)
        assertEquals("公园，", s.prefix)
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园，", "散步好吗？"), sim.closed)
    }

    @Test
    fun `a blocked phrase on one side of a held seam's mark keeps the mark while said`() {
        // the third block's ticks write it after the second's text, all of it held behind the downgrade's mark
        // the second alone, as only it fits before a tick (as above); no clause in it, so all of it held
        val sim = FunSim(
            FunConfig(), FunCalibration.State(0.0, 20.0, 200.0, 3),
            blocked = { Fix.Clean(it.replace("坏词", "怀此")) }, tickCost = { _, _ -> 50 }, wholeCost = { (200 * it).toLong() },
        )
        sim.say = { kind, from, _, _ ->
            when {
                kind == 'S' -> "散步好吗？"
                kind == 'W' && from == 0 -> "今天天气不错，我们去。"
                kind == 'W' -> "公园散步"
                else -> "坏词"
            }
        }
        sim.speech(3.0).silence(2.0).speech(6.0).silence(1.5).speech(3.0).silence(2.0).run()
        assertTrue(sim.lives.toString(), sim.lives.any { seam in it && it.endsWith("怀此") })
    }

    @Test
    fun `a seam slower or faster than the whole block's line is no sample of heat`() {
        // the seam slow against the whole-block line, then the first tick after it: were the seam judged, two in a row
        lateinit var sim: FunSim
        var slowOnce = true
        val stored = FunCalibration.State(0.0, 20.0, 25.0, 3)
        sim = FunSim(
            FunConfig(), stored,
            tickCost = { _, _ -> if (slowOnce && sim.calls.any { it.kind == 'S' && it.done }) 1000L.also { slowOnce = false } else 10L },
            wholeCost = { if (it > 5) (100 * it).toLong() else (10 * it).toLong() },
        )
        sim.say = { kind, from, _, _ -> if (kind == 'S') "我们去公园散步。" else if (kind == 'W' && from == 0) "今天天气不错，我们去。" else if (kind == 'W') "公园散步。" else "听" }
        sim.speech(3.0).silence(1.5).speech(3.0).silence(3.5).speech(5.0).silence(2.0).run()
        assertEquals(1, sim.kinds('S').size)
        assertFalse(slowOnce)
        assertTrue(sim.notices.toString(), sim.notices.isEmpty())
    }

    @Test
    fun `a downgrade no seam can reach back past types the end held and holds from its own start`() {
        val sim = near('1' to "我们去", '2' to "公园", 'S' to "公园散步。").run()
        val s = sim.kinds('S').single()
        assertTrue(s.from > 0)
        assertEquals("", s.prefix)
        assertEquals(listOf("我们去", "公园散步。"), sim.closed)
    }

    @Test
    fun `at the release a seam never takes a chosen block's budget`() {
        // both pending at the plan, the first still running: 1.8 s and 2 s alone of the 5 s, the seam 4.7 s
        val sim = FunSim(FunConfig(releaseBudgetMs = 5000, wholeAtPartEnd = false), FunCalibration.State(0.0, 20.0, 600.0, 3), tickCost = { _, _ -> 50 }, wholeCost = { (600 * it).toLong() })
        sim.say = { kind, from, _, _ -> if (kind == 'W' && from == 0) "今天天气不错，我们去。" else if (kind == 'W') "公园散步。" else "听" }
        sim.speech(3.0).silence(1.5).speech(3.0).run()
        assertTrue(sim.kinds('S').isEmpty())
        assertEquals(2, sim.kinds('W').count { it.done && it.at + it.ms > sim.releaseAt })
        assertEquals(0, sim.timing!!.wholesDropped)
        assertEquals(listOf("今天天气不错，", "我们去${seam}公园散步。"), sim.closed)
    }
}

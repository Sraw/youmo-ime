/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.fcitx.fcitx5.android.input.voice.VoiceQuiet
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.concurrent.TimeUnit

class FunTalkTest {

    @Test
    fun `a part shows as it is ticked, its end replaces the ticks, the block's whole text closes it`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0).silence(2.0).run()
        assertEquals("tPW", sim.calls.joinToString("") { it.kind.toString() })
        assertEquals(listOf("听0-20|", "片0-33|"), sim.lives)
        assertEquals(listOf("整0-33|"), sim.closed)
        // the whole block is checked against what showed of it
        assertEquals("片0-33|", sim.kinds('W').single().draft)
        val t = sim.timing!!
        assertEquals(listOf(1, 1, 1, 0, 0, 1), listOf(t.ticks, t.partEnds, t.wholes, t.wholesDropped, t.wholesAborted, t.blocks))
        assertEquals(0L, t.releaseMs)
        assertEquals(2000L, t.intervalMinMs)
    }

    @Test
    fun `part ends come first and in order, never dropped, and no tick runs while one waits`() {
        var slowEnd = true
        // kept as known, so the one slow part end is not learnt and does not stretch the ticks
        val sim = FunSim(FunSim.APART,
            calibration = FunCalibration.State(0.0, 50.0, 50.0, 3),
            tickCost = { s, final -> if (final && slowEnd) 3000L.also { slowEnd = false } else (50 * s).toLong() },
            wholeCost = { (50 * it).toLong() },
        ).speech(3.0).silence(0.7).speech(6.0).silence(2.0).run()
        val ends = sim.kinds('P')
        assertEquals(2, ends.size)
        assertTrue(ends.all { it.done })
        assertTrue(ends[0].from < ends[1].from)
        for (tick in sim.kinds('t')) assertTrue(ends.none { tick.at >= it.at && tick.at < it.at + it.ms })
        assertTrue(sim.kinds('t').any { it.from == ends[1].from })
        assertEquals(1, sim.closed.size)
    }

    @Test
    fun `a whole block that cannot be done before the next tick is not started, past the budget it takes its parts' text`() {
        val sim = FunSim(FunSim.APART,
            calibration = FunCalibration.State(0.0, 20.0, 1000.0, 3),
            tickCost = { s, _ -> (20 * s).toLong() },
            wholeCost = { (1000 * it).toLong() },
        ).speech(3.0).silence(1.5).speech(3.0).silence(0.3).run()
        assertTrue(sim.kinds('W').isEmpty())
        assertEquals(2, sim.closed.size)
        assertTrue(sim.closed.all { it.startsWith("片") })
        assertEquals(2, sim.timing!!.wholesDropped)
        assertSame(Tier.STREAM, sim.timing!!.tier)
    }

    @Test
    fun `a tick due aborts a whole block, aborted twice, it waits for the release, where the budget decides`() {
        val sim = FunSim(FunSim.APART,
            calibration = FunCalibration.State(0.0, 10.0, 500.0, 3),
            tickCost = { s, _ -> (10 * s).toLong() },
            wholeCost = { (1000 * it).toLong() },
        )
        repeat(3) { sim.speech(if (it == 0) 3.0 else 6.0).silence(1.3) }
        sim.speech(6.0).run()
        val wholes = sim.kinds('W')
        assertEquals(listOf(false, false, true), wholes.map { it.done })
        assertTrue(wholes.all { it.from == 0 })
        // the first two cut short by the next block's first tick
        assertTrue(wholes.take(2).all { w -> sim.kinds('t').any { it.at > w.at && it.at < w.at + w.ms } })
        val t = sim.timing!!
        assertEquals(2, t.wholesAborted)
        assertEquals(3, t.wholesDropped)
        assertEquals(4, sim.closed.size)
        assertTrue(sim.closed[0].startsWith("整0-"))
        assertTrue(sim.closed.drop(1).all { it.startsWith("片") })
    }

    // as a_whole_block_failing_is_not_asked_again_and_again: an uncut failure counts as an abort, else it is asked again
    // every step of the pause
    @Test
    fun `a whole block failing is not asked again and again`() {
        val sim = FunSim(FunConfig(seamPauseMs = 0, wholeAtPartEnd = false), wholeCost = { 10 }).apply { wholeFails = true }
        sim.talk.heat(Tier.PART_BY_PART)
        sim.speech(3.0).silence(5.0).run()
        // before the release, which has the block's last try
        val wholes = sim.kinds('W').count { it.at < sim.releaseAt }
        assertTrue("$wholes whole calls", wholes in 1..2)
    }

    @Test
    fun `a tick is aborted when its part ends, and the release aborts the one under way`() {
        val ended = FunSim(tickCost = { _, final -> if (final) 100 else 1500 }, wholeCost = { 50 }).speech(2.5).silence(2.0).run()
        assertFalse(ended.kinds('t').single().done)
        assertEquals(0, ended.timing!!.ticks)
        assertEquals(listOf("整0-27|"), ended.closed)

        val released = FunSim(tickCost = { _, _ -> 1500 }, wholeCost = { 50 }).speech(2.5).apply { releaseAt = 2304 }.run()
        assertEquals(1, released.aborts)
        // the last block whole within the budget: its part's end is not needed
        assertTrue(released.kinds('P').isEmpty())
        assertEquals(listOf("整0-23|"), released.closed)
        assertEquals(50L, released.timing!!.releaseMs)
    }

    @Test
    fun `far behind is told once past 30 s and the microphone stops past 60 s`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, final -> if (final) 50_000 else 10 })
        repeat(12) { sim.speech(7.0).silence(0.7) }
        sim.run()
        val t = sim.timing!!
        assertEquals(listOf(FunNotice.BEHIND, FunNotice.STOPPED), sim.notices)
        // stopped soon past 60 s behind, not at the 92 s said
        assertTrue("${t.audioMs}", t.audioMs in 60_000L..72_000L)
        assertTrue(t.backlogMaxMs > 60_000)
        assertTrue(sim.kinds('P').all { it.done })
        assertTrue(sim.closed.isNotEmpty() && sim.closed.all { it.isNotEmpty() })
    }

    @Test
    fun `15 s with no final text after the release gives up, what was final typed`() {
        var wholes = 0
        val sim = FunSim(
            calibration = FunCalibration.State(0.0, 50.0, 100.0, 3),
            tickCost = { s, _ -> (50 * s).toLong() },
            wholeCost = { if (wholes++ == 0) 100 else 20_000 },
        ).speech(3.0).silence(2.0).speech(3.0).silence(0.3)
        sim.watchGiveUp = true
        sim.run()
        // the second block's tick showed and is taken back
        assertEquals(listOf("整0-33|", ""), sim.closed)
        val t = sim.timing!!
        assertTrue(t.givenUp)
        assertTrue(t.releaseMs in 15_000..15_100)
        assertFalse(sim.kinds('W').last().done)
    }

    @Test
    fun `heat lowers the tier for the rest of the talk, told once`() {
        lateinit var sim: FunSim
        sim = FunSim(tickCost = { _, final ->
            if (!final) {
                sim.talk.heat(Tier.PART_BY_PART)
                sim.talk.heat(Tier.STREAM)
            }
            100
        }, wholeCost = { 50 }).speech(9.0).silence(2.0)
        sim.run()
        assertEquals(1, sim.kinds('t').size)
        assertEquals(2, sim.kinds('P').size)
        assertEquals(listOf(FunNotice.HOT), sim.notices)
        assertSame(Tier.PART_BY_PART, sim.timing!!.tier)
        assertEquals(1, sim.closed.size)
    }

    @Test
    fun `slower than calibrated by half again twice in a row is heat, and nothing slow or hot is learnt`() {
        val stored = FunCalibration.State(0.0, 20.0, 50.0, 3)
        val sim = FunSim(calibration = stored, tickCost = { s, _ -> (100 * s).toLong() }, wholeCost = { (50 * it).toLong() })
            .speech(7.0).silence(2.0).run()
        assertEquals(2, sim.kinds('t').size)
        assertEquals(listOf(FunNotice.HOT), sim.notices)
        assertTrue(sim.timing!!.slowed)
        assertEquals(stored, sim.talk.calibrationAfter)
    }

    @Test
    fun `a first talk learns the phone's speed`() {
        val sim = FunSim(FunSim.APART).speech(7.0).silence(2.0).run()
        val learnt = sim.talk.calibrationAfter
        assertEquals(1, learnt.samples)
        assertEquals(FunSim.MAC_WHOLE_MS_PER_S, learnt.wholeMsPerS, 1.0)
        assertTrue(learnt.tickMsPerS > 20)
    }

    @Test
    fun `a whole block is told the user's words by what was heard of it, a second try by its first's text`() {
        val heard = ArrayList<String>()
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }, hotwords = { heard += it; listOf("徐婧") }).speech(3.0).silence(2.0).run()
        assertEquals(listOf("徐婧"), sim.kinds('W').single().hotwords)
        assertEquals(listOf("片0-33|"), heard)
        val bad = "坏词"
        val blocked = FunBlocked { if (bad in it) Fix.Redecode(listOf(bad), it) else Fix.Clean(it) }
        val asked = ArrayList<String>()
        FunSim(FunSim.APART, blocked = blocked, tickCost = { _, _ -> 100 }, wholeCost = { 50 }, hotwords = { asked += it; emptyList() }).apply {
            say = { kind, _, _, banned -> if (kind != 'W') "嗯" else if (banned.isEmpty()) "有个坏词" else "有个怀此" }
        }.speech(1.0).silence(2.0).run()
        assertEquals(listOf("嗯", "有个"), asked)
    }

    @Test
    fun `a blocked phrase is written another way, else recognized again without it, else taken out`() {
        val bad = "坏词"
        val blocked = FunBlocked { if (bad in it) Fix.Redecode(listOf(bad), it) else Fix.Clean(it.replace("怀", "槐")) }
        fun sim(first: String, second: String) = FunSim(blocked = blocked, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply {
            say = { kind, _, _, banned -> if (kind != 'W') "嗯" else if (banned.isEmpty()) first else second }
        }.speech(1.0).silence(2.0).run()
        val again = sim("有个坏词", "有个怀此")
        assertEquals(listOf(emptyList(), listOf(bad)), again.kinds('W').map { it.banned })
        assertNull(again.kinds('W')[1].draft)
        assertEquals(listOf("有个槐此"), again.closed)
        assertEquals(listOf("还是"), sim("有个坏词", "还是坏词").closed)
        // taken out as VoiceBlocking takes it out: no mark left leading
        assertEquals(listOf("你好"), sim("坏词，你好", "坏词，你好").closed)
    }

    @Test
    fun `the room the base VAD heard no speech in is not shown nor typed, nor nothing heard`() {
        // the cuts' odds took it for speech: Fun's 「I'm sorry.」 and 「哈哈」 of a noise
        for (said in listOf("I'm sorry.", "哈哈")) {
            val room = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }, voiced = false).apply { say = { _, _, _, _ -> said } }
                .speech(3.0).silence(2.0).run()
            assertEquals(said, emptyList<String>(), room.closed)
            assertEquals(said, emptyList<String>(), room.lives)
            // recognized, its one part's end as its whole
            assertEquals(said, 1, room.timing!!.wholesAtPartEnd)
        }
        // heard: typed
        val speech = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { say = { _, _, _, _ -> "哈哈" } }.speech(3.0).silence(2.0).run()
        assertEquals(listOf("哈哈"), speech.closed)
        val nothing = FunSim().silence(1.0).run()
        assertEquals(emptyList<String>(), nothing.closed)
        assertEquals(0, nothing.timing!!.wholes)
        assertEquals(0, nothing.timing!!.blocks)
    }

    @Test
    fun `a noise's block open beside a heard one shows nothing while it is open, as it types nothing at its close`() {
        // the heard block's whole pass is slow: cut by the noise's ticks, so both are open at once
        val sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 3000 }).apply { say = { _, at, _, _ -> if (tenths(at) >= 40) "噪" else "话" } }
            .speech(3.0).silence(1.5).noise(3.0).silence(2.0).run()
        assertTrue(sim.lives.any { it.startsWith("话") })
        assertEquals(emptyList<String>(), sim.lives.filter { "噪" in it })
        assertEquals(listOf("话"), sim.closed)
    }

    @Test
    fun `a cancel aborts the recognition and types nothing`() {
        lateinit var sim: FunSim
        sim = FunSim(tickCost = { _, _ -> sim.talk.cancel().let { 100L } }).speech(3.0).silence(2.0)
        sim.run()
        assertEquals(1, sim.aborts)
        assertTrue(sim.closed.isEmpty())
        assertNull(sim.timing)
        // the talk line's count when no timing came
        assertEquals(1, sim.talk.blocksSoFar)
        sim.talk.heard(FloatArray(512), 1f)
        assertFalse(sim.talk.work())
    }

    @Test
    fun `a part's end never starts from a tick past its cut`() {
        // the soft cut at 8 s goes back to the quiet window at 5.5 s, behind the tick at 6 s
        val sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(5.5).odds(0.1f).speech(4.5).silence(2.0).run()
        val ends = sim.kinds('P')
        assertEquals(2, ends.size)
        assertTrue(sim.kinds('t').any { it.done && it.from == 0 && it.from + it.n > ends[0].from + ends[0].n })
        assertEquals(-1, ends[0].prefixTo)
    }

    @Test
    fun `no tick once the speech pauses, the part's end starts from the last tick before it`() {
        // the part ends at 3.5 s once 600 ms of quiet have passed: none at 4 s, in the quiet
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 50 }, wholeCost = { 50 }).speech(3.5).silence(2.0).run()
        val tick = sim.kinds('t').single()
        val end = sim.kinds('P').single()
        assertEquals(tick.from + tick.n, end.prefixTo)
        assertEquals(1, sim.timing!!.ticks)
        // a pause shorter than a part's end puts the tick off till the speech is back
        val back = FunSim(FunSim.APART, tickCost = { _, _ -> 50 }, wholeCost = { 50 }).speech(1.9).silence(0.4).speech(1.0).silence(2.0).run()
        assertTrue(back.kinds('t').first().at >= 2300)
    }

    @Test
    fun `a block of one part takes its end recognized whole, the last tick its draft, no second call`() {
        val heard = ArrayList<String>()
        val sim = FunSim(
            FunConfig(seamPauseMs = 0), tickCost = { _, _ -> 100 }, wholeCost = { 50 }, hotwords = { heard += it; listOf("徐婧") },
        ).speech(3.0).silence(2.0).run()
        assertEquals("tW", sim.calls.joinToString("") { it.kind.toString() })
        val w = sim.kinds('W').single()
        // as the block's whole would be: from its start to its end, nothing kept from the ticks
        assertEquals(0, w.from)
        assertEquals(sim.windows(3.0) * 512 + 4800, w.n)
        assertEquals(-1, w.prefixTo)
        assertEquals("听0-20|", w.draft)
        assertEquals(listOf("徐婧"), w.hotwords)
        // and its text asked after: no word in it the call was not given
        assertEquals(listOf("听0-20|", "整0-33|"), heard)
        assertEquals(listOf("整0-33|"), sim.closed)
        // closed as the block ends, 1.2 s after the part, not after a call more
        assertTrue(sim.lives.contains("整0-33|"))
        val t = sim.timing!!
        assertEquals(listOf(1, 1, 0, 1), listOf(t.ticks, t.partEnds, t.wholes, t.wholesAtPartEnd))
    }

    @Test
    fun `speech again within the block's pause, or a seam ahead, and the block is recognized whole, a blocked phrase tried again without`() {
        val two = FunSim(FunConfig(seamPauseMs = 0), tickCost = { _, _ -> 100 }, wholeCost = { 50 })
            .speech(3.0).silence(0.8).speech(1.0).silence(2.0).run()
        // the first part's end as a whole is its text only; the second part's end as ever, then the block whole
        assertEquals("tWPW", two.calls.joinToString("") { it.kind.toString() })
        assertEquals(0, two.kinds('W').last().from)
        assertEquals(listOf("整0-51|"), two.closed)
        assertEquals(0, two.timing!!.wholesAtPartEnd)

        val bad = "坏词"
        val blocked = FunBlocked { if (bad in it) Fix.Redecode(listOf(bad), it) else Fix.Clean(it) }
        val again = FunSim(FunConfig(seamPauseMs = 0), blocked = blocked, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply {
            say = { kind, _, _, banned -> if (kind != 'W') "嗯" else if (banned.isEmpty()) "有个坏词" else "有个怀此" }
        }.speech(1.0).silence(2.0).run()
        // the part's end whole had it: the block tries again without it, not once more with it first
        assertEquals(listOf(emptyList(), listOf(bad)), again.kinds('W').map { it.banned })
        assertEquals(listOf("有个怀此"), again.closed)
        assertEquals(0, again.timing!!.wholesAtPartEnd)
        // a word of the user's in it too, one it was not given: still the one second try, given the word
        val word = "游戈"
        val both = FunSim(blocked = blocked, tickCost = { _, _ -> 100 }, wholeCost = { 50 }, hotwords = { if (it.isEmpty()) emptyList() else listOf(word) })
            .apply { say = again.say }.speech(1.0).silence(2.0).run()
        assertEquals(listOf(emptyList(), listOf(bad)), both.kinds('W').map { it.banned })
        assertEquals(listOf(emptyList(), listOf(word)), both.kinds('W').map { it.hotwords })

        // with a seam ahead the part's end is a tick's: the block is decoded with the end before it
        val seamed = FunSim(FunConfig(), tickCost = { _, _ -> 50 }, wholeCost = { 50 }).speech(3.0).silence(2.0).speech(3.0).silence(2.0).run()
        assertEquals(1, seamed.kinds('P').size)
        assertEquals(1, seamed.kinds('S').size)
    }

    @Test
    fun `a part's end whole that reads as a word it was not given leaves the block to its own whole, given it`() {
        val word = "林牧哲"
        // a part too short for a tick: its end has no draft to take words from
        val sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }, hotwords = { if (it.isEmpty()) emptyList() else listOf(word) })
            .apply { say = { _, _, _, _ -> "林木哲" } }.speech(1.0).silence(2.0).run()
        assertEquals("WW", sim.calls.joinToString("") { it.kind.toString() })
        assertEquals(listOf(null, "林木哲"), sim.kinds('W').map { it.draft })
        assertEquals(listOf(emptyList(), listOf(word)), sim.kinds('W').map { it.hotwords })
        assertEquals(0, sim.timing!!.wholesAtPartEnd)
    }

    @Test
    fun `released after a part's end whole, or while it runs, the block takes it, as when the block ends before it`() {
        fun calls(sim: FunSim) = sim.calls.joinToString("") { it.kind.toString() }
        val after = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0).silence(0.8).run()
        assertEquals("tW", calls(after))
        assertEquals(listOf("整0-33|"), after.closed)
        assertEquals(1, after.timing!!.wholesAtPartEnd)

        val running = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 1000 }).speech(3.0).silence(0.8).run()
        assertEquals("tW", calls(running))
        assertTrue(running.kinds('W').single().done)
        assertTrue(running.kinds('W').single().at < running.releaseAt)
        assertEquals(listOf("整0-33|"), running.closed)

        // a slow phone: the block's pause runs out before the call does, and no second whole is started
        val slow = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 2000 }).speech(3.0).silence(4.0).run()
        assertEquals("tW", calls(slow))
        assertEquals(listOf("整0-33|"), slow.closed)
        assertEquals(1, slow.timing!!.wholesAtPartEnd)
    }

    @Test
    fun `on a hot phone a part's end whole has no draft and stands as the block's whole`() {
        val sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0).silence(2.0)
        sim.talk.heat(Tier.PART_BY_PART)
        sim.run()
        assertEquals("W", sim.calls.joinToString("") { it.kind.toString() })
        assertNull(sim.kinds('W').single().draft)
        assertEquals(listOf("整0-33|"), sim.closed)
    }

    @Test
    fun `a cancel while a part's end whole runs types nothing`() {
        lateinit var sim: FunSim
        sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { sim.talk.cancel().let { 100L } }).speech(3.0).silence(2.0)
        sim.run()
        assertEquals(1, sim.kinds('W').size)
        assertTrue(sim.closed.isEmpty())
        assertNull(sim.timing)
    }

    @Test
    fun `the release keeps the last block's whole pass that ends within the budget`() {
        val sim = FunSim(calibration = FunCalibration.State(0.0, 20.0, 333.0, 3), tickCost = { _, _ -> 50 }, wholeCost = { 1000 })
            .speech(3.0).silence(1.5).run()
        val w = sim.kinds('W').single()
        assertTrue(w.done)
        assertTrue(w.at < sim.releaseAt)
        assertEquals(listOf("整0-33|"), sim.closed)
        assertTrue(sim.timing!!.releaseMs < 1000)
    }

    @Test
    fun `on a hot phone the release keeps a whole pass only if it ends within the budget run slower`() {
        fun released(hot: Boolean): FunSim {
            lateinit var sim: FunSim
            sim = FunSim(FunSim.APART, calibration = FunCalibration.State(0.0, 20.0, 550.0, 3), tickCost = { _, _ -> 50 }, wholeCost = {
                if (!sim.released) {
                    sim.released = true
                    sim.talk.release()
                }
                (550 * it).toLong()
            }).speech(3.0).silence(1.5)
            if (hot) sim.talk.heat(Tier.PART_BY_PART)
            return sim.run()
        }
        assertTrue(released(hot = false).kinds('W').single().done)
        val hot = released(hot = true)
        assertFalse(hot.kinds('W').single().done)
        assertTrue(hot.closed.single().startsWith("片"))
    }

    @Test
    fun `an abort made as a call is picked is not lost, nor one made as it ends left for the next`() {
        lateinit var lost: FunSim
        lost = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0)
        lost.onPartEnd = {
            if (!lost.released) {
                lost.released = true
                lost.talk.release()
            }
        }
        lost.run()
        assertFalse(lost.kinds('t').single().done)
        assertEquals(0, lost.timing!!.ticks)
        assertTrue(lost.kinds('W').single().done)

        lateinit var stale: FunSim
        stale = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0)
        stale.say = { kind, from, n, _ ->
            if (kind == 't' && !stale.released) {
                stale.released = true
                stale.talk.release()
            }
            "$kind${stale.tenths(from)}-${stale.tenths(from + n)}"
        }
        stale.run()
        assertTrue(stale.kinds('t').single().done)
        assertTrue(stale.kinds('W').single().done)
        assertEquals(0, stale.aborts)
    }

    @Test
    fun `a second try cut short by a tick is tried again, not settled as the phrase taken out`() {
        lateinit var sim: FunSim
        sim = FunSim(
            calibration = FunCalibration.State(0.0, 20.0, 50.0, 3),
            blocked = { if ("坏" in it) Fix.Redecode(listOf("坏词"), it) else Fix.Clean(it) },
            tickCost = { s, _ -> (20 * s).toLong() },
            wholeCost = { if (sim.released || sim.kinds('W').isEmpty()) 50 else 3000 },
        ).speech(2.0).silence(1.5).speech(6.0)
        sim.say = { kind, from, _, banned -> if (kind != 'W' || from != 0) "嗯" else if (banned.isEmpty()) "有个坏词" else "有个怀此" }
        sim.run()
        val first = sim.kinds('W').filter { it.from == 0 }
        assertEquals(listOf(false, true, true, true), first.map { it.banned.isNotEmpty() })
        assertEquals(listOf(true, false, false, true), first.map { it.done })
        assertEquals("有个怀此", sim.closed.first())
        assertEquals(2, sim.timing!!.wholesAborted)
    }

    @Test
    fun `on a hot phone a part's end does not wait behind a whole block`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 5000 }).speech(3.0).silence(1.5).speech(3.0).silence(2.0)
        sim.talk.heat(Tier.PART_BY_PART)
        sim.run()
        val w = sim.kinds('W').first()
        val end = sim.kinds('P')[1]
        assertFalse(w.done)
        assertTrue(end.at < w.at + w.ms)
        assertTrue(end.done)
    }

    @Test
    fun `the release's budget is counted again before each block it chose`() {
        lateinit var sim: FunSim
        sim = FunSim(FunSim.APART,
            calibration = FunCalibration.State(0.0, 20.0, 150.0, 3),
            tickCost = { s, _ -> (20 * s).toLong() },
            wholeCost = { if (sim.released) 1500 else 10_000 },
        ).speech(3.0).silence(1.5).speech(6.0)
        sim.run()
        assertEquals(2, sim.closed.size)
        assertTrue(sim.closed[0].startsWith("整0-"))
        // the first took longer than said: the last no longer fits and takes its part's text, its end recognized again
        assertTrue(sim.closed[1], sim.closed[1].startsWith("片"))
        assertTrue(sim.timing!!.releaseMs < 1500 + 900)
        assertEquals(1, sim.timing!!.wholesDropped)
    }

    @Test
    fun `a long talk keeps only the audio not typed yet`() {
        val sim = FunSim(tickCost = { _, _ -> 50 }, wholeCost = { 50 })
        repeat(8) { sim.speech(6.0).silence(1.5) }
        sim.run()
        assertEquals(8, sim.closed.size)
        assertTrue(sim.closed[7], sim.closed[7].startsWith("整52"))
        assertTrue(sim.talk.bufferedSamples <= sim.config.sampleRate * 20)
    }

    private class Instant : FunRecognizer {
        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean) = FunResult(if (final) "片" else "听", 0, false)
        override fun partEnd() = Unit
        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>) = FunResult("整句", 0, false)
        override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>) =
            FunResult("整句", 0, false)
        override fun abort() = Unit
        override fun resetAbort() = Unit
    }

    private class Heard : FunTalk.Out {
        val closed = ArrayList<String>()
        var timing: FunTiming? = null
        override fun live(text: String) = Unit
        override fun closed(text: String, held: Boolean) {
            synchronized(this) { closed += text }
        }

        override fun notice(n: FunNotice) = Unit
        override fun timing(t: FunTiming) {
            timing = t
        }
    }

    @Test
    fun `the microphone's stop is told from the capture, not after the call running`() {
        val notices = ArrayList<FunNotice>()
        val out = object : FunTalk.Out {
            override fun live(text: String) = Unit
            override fun closed(text: String, held: Boolean) = Unit
            override fun notice(n: FunNotice) {
                notices += n
            }

            override fun timing(t: FunTiming) = Unit
        }
        val t = FunTalk(Instant(), System::currentTimeMillis, FunConfig(), FunCalibration.State.NONE, { Fix.Clean(it) }, VoiceQuiet(), out)
        // no work done: the recognizer thread busy all along
        repeat(70 * 16_000 / 512) { t.heard(FloatArray(512) { 0.1f }, 0.9f) }
        t.tell()
        assertEquals(listOf(FunNotice.BEHIND, FunNotice.STOPPED), notices)
        t.tell()
        assertEquals(2, notices.size)
    }

    @Test
    fun `work waits on the recognizer thread till there is work, and ends after the release`() {
        val out = Heard()
        val quiet = VoiceQuiet()
        val t = FunTalk(Instant(), System::currentTimeMillis, FunConfig(), FunCalibration.State.NONE, { Fix.Clean(it) }, quiet, out)
        var calls = 0
        val worker = Thread {
            while (t.work()) calls++
        }.apply { start() }
        // the capture thread's order: the quiet first
        repeat(47) {
            quiet.window(FloatArray(512), speech = true)
            t.heard(FloatArray(512), 0.9f)
        }
        repeat(63) {
            quiet.window(FloatArray(512))
            t.heard(FloatArray(512), 0.05f)
        }
        // the 2 s of quiet are real time on a phone: the part's end is taken before the release, else it races it
        val by = System.currentTimeMillis() + TimeUnit.SECONDS.toMillis(5)
        while (t.blocks.singleOrNull()?.parts?.singleOrNull()?.final != true && System.currentTimeMillis() < by) Thread.sleep(5)
        assertTrue("part end not taken in 5 s", t.blocks.singleOrNull()?.parts?.singleOrNull()?.final == true)
        t.release()
        worker.join(TimeUnit.SECONDS.toMillis(5))
        assertFalse(worker.isAlive)
        assertTrue(calls >= 1)
        assertEquals(listOf("整句"), out.closed)
        assertEquals(1, out.timing!!.wholesAtPartEnd)
    }

    @Test
    fun `a cancel before the release ends the wait`() {
        val out = Heard()
        val t = FunTalk(Instant(), System::currentTimeMillis, FunConfig(), FunCalibration.State.NONE, { Fix.Clean(it) }, VoiceQuiet(), out)
        var result: Boolean? = null
        val worker = Thread { result = t.work() }.apply { start() }
        t.cancel()
        worker.join(TimeUnit.SECONDS.toMillis(5))
        assertEquals(false, result)
        assertNull(out.timing)
    }

    @Test
    fun `the calibration comes back for the app to keep, as it was when nothing was learnt`() {
        val known = FunCalibration.State(25.0, 33.0, 25.0, 4)
        val t = FunTalk(Instant(), { 0L }, FunConfig(), known, { Fix.Clean(it) }, VoiceQuiet(), Heard())
        assertEquals(known, t.calibrationAfter)
        assertEquals(0, FunCalibration.State.NONE.samples)
    }

    @Test
    fun `the timing line has numbers and the tier, nothing said`() {
        val line = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { say = { _, _, _, _ -> "说的话" } }
            .speech(3.0).silence(2.0).run().timing!!.line()
        // contract: uat/scripts/12-voice.py greps `voice timing: engine=fun` and reads `tier=` and `blocks=N wholes=N`; rename on both sides
        assertTrue(line.startsWith("voice timing: engine=fun tier=stream "))
        assertTrue(line.contains(" ticks=1 ") && Regex(" blocks=\\d+ wholes=1 ").containsMatchIn(line))
        assertFalse(line.contains("说"))
    }

    @Test
    fun `speech whose first window grows the audio's array keeps its lead`() {
        // FunTalk's array holds 10 s (INITIAL_S): 312 windows fill it to just short, the 313th grows it
        val sim = FunSim(FunConfig(), tickCost = { _, _ -> 50 }, wholeCost = { 50 }).silence(9.984).speech(3.0).silence(2.0).run()
        assertEquals(312 * 512 - samples(FunConfig().leadMs), sim.kinds('W').first().from.toLong())
    }

    private fun samples(ms: Long) = ms * 16_000 / 1000
}

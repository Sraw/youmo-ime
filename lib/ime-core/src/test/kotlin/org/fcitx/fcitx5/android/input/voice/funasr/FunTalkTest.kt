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
        val sim = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0).silence(2.0).run()
        assertEquals("tPW", sim.calls.joinToString("") { it.kind.toString() })
        assertEquals(listOf("听0-20|", "片0-30|"), sim.lives)
        assertEquals(listOf("整0-30|"), sim.closed)
        // the whole block is checked against what showed of it
        assertEquals("片0-30|", sim.kinds('W').single().draft)
        val t = sim.timing!!
        assertEquals(listOf(1, 1, 1, 0, 0, 1), listOf(t.ticks, t.partEnds, t.wholes, t.wholesDropped, t.wholesAborted, t.blocks))
        assertEquals(0L, t.releaseMs)
        assertEquals(2000L, t.intervalMinMs)
    }

    @Test
    fun `part ends come first and in order, never dropped, and no tick runs while one waits`() {
        var slowEnd = true
        // kept as known, so the one slow part end is not learnt and does not stretch the ticks
        val sim = FunSim(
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
        val sim = FunSim(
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
        val sim = FunSim(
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

    @Test
    fun `a tick is aborted when its part ends, and the release aborts the one under way`() {
        val ended = FunSim(tickCost = { _, final -> if (final) 100 else 1500 }, wholeCost = { 50 }).speech(2.5).silence(2.0).run()
        assertFalse(ended.kinds('t').single().done)
        assertEquals(0, ended.timing!!.ticks)
        assertEquals(listOf("整0-24|"), ended.closed)

        val released = FunSim(tickCost = { _, _ -> 1500 }, wholeCost = { 50 }).speech(2.5).apply { releaseAt = 2304 }.run()
        assertEquals(1, released.aborts)
        // the last block whole within the budget: its part's end is not needed
        assertTrue(released.kinds('P').isEmpty())
        assertEquals(listOf("整0-23|"), released.closed)
        assertEquals(50L, released.timing!!.releaseMs)
    }

    @Test
    fun `far behind is told once past 30 s and the microphone stops past 60 s`() {
        val sim = FunSim(tickCost = { _, final -> if (final) 50_000 else 10 })
        repeat(12) { sim.speech(7.0).silence(0.7) }
        sim.run()
        assertEquals(listOf(FunNotice.BEHIND, FunNotice.STOPPED), sim.notices)
        val t = sim.timing!!
        assertTrue(t.audioMs in 70_000..80_000)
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
        assertEquals(listOf("整0-30|", ""), sim.closed)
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
        val sim = FunSim(calibration = stored, tickCost = { s, _ -> (40 * s).toLong() }, wholeCost = { (50 * it).toLong() })
            .speech(7.0).silence(2.0).run()
        assertEquals(2, sim.kinds('t').size)
        assertEquals(listOf(FunNotice.HOT), sim.notices)
        assertTrue(sim.timing!!.slowed)
        assertEquals(stored, sim.talk.calibrationAfter)
    }

    @Test
    fun `a first talk learns the phone's speed`() {
        val sim = FunSim().speech(7.0).silence(2.0).run()
        val learnt = sim.talk.calibrationAfter
        assertEquals(1, learnt.samples)
        assertEquals(FunSim.MAC_WHOLE_MS_PER_S, learnt.wholeMsPerS, 1.0)
        assertTrue(learnt.tickMsPerS > 20)
    }

    @Test
    fun `a blocked phrase is written another way, else recognized again without it, else taken out`() {
        val bad = "坏词"
        val blocked = FunBlocked { if (bad in it) Fix.Redecode(listOf(bad)) else Fix.Clean(it.replace("怀", "槐")) }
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
    fun `the room read as a short English phrase is not shown nor typed, nor nothing heard`() {
        val room = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { say = { _, _, _, _ -> "I'm sorry." } }
            .speech(3.0).silence(2.0).run()
        assertEquals(emptyList<String>(), room.closed)
        assertEquals(emptyList<String>(), room.lives)
        val nothing = FunSim().silence(1.0).run()
        assertEquals(emptyList<String>(), nothing.closed)
        assertEquals(0, nothing.timing!!.wholes)
        assertEquals(0, nothing.timing!!.blocks)
    }

    @Test
    fun `a cancel aborts the recognition and types nothing`() {
        lateinit var sim: FunSim
        sim = FunSim(tickCost = { _, _ -> sim.talk.cancel().let { 100L } }).speech(3.0).silence(2.0)
        sim.run()
        assertEquals(1, sim.aborts)
        assertTrue(sim.closed.isEmpty())
        assertNull(sim.timing)
        sim.talk.heard(FloatArray(512), 1f)
        assertFalse(sim.talk.work())
    }

    private class Instant : FunRecognizer {
        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean) = FunResult(if (final) "片" else "听", 0, false)
        override fun partEnd() = Unit
        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>) = FunResult("整句", 0, false)
        override fun abort() = Unit
    }

    private class Heard : FunTalk.Out {
        val closed = ArrayList<String>()
        var timing: FunTiming? = null
        override fun live(text: String) = Unit
        override fun closed(text: String) {
            synchronized(this) { closed += text }
        }

        override fun notice(n: FunNotice) = Unit
        override fun timing(t: FunTiming) {
            timing = t
        }
    }

    @Test
    fun `work waits on the recognizer thread till there is work, and ends after the release`() {
        val out = Heard()
        val t = FunTalk(Instant(), System::currentTimeMillis, FunConfig(), FunCalibration.State.NONE, { Fix.Clean(it) }, VoiceQuiet(), out)
        var calls = 0
        val worker = Thread {
            while (t.work()) calls++
        }.apply { start() }
        repeat(47) { t.heard(FloatArray(512), 0.9f) }
        repeat(63) { t.heard(FloatArray(512), 0.05f) }
        t.release()
        worker.join(TimeUnit.SECONDS.toMillis(5))
        assertFalse(worker.isAlive)
        assertTrue(calls >= 1)
        assertEquals(listOf("整句"), out.closed)
        assertEquals(1, out.timing!!.wholes)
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
        val line = FunSim(tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { say = { _, _, _, _ -> "说的话" } }
            .speech(3.0).silence(2.0).run().timing!!.line()
        assertTrue(line.startsWith("voice timing: engine=fun tier=stream "))
        assertTrue(line.contains(" ticks=1 ") && line.contains(" wholes=1 "))
        assertFalse(line.contains("说"))
    }
}

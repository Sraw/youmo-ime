/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What FunTalk tells the recognizer of each call's speed (the app's ADPF), and what it learns from a tick told so. */
class FunPaceTest {

    @Test
    fun `a tick is a draft of four tenths of its interval, everything else fast, each call told once`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { adpf = true }
            .speech(3.0).silence(2.0).run()
        assertEquals("tPW", sim.calls.joinToString("") { it.kind.toString() })
        assertEquals(listOf(FunPace.DRAFT to 800L, FunPace.FAST to 0L, FunPace.FAST to 0L), sim.calls.map { it.pace })
        val t = sim.timing!!
        assertEquals(listOf(1, 2, 0), listOf(t.adpfTicks, t.adpfFast, t.ticksLate))
        assertEquals(800L, t.tickTargetMs)
        assertEquals(100L, t.tickMaxMs)
        assertTrue(t.line().endsWith(" adpfTicks=1 adpfFast=2 tickTargetMs=800 ticksLate=0 tickMaxMs=100"))
    }

    @Test
    fun `on a phone too slow for two seconds the target is the tick at full speed, the interval stretched for it`() {
        val stored = FunCalibration.State(800.0, 100.0, 50.0, 3)
        val sim = FunSim(calibration = stored, tickCost = { s, _ -> (800 + 100 * s).toLong() }).apply { adpf = true }
            .speech(7.5).silence(2.0).run()
        val drafts = sim.kinds('t').map { it.pace!!.second }
        assertTrue(drafts.isNotEmpty())
        val t = sim.timing!!
        assertTrue(t.intervalMaxMs > 2000)
        assertTrue(drafts.max() > 0.4 * t.intervalMaxMs)
        assertEquals(0.45 * t.intervalMaxMs, drafts.max().toDouble(), 2.0)
        assertEquals(drafts.max(), t.tickTargetMs)
    }

    @Test
    fun `ticks at a target no wider than themselves are learnt as any, so the line does not creep up`() {
        val stored = FunCalibration.State(800.0, 100.0, 50.0, 3)
        var n = 0
        // a fifth either side of the kept line, by turns: its mean is the line
        val sim = FunSim(calibration = stored, tickCost = { s, final ->
            val line = stored.tickMs(s)
            (if (final) line else line * if (n++ % 2 == 0) 0.8 else 1.2).toLong()
        }).apply { adpf = true }.speech(7.5).silence(1.0).speech(7.5).silence(2.0).run()
        assertTrue(sim.timing!!.adpfTicks >= 4)
        assertTrue(sim.timing!!.intervalMaxMs > 2000)
        val after = sim.talk.calibrationAfter
        assertTrue("${after.tickMs(5.0)}", after.tickMs(5.0) <= stored.tickMs(5.0) * 1.01)
    }

    @Test
    fun `a tick after a part's end is given less, what that end took of the time`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 300 }, wholeCost = { 50 }).apply { adpf = true }
            .speech(3.0).silence(2.0).speech(3.0).silence(2.0).run()
        val drafts = sim.kinds('t').map { it.pace!!.second }
        assertEquals(800L, drafts.first())
        assertEquals(((0.4 - 300.0 / 30_000) * 2000).toLong(), drafts.last())
    }

    @Test
    fun `a hot phone's slow part ends make heat across the ticks within their targets between them`() {
        val stored = FunCalibration.State(0.0, 100.0, 100.0, 3)
        // twice the kept line; parts of one block, so a tick comes between each two part ends
        val sim = FunSim(FunSim.APART, stored, tickCost = { s, _ -> (200 * s).toLong() }, wholeCost = { (200 * it).toLong() })
            .apply { adpf = true }.speech(3.0).silence(0.8).speech(3.0).silence(0.8).speech(3.0).silence(2.0).run()
        val t = sim.timing!!
        assertTrue(t.adpfTicks >= 1)
        assertEquals(0, t.ticksLate)
        assertTrue(t.slowed)
        assertEquals(listOf(FunNotice.HOT), sim.notices)
    }

    @Test
    fun `the phone not told, nothing is counted as told but the longest tick`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).speech(3.0).silence(2.0).run()
        assertEquals(FunPace.DRAFT, sim.calls.first().pace!!.first)
        val t = sim.timing!!
        assertEquals(listOf(0, 0, 0), listOf(t.adpfTicks, t.adpfFast, t.ticksLate))
        assertEquals(listOf(0L, 100L), listOf(t.tickTargetMs, t.tickMaxMs))
    }

    @Test
    fun `a hot phone's calls are left as the system runs them`() {
        val sim = FunSim(FunSim.APART, tickCost = { _, _ -> 100 }, wholeCost = { 50 }).apply { adpf = true }
        sim.talk.heat(Tier.PART_BY_PART)
        sim.speech(3.0).silence(2.0).run()
        assertTrue(sim.calls.isNotEmpty())
        assertTrue(sim.calls.all { it.pace == (FunPace.NONE to 0L) })
        assertEquals(0, sim.timing!!.adpfTicks + sim.timing!!.adpfFast)
    }

    @Test
    fun `ticks slowed within their target are neither heat nor learnt, past it they are`() {
        val stored = FunCalibration.State(0.0, 20.0, 50.0, 3)
        // five times the kept line, within 800 ms up to 8 s; the part's end at the kept speed
        fun talk(adpf: Boolean, tick: Long? = null) = FunSim(
            calibration = stored,
            tickCost = { s, final -> if (final) (20 * s).toLong() else tick ?: (100 * s).toLong() },
            wholeCost = { (50 * it).toLong() },
        ).apply { this.adpf = adpf }.speech(7.0).silence(2.0).run()

        val told = talk(adpf = true)
        assertEquals(3, told.timing!!.adpfTicks)
        assertFalse(told.timing!!.slowed)
        assertTrue(told.notices.isEmpty())
        assertEquals(stored, told.talk.calibrationAfter)

        // as before ADPF: heat
        assertTrue(talk(adpf = false).timing!!.slowed)

        val late = talk(adpf = true, tick = 1000)
        assertEquals(2, late.timing!!.ticksLate)
        assertTrue(late.timing!!.slowed)
        assertEquals(listOf(FunNotice.HOT), late.notices)
    }
}

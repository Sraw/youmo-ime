/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class FunCalibrationTest {

    private val guess = FunCalibration.State.GUESS

    @Test
    fun `nothing known, the guess, then the guess's line scaled to one tick`() {
        val c = FunCalibration(FunCalibration.State.NONE)
        assertSame(guess, c.now)
        assertFalse(c.tick(2.0, 100, hot = false))
        assertEquals(100.0, c.now.tickMs(2.0), 0.01)
        assertEquals(guess.tickMsPerS / guess.tickMs0, c.now.tickMsPerS / c.now.tickMs0, 1e-9)
        // the whole block as much faster than the guess as the tick
        assertEquals(guess.wholeMsPerS * c.now.tickMs(5.0) / guess.tickMs(5.0), c.now.wholeMsPerS, 1e-9)
    }

    @Test
    fun `ticks spread over parts fit a line, whole blocks a cost a second`() {
        val c = FunCalibration(FunCalibration.State.NONE)
        listOf(1.0 to 55L, 2.0 to 90L, 4.0 to 157L, 6.0 to 218L, 8.0 to 289L).forEach { (s, ms) -> c.tick(s, ms, false) }
        assertEquals(33.09, c.now.tickMsPerS, 0.01)
        assertEquals(22.8, c.now.tickMs0, 0.1)
        c.whole(10.0, 250, false)
        assertEquals(25.0, c.now.wholeMsPerS, 1e-9)
        val after = c.after
        assertEquals(1, after.samples)
        assertEquals(c.now.tickMsPerS, after.tickMsPerS, 1e-9)
    }

    @Test
    fun `a line that would start below zero goes through it`() {
        val c = FunCalibration(FunCalibration.State.NONE)
        listOf(2.0 to 10L, 4.0 to 60L, 6.0 to 110L).forEach { (s, ms) -> c.tick(s, ms, false) }
        assertEquals(0.0, c.now.tickMs0, 0.0)
        assertEquals(920.0 / 56, c.now.tickMsPerS, 1e-9)
    }

    @Test
    fun `what was kept moves part of the way to this talk`() {
        val stored = FunCalibration.State(10.0, 30.0, 30.0, 4)
        val c = FunCalibration(stored)
        assertSame(stored, c.now)
        c.whole(10.0, 400, false)
        assertEquals(FunCalibration.State(10.0, 30.0, 33.0, 5), c.after)
    }

    @Test
    fun `hot samples are not learnt`() {
        val stored = FunCalibration.State(10.0, 30.0, 30.0, 4)
        val c = FunCalibration(stored)
        c.tick(4.0, 500, hot = true)
        c.whole(4.0, 500, hot = true)
        assertSame(stored, c.after)
    }

    @Test
    fun `slower than kept by half again is not learnt, and twice in a row is heat`() {
        val stored = FunCalibration.State(0.0, 10.0, 10.0, 2)
        val c = FunCalibration(stored)
        assertFalse(c.tick(2.0, 131, false))
        assertFalse(c.tick(2.0, 20, false))
        assertFalse(c.whole(2.0, 131, false))
        assertTrue(c.tick(2.0, 131, false))
        assertEquals(FunCalibration.State(0.0, 10.0, 10.0, 3), c.after)
        // with nothing kept, nothing is slow
        assertFalse(FunCalibration(FunCalibration.State.NONE).run { tick(2.0, 10_000, false); tick(2.0, 10_000, false) })
    }

    @Test
    fun `a tick told it may take longer is not learnt within that, nor breaks a slow streak, past it as any`() {
        val stored = FunCalibration.State(0.0, 10.0, 10.0, 2)
        val c = FunCalibration(stored)
        assertFalse(c.tick(2.0, 131, false))
        assertFalse(c.tick(2.0, 700, false, pacedMs = 800))
        assertTrue(c.whole(2.0, 131, false))
        assertSame(stored, c.after)
        assertTrue(c.tick(2.0, 900, false, pacedMs = 800))
        assertFalse(c.tick(2.0, 25, false, pacedMs = 800))
        assertSame(stored, c.after)
    }

    @Test
    fun `a target no wider than the line gave the clocks no room, the tick is learnt as any`() {
        val stored = FunCalibration.State(0.0, 100.0, 100.0, 2)
        assertNotEquals(stored, FunCalibration(stored).apply { tick(2.0, 190, false, pacedMs = 200) }.after)
        assertSame(stored, FunCalibration(stored).apply { tick(2.0, 190, false, pacedMs = 400) }.after)
    }

    @Test
    fun `a short part's tens of ms are not heat against a line through the origin`() {
        val c = FunCalibration(FunCalibration.State(0.0, 20.0, 50.0, 3))
        assertFalse(c.tick(0.4, 60, hot = false))
        assertFalse(c.tick(0.3, 55, hot = false))
        assertFalse(c.tick(4.0, 300, hot = false))
    }
}

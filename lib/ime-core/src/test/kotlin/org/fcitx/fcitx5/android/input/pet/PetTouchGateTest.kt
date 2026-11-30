/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetTouchGate.Act
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PetTouchGateTest {

    private fun gate() = PetTouchGate(slop = 24f, longPressMs = 400, doubleMs = 300)

    @Test
    fun aTapRunsAtOnceWithoutADoubleTapSet() {
        val g = gate()
        assertTrue(g.down(1000, 10f, 10f, lastKeyMs = 0, othersDown = false))
        assertEquals(Act.TAP, g.up(1100, 15f, 12f, double = false))
    }

    @Test
    fun withOneSetATapWaitsForASecond() {
        val g = gate()
        g.down(1000, 10f, 10f, 0, false)
        assertEquals(Act.WAIT, g.up(1080, 10f, 10f, double = true))
        assertEquals(Act.NONE, g.timeout(1200))
        g.down(1200, 10f, 10f, 0, false)
        assertEquals(Act.DOUBLE, g.up(1260, 10f, 10f, double = true))
        assertEquals(Act.NONE, g.timeout(2000))
        // no second: the tap at its time
        g.down(3000, 10f, 10f, 0, false)
        assertEquals(Act.WAIT, g.up(3050, 10f, 10f, double = true))
        assertEquals(Act.TAP, g.timeout(3350))
    }

    @Test
    fun movedPastTheSlopIsASwipeAnyWay() {
        val g = gate()
        g.down(1000, 10f, 10f, 0, false)
        g.move(10f, 50f)
        assertFalse(g.held(1500, lifts = true))
        assertEquals(Act.SWIPE, g.up(1600, 10f, 50f, double = false))
        g.down(2000, 10f, 10f, 0, false)
        assertEquals(Act.SWIPE, g.up(2100, -30f, 10f, double = false))
    }

    @Test
    fun heldStillItIsLiftedThenDropped() {
        val g = gate()
        g.down(1000, 10f, 10f, 0, false)
        assertFalse(g.held(1399, lifts = true))
        assertTrue(g.held(1400, lifts = true))
        assertTrue(g.lifted)
        g.move(300f, 300f)
        assertEquals(Act.DROP, g.up(2000, 300f, 300f, double = true))
    }

    // at a corner or the bar's end, where it is never dragged: a long press is no tap either
    @Test
    fun heldWhereItIsNeverLiftedItIsNothing() {
        val g = gate()
        g.down(1000, 10f, 10f, 0, false)
        assertFalse(g.held(1400, lifts = false))
        assertFalse(g.lifted)
        g.move(300f, 300f)
        assertEquals(Act.NONE, g.up(2000, 300f, 300f, double = false))
        g.down(3000, 10f, 10f, 0, false)
        assertEquals("the next touch counts again", Act.TAP, g.up(3100, 10f, 10f, double = false))
    }

    @Test
    fun typingThatBrushesThePetIsNothing() {
        val g = gate()
        assertFalse(g.down(1000, 10f, 10f, lastKeyMs = 750, othersDown = false))
        assertFalse(g.held(2000, lifts = true))
        assertEquals(Act.NONE, g.up(2100, 10f, 10f, double = false))
        assertFalse(g.down(3000, 10f, 10f, lastKeyMs = 0, othersDown = true))
        assertEquals(Act.NONE, g.up(3100, 10f, 10f, double = false))
        assertTrue(g.down(4000, 10f, 10f, lastKeyMs = 3700, othersDown = false))
        g.cancel()
        assertEquals(Act.NONE, g.up(4100, 10f, 10f, double = false))
    }
}

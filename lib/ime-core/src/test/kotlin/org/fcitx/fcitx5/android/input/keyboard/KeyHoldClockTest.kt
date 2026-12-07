/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock.Companion.LONG_PRESS
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock.Companion.NEVER
import org.fcitx.fcitx5.android.input.keyboard.KeyHoldClock.Companion.REPEAT
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class KeyHoldClockTest {

    @Test
    fun nothingArmedWakesNever() {
        val c = KeyHoldClock()
        c.down(1000, 300, longPress = false, repeat = false)
        assertEquals(NEVER, c.wakeAt)
        assertEquals(0, c.tick(5000))
    }

    @Test
    fun longPressFiresOnceAtItsDelay() {
        val c = KeyHoldClock()
        c.down(1000, 300, longPress = true, repeat = false)
        assertEquals(1300, c.wakeAt)
        assertEquals(0, c.tick(1299))
        assertEquals(LONG_PRESS, c.tick(1300))
        assertEquals(NEVER, c.wakeAt)
        assertEquals(0, c.tick(2000))
    }

    @Test
    fun repeatsEveryIntervalFromEachTick() {
        val c = KeyHoldClock()
        c.down(0, 300, longPress = false, repeat = true)
        assertFalse(c.repeatStarted)
        assertEquals(REPEAT, c.tick(300))
        assertTrue(c.repeatStarted)
        assertEquals(350, c.wakeAt)
        // a late platform timer: the next is due an interval after the tick, not after the time it was due
        assertEquals(REPEAT, c.tick(361))
        assertEquals(411, c.wakeAt)
    }

    @Test
    fun bothDueTogetherLongPressFirst() {
        val c = KeyHoldClock()
        c.down(0, 300, longPress = true, repeat = true)
        assertEquals(LONG_PRESS or REPEAT, c.tick(300))
        assertEquals(350, c.wakeAt)
    }

    @Test
    fun cancelsLeaveTheOtherAndStartedStays() {
        val c = KeyHoldClock()
        c.down(0, 300, longPress = true, repeat = true)
        c.tick(300)
        c.cancelRepeat()
        assertEquals(NEVER, c.wakeAt)
        assertTrue(c.repeatStarted)
        c.down(1000, 300, longPress = true, repeat = true)
        c.cancelLongPress()
        assertEquals(1300, c.wakeAt)
        assertEquals(REPEAT, c.tick(1300))
        c.stop()
        assertFalse(c.repeatStarted)
        assertEquals(NEVER, c.wakeAt)
    }

    // a second finger on the key: what it asks re-armed, the first repeat still counted (onMove and onUp read it)
    @Test
    fun aDownLeavesStartedAndWhatItDoesNotAsk() {
        val c = KeyHoldClock()
        c.down(0, 300, longPress = true, repeat = true)
        assertEquals(LONG_PRESS or REPEAT, c.tick(300))
        c.down(400, 300, longPress = true, repeat = true)
        assertTrue(c.repeatStarted)
        assertEquals(700, c.wakeAt)
        assertEquals(LONG_PRESS or REPEAT, c.tick(700))
        c.down(800, 300, longPress = true, repeat = false)
        assertEquals(750, c.wakeAt)
        c.down(900, 300, longPress = false, repeat = true)
        assertEquals(LONG_PRESS, c.tick(1100))
        assertTrue(c.repeatArmed)
        assertEquals(REPEAT, c.tick(1200))
        c.cancelRepeat()
        assertFalse(c.repeatArmed)
    }
}

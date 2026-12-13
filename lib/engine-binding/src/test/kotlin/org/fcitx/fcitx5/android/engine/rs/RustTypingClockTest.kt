/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Test

class RustTypingClockTest {
    @Test
    fun aPickGuardsForAMomentALetterCountsBeforeItsReport() {
        val clock = RustTypingClock()
        assertEquals(false to false, clock.read(0))
        clock.letter()
        assertEquals("a letter tapped, its report to come", true to true, clock.read(10))
        clock.typed(true, 20)
        clock.typed(false, 1000)
        assertEquals("picked: guarded, no stroke", true to false, clock.read(1699))
        assertEquals(false to false, clock.read(1700))
        clock.typed(true, 2000)
        clock.reset()
        assertEquals("another field", false to false, clock.read(2001))
    }
}

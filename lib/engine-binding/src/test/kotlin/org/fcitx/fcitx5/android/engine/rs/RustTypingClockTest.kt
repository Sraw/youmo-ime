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
        clock.letter(0)
        assertEquals("a letter tapped, its report to come", true to true, clock.read(10))
        assertEquals("never reported: only a while", false to false, clock.read(500))
        clock.letter(10)
        clock.typed(true, 20)
        clock.typed(false, 1000)
        assertEquals("picked: guarded, no stroke", true to false, clock.read(1699))
        assertEquals(false to false, clock.read(1700))
        clock.typed(true, 2000)
        clock.reset()
        assertEquals("another field", false to false, clock.read(2001))
    }

    @Test
    fun theKeysDrawStrokesAsRustSays() {
        val clock = RustTypingClock()
        val draws = { password: Boolean, im: String -> clock.draws(3000, true, password, false, false, im, true) }
        assertEquals("nothing typed", false, draws(false, "engine-pinyin"))
        clock.letter(2900)
        assertEquals("its letter's report to come", true, draws(false, "engine-pinyin"))
        clock.typed(true, 2950)
        assertEquals(true, draws(false, "engine-pinyin"))
        assertEquals("a password field", false, draws(true, "engine-pinyin"))
        assertEquals("an input method that does not filter", false, draws(false, "keyboard-us"))
    }
}

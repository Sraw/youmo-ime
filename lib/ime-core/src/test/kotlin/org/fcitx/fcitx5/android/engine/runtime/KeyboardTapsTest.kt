/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** A tap's place across its key, as the keyboard sends it. */
class KeyboardTapsTest {

    @Test
    fun aPlaceJustPastTheKeyIsItsEdgeNotTheNextCodesPlace() {
        assertEquals(Keyboard.tapKey(NineKeyLetters.G14.key('b'), 0f), Keyboard.tapKey(NineKeyLetters.G14.key('b'), -0.01f))
        assertEquals(Keyboard.tapKey(NineKeyLetters.G14.key('b'), 1f), Keyboard.tapKey(NineKeyLetters.G14.key('b'), 1.01f))
        assertTrue(Keyboard.tapKey(NineKeyLetters.G14.key('b'), 1.01f) < Keyboard.tapKey(NineKeyLetters.G14.key('c'), 0f))
        assertEquals(Keyboard.TAPS.first, Keyboard.tapKey(NineKeyLetters.G14.key('a'), 0f))
        assertEquals(Keyboard.TAPS.last, Keyboard.tapKey(NineKeyLetters.G14.key('z'), 1f))
    }

    @Test
    fun noPlaceAndNoCodeAreNoTap() {
        assertThrows(IllegalArgumentException::class.java) { Keyboard.tapKey(NineKeyLetters.G14.key('b'), Float.NaN) }
        assertThrows(IllegalArgumentException::class.java) { Keyboard.tapKey('b', 0.5f) }
    }
}

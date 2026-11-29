/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class VoiceOddsInputTest {

    // sample i of the stream is i: what an input holds says where it came from
    private fun stream(from: Int, n: Int) = FloatArray(n) { (from + it).toFloat() }

    @Test
    fun aWindowGoesWithTheSamplesJustBeforeIt() {
        val input = VoiceOddsInput(window = 8, context = 3)
        // the opening's first window: nothing before it, as silero's own wrapper starts from zeros
        assertArrayEquals(floatArrayOf(0f, 0f, 0f) + stream(0, 8), input.next(stream(0, 8)), 0f)
        assertArrayEquals(stream(5, 11), input.next(stream(8, 8)), 0f)
        assertArrayEquals(stream(13, 11), input.next(stream(16, 8)), 0f)
    }

    @Test
    fun aShortReadGetsNoOddsButIsTheNextOnesContext() {
        val input = VoiceOddsInput(window = 8, context = 3)
        input.next(stream(0, 8))
        assertNull(input.next(stream(8, 2)))
        // two short of the context: one sample from the window before, two from the short read
        assertArrayEquals(stream(7, 11), input.next(stream(10, 8)), 0f)
        assertNull(input.next(stream(18, 5)))
        assertArrayEquals(stream(20, 11), input.next(stream(23, 8)), 0f)
    }

    @Test
    fun v5sInputIsTheWindowAndSixtyFourBefore() {
        val input = VoiceOddsInput(window = 512)
        input.next(stream(0, 512))
        val second = input.next(stream(512, 512))!!
        assertEquals(576, second.size)
        assertEquals(448f, second[0])
        assertEquals(1023f, second.last())
    }

    @Test
    fun theContextIsV5sForTheRate() {
        assertEquals(64, VoiceOddsInput.contextFor(16_000))
        assertEquals(32, VoiceOddsInput.contextFor(8_000))
        assertThrows(IllegalArgumentException::class.java) { VoiceOddsInput.contextFor(44_100) }
    }
}

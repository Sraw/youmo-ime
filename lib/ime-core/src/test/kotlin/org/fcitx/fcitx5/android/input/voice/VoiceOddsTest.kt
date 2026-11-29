/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Test

class VoiceOddsTest {

    // sample i of the stream is i: what the scorer got says where it came from
    private fun stream(from: Int, n: Int) = FloatArray(n) { (from + it).toFloat() }

    private val scored = ArrayList<FloatArray>()
    private var odds = 0.9f
    private val voiceOdds = VoiceOdds(512, 16_000) { scored += it.copyOf(); odds }

    @Test
    fun theScorerGetsEachWholeWindowWithTheSixtyFourBeforeAShortReadToo() {
        voiceOdds.next(stream(0, 512))
        voiceOdds.next(stream(512, 100))
        voiceOdds.next(stream(612, 512))
        assertEquals(2, scored.size)
        assertArrayEquals(FloatArray(64) + stream(0, 512), scored[0], 0f)
        assertArrayEquals(stream(548, 576), scored[1], 0f)
    }

    @Test
    fun aShortReadKeepsTheLastOdds() {
        assertEquals(1f, voiceOdds.next(stream(0, 100)), 0f)
        odds = 0.2f
        assertEquals(0.2f, voiceOdds.next(stream(100, 512)), 0f)
        odds = 0.7f
        assertEquals(0.2f, voiceOdds.next(stream(612, 300)), 0f)
        assertEquals(1, scored.size)
    }

    @Test
    fun aFailedScoreMakesTheRestSpeechAndIsNotAskedAgain() {
        odds = 0.1f
        voiceOdds.next(stream(0, 512))
        odds = -1f
        assertEquals(1f, voiceOdds.next(stream(512, 512)), 0f)
        odds = 0.1f
        assertEquals(1f, voiceOdds.next(stream(1024, 512)), 0f)
        assertEquals(2, scored.size)
        assertEquals(0, voiceOdds.speech)
    }

    @Test
    fun withoutAScorerEveryReadIsSpeech() {
        val none = VoiceOdds(512, 16_000, null)
        assertEquals(1f, none.next(stream(0, 512)), 0f)
        assertEquals(1f, none.next(stream(512, 30)), 0f)
        assertEquals(0, none.speech)
    }

    @Test
    fun speechCountsTheWindowsAtTheThresholdOrMore() {
        for (p in floatArrayOf(0.29f, VoiceQuiet.THRESHOLD, 0.95f, 0.1f)) {
            odds = p
            voiceOdds.next(stream(0, 512))
        }
        voiceOdds.next(stream(0, 10))
        assertEquals(2, voiceOdds.speech)
    }
}

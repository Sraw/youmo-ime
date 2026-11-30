/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.sin

class VoiceReadTest {

    private val rate = 16_000
    private val window = 512

    // speech-like with a car's rumble under it, soft enough for the gain to lift it
    private val audio = FloatArray(rate) { (0.002 * sin(2 * PI * 40 * it / rate) + 0.001 * sin(2 * PI * 700 * it / rate)).toFloat() }

    // windows and short reads, as AudioRecord gives them
    private val reads = listOf(512, 7, 512, 300, 512, 1, 512)

    private class Seen {
        val speech = mutableListOf<FloatArray>()
        val odds = mutableListOf<FloatArray>()
        val oddsArrays = mutableListOf<FloatArray>()
        val samples = mutableListOf<FloatArray>()
    }

    private fun run(): Seen {
        val read = VoiceRead(rate, window, VoiceGain(rate))
        val seen = Seen()
        var at = 0
        for (n in reads) {
            val buffer = FloatArray(window).also { audio.copyInto(it, 0, at, at + n) }
            val before = buffer.copyOf()
            read.next(buffer, n, { seen.speech += it.copyOf(); null }, { seen.odds += it.copyOf(); seen.oddsArrays += it; 0.5f })
            assertArrayEquals("the read itself", before, buffer, 0f)
            seen.samples += read.samples
            at += n
        }
        return seen
    }

    private fun joined(parts: List<FloatArray>) = parts.fold(FloatArray(0)) { all, p -> all + p }

    @Test
    fun theRecognizerGetsTheGainedReadAsItIs() {
        val gain = VoiceGain(rate)
        var at = 0
        val want = reads.map { n -> audio.copyOfRange(at, at + n).also { gain.apply(it); at += n } }
        val got = run().samples
        assertEquals(want.size, got.size)
        want.zip(got).forEach { (w, g) -> assertArrayEquals(w, g, 0f) }
    }

    @Test
    @Uat("VO-77")
    fun bothDetectorsGetItHighPassedAsOneStream() {
        val seen = run()
        val gained = joined(seen.samples)
        val want = FloatArray(gained.size).also { VoiceHighPass(rate).filter(gained, it) }
        assertArrayEquals(want, joined(seen.speech), 0f)
        assertArrayEquals(want, joined(seen.odds), 0f)
        assertTrue("filtered, not the gained copy", (want zip gained).any { (a, b) -> a != b })
    }

    @Test
    fun aShortReadIsItsOwnSizeAWindowIsReused() {
        val odds = run().oddsArrays
        assertEquals(reads, odds.map { it.size })
        assertSame(odds[0], odds[2])
    }

    @Test
    fun aNonFiniteSampleIsSilenceForEveryone() {
        fun seen(read: FloatArray): List<FloatArray> {
            val r = VoiceRead(rate, window, VoiceGain(rate))
            var heard = FloatArray(0)
            r.next(read, window, { heard = it.copyOf(); null }, { 0f })
            return listOf(read, r.samples, heard)
        }
        val x = audio.copyOf(window)
        val got = seen(x.copyOf().also { it[100] = Float.NaN; it[200] = Float.NEGATIVE_INFINITY })
        // the read itself too, as VoiceQuiet's levels come from it
        assertTrue(got.all { a -> a.all { it.isFinite() } })
        seen(x.also { it[100] = 0f; it[200] = 0f }).zip(got).forEach { (want, g) -> assertArrayEquals(want, g, 0f) }
    }

    @Test
    fun whatTheDetectorsSaidIsKept() {
        val read = VoiceRead(rate, window, VoiceGain(rate))
        read.next(FloatArray(window), window, { true }, { 0.7f })
        assertEquals(true, read.speech)
        assertEquals(0.7f, read.odds)
        read.next(FloatArray(window), window, { null }, { 0.1f })
        assertNull(read.speech)
    }
}

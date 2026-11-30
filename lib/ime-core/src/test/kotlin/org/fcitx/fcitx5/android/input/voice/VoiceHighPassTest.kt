/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.math.PI
import kotlin.math.log10
import kotlin.math.sin
import kotlin.math.sqrt

class VoiceHighPassTest {

    private val rate = 16_000

    private fun tone(hz: Double, n: Int) = FloatArray(n) { (0.5 * sin(2 * PI * hz * it / rate)).toFloat() }

    private fun rms(x: FloatArray, from: Int) = sqrt((from until x.size).sumOf { x[it].toDouble() * x[it] } / (x.size - from))

    // steady state: the first second (the filter's transient) left out
    private fun gainDb(hz: Double): Double {
        val x = tone(hz, 3 * rate)
        val y = FloatArray(x.size)
        VoiceHighPass(rate).filter(x, y)
        return 20 * log10(rms(y, rate) / rms(x, rate))
    }

    @Test
    fun itIsScipysButterworthAt150Hz() {
        // contract: scipy 1.x's butter(2, 150, 'high', fs=16000, output='sos'), which quiet_golden.py and cut_golden.py run
        // to write quiet-golden.tsv and cut-golden.tsv; a change to either side means writing both goldens again
        val f = VoiceHighPass(rate)
        assertEquals(0.9592031496383375, f.b0, 1e-12)
        assertEquals(-1.918406299276675, f.b1, 1e-12)
        assertEquals(0.9592031496383375, f.b2, 1e-12)
        assertEquals(-1.9167412231576224, f.a1, 1e-12)
        assertEquals(0.9200713753957275, f.a2, 1e-12)
    }

    @Test
    @Uat("VO-77")
    fun aCarsRumbleGoesAndSpeechStays() = assertRows(
        "the cutoff, 150 Hz, at -3 dB" to { assertEquals(-3.01, gainDb(150.0), 0.1) },
        "a car cabin's rumble at 40 Hz down over 20 dB" to { gainDb(40.0).let { assertTrue("$it", it < -20) } },
        "its engine's hum at 80 Hz down over 9 dB" to { gainDb(80.0).let { assertTrue("$it", it < -9) } },
        "a low voice's 300 Hz, on the slope's foot, within 0.5 dB" to { assertEquals(0.0, gainDb(300.0), 0.5) },
        "speech's 500 Hz flat" to { assertEquals(0.0, gainDb(500.0), 0.1) },
        "speech's 1 kHz flat" to { assertEquals(0.0, gainDb(1000.0), 0.1) },
        "speech's 3 kHz flat" to { assertEquals(0.0, gainDb(3000.0), 0.1) },
        "7 kHz, near Nyquist, flat" to { assertEquals(0.0, gainDb(7000.0), 0.1) },
    )

    @Test
    fun readsOfAnySizeFilterAsOneStream() {
        val x = FloatArray(4000) { (sin(it * 0.37) + 0.3 * sin(it * 0.011)).toFloat() }
        val whole = FloatArray(x.size)
        VoiceHighPass(rate).filter(x, whole)
        val chunked = FloatArray(x.size)
        val f = VoiceHighPass(rate)
        // windows and short reads, as AudioRecord gives them
        val sizes = listOf(512, 7, 512, 1, 300)
        var at = 0
        var k = 0
        while (at < x.size) {
            val m = minOf(sizes[k++ % sizes.size], x.size - at)
            val out = FloatArray(m)
            f.filter(x.copyOfRange(at, at + m), out)
            out.copyInto(chunked, at)
            at += m
        }
        assertArrayEquals(whole, chunked, 0f)
    }

    @Test
    fun inPlaceAndAPrefixToo() {
        val x = tone(1000.0, 600)
        val y = FloatArray(512)
        VoiceHighPass(rate).filter(x, y, 512)
        val z = x.copyOf(512)
        VoiceHighPass(rate).filter(z, z)
        assertArrayEquals(y, z, 0f)
        assertThrows(IllegalArgumentException::class.java) { VoiceHighPass(rate).filter(x, y) }
        assertThrows(IllegalArgumentException::class.java) { VoiceHighPass(rate, 9000.0) }
    }

    @Test
    fun silenceStaysSilent() {
        val y = FloatArray(512) { 1f }
        VoiceHighPass(rate).filter(FloatArray(512), y)
        assertArrayEquals(FloatArray(512), y, 0f)
    }
}

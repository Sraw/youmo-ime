/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class SlowedRecognizerTest {

    // says what each call took, never sleeping
    private class Inner : FunRecognizer {
        var partEnds = 0
        var aborts = 0
        var resets = 0
        var tickMs = 20L
        var abortTakesMs = 0L
        override fun tick(audio: FloatArray, from: Int, n: Int, final: Boolean) = FunResult("t", tickMs, false)
        override fun partEnd() {
            partEnds++
        }

        override fun whole(audio: FloatArray, from: Int, n: Int, draft: String?, banned: List<String>, hotwords: List<String>) = FunResult("w", 200, true)
        override fun seam(audio: FloatArray, from: Int, n: Int, prefix: String, draft: String?, banned: List<String>, hotwords: List<String>) =
            FunResult("s", 300, false)

        override fun abort() {
            Thread.sleep(abortTakesMs)
            aborts++
        }

        override fun resetAbort() {
            resets++
        }
    }

    @Test
    fun `sleeps k − 1 times what the call took and says it took k times`() {
        val inner = Inner()
        val slowed = SlowedRecognizer(inner, 3.0)
        val start = System.nanoTime()
        val r = slowed.tick(FloatArray(0), 0, 0, false)!!
        assertTrue(System.nanoTime() - start >= 40_000_000)
        assertEquals(60L, r.ms)
        assertEquals("t", r.text)
        slowed.partEnd()
        assertEquals(1, inner.partEnds)
    }

    @Test
    fun `an abort cuts the sleep short and holds till reset`() {
        val inner = Inner()
        val slowed = SlowedRecognizer(inner, 101.0)
        Thread {
            Thread.sleep(50)
            slowed.abort()
        }.start()
        val start = System.nanoTime()
        assertNull(slowed.whole(FloatArray(0), 0, 0, null, emptyList(), emptyList()))
        assertTrue(System.nanoTime() - start < 10_000_000_000)
        assertEquals(1, inner.aborts)
        // the abort holds till reset, as the runtime's does
        assertNull(slowed.tick(FloatArray(0), 0, 0, false))
        slowed.resetAbort()
        assertEquals(1, inner.resets)
        // the same one runs again, a call that took no time not slept for
        inner.tickMs = 0
        assertNotNull(slowed.tick(FloatArray(0), 0, 0, false))
        val quick = SlowedRecognizer(inner, 1.0).whole(FloatArray(0), 0, 0, null, emptyList(), emptyList())!!
        assertEquals(200L, quick.ms)
        assertTrue(quick.hitCap)
    }

    // the caller woken goes straight on to the runtime's next step, which must find the inner one aborted
    @Test
    fun `a call cut short by an abort returns after the inner one is told`() {
        val inner = Inner().apply { abortTakesMs = 200 }
        val slowed = SlowedRecognizer(inner, 101.0)
        val aborter = Thread {
            Thread.sleep(50)
            slowed.abort()
        }
        aborter.start()
        assertNull(slowed.whole(FloatArray(0), 0, 0, null, emptyList(), emptyList()))
        assertEquals(1, inner.aborts)
        aborter.join()
    }
}

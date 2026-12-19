/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.handwriting

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class InkRecognizerTest {

    private val chars = "天地人"

    /** A net that records what it was run on and answers [answer] of the steps it was given. */
    private class Fake(val answer: (shape: LongArray) -> FloatArray) : InkNet {
        var shape = LongArray(0)
        var x = FloatArray(0)
        override fun run(x: FloatArray, shape: LongArray): FloatArray {
            this.x = x
            this.shape = shape
            return answer(shape)
        }
    }

    private val none = Fake { error("not run") }

    private fun recognizer(
        image: InkNet = none,
        path: InkNet = none,
        prior: FloatArray = FloatArray(chars.length),
    ) = InkRecognizer(image, path, chars, prior)

    private val stroke = listOf(floatArrayOf(0f, 0f, 30f, 0f, 30f, 30f), floatArrayOf(10f, 10f, 20f, 20f))

    @Test
    fun `one character is its image and path models weighed, and its frequency`() {
        // the image says 地, the path 人 louder: 0.7 x image + 0.3 x path
        val image = Fake { floatArrayOf(0f, 3f, 0f) }
        val path = Fake { floatArrayOf(0f, 0f, 4f) }
        val read = recognizer(image, path).character(stroke)
        assertEquals(listOf("地", "人", "天"), read.texts)
        assertArrayEquals(longArrayOf(1, 9, 64, 64), image.shape)
        assertEquals(3, path.shape.size)
        assertEquals(7L, path.shape[2])
        assertEquals(path.x.size.toLong(), path.shape[1] * 7)
        // log-probabilities: the scores of all three would sum to at most one each
        assertTrue(read.scores.all { it <= 0.0 })
        // a rare enough character falls behind: 0.2 x its log frequency
        val common = recognizer(image, path, prior = floatArrayOf(0f, -20f, 0f)).character(stroke, count = 2)
        assertEquals(listOf("人", "天"), common.texts)
    }

    @Test
    fun `a model answering the wrong size, or a frequency missing, is refused`() {
        assertThrows(IllegalArgumentException::class.java) { recognizer(prior = FloatArray(2)) }
        val short = Fake { floatArrayOf(0f, 1f) }
        assertThrows(IllegalArgumentException::class.java) { recognizer(short, short).character(stroke) }
        assertThrows(IllegalArgumentException::class.java) { InkReading(listOf("天"), DoubleArray(0)) }
        // not every character there is
        assertThrows(IllegalArgumentException::class.java) { recognizer().character(stroke, count = -1) }
    }

    @Test
    fun `a class is a code point, one beyond the BMP too, and a line break ending the list none`() {
        // 𠀀 (U+20000, Extension B) is two Chars and the line break one more: counted in Chars, five classes for three frequencies
        val image = Fake { floatArrayOf(0f, 3f, 0f) }
        val path = Fake { floatArrayOf(0f, 3f, 0f) }
        val read = InkRecognizer(image, path, "天\uD840\uDC00人\n", FloatArray(3)).character(stroke, count = 1)
        assertEquals(listOf("\uD840\uDC00"), read.texts)
        // a line break ending the list is no class: three classes for three frequencies
        assertEquals(listOf("地"), InkRecognizer(image, path, "天地人\r\n", FloatArray(3)).character(stroke, count = 1).texts)
    }

    @Test
    fun `what a model throws is thrown as it threw it`() {
        val broken = IllegalStateException("onnxruntime")
        val failing = Fake { throw broken }
        assertSame(broken, assertThrows(IllegalStateException::class.java) { recognizer(failing, Fake { floatArrayOf(0f, 0f, 0f) }).character(stroke) })
        assertThrows(IllegalArgumentException::class.java) { recognizer().character(emptyList()) }
    }
}

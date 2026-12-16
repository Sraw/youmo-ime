/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.handwriting

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class InkPadTest {

    private fun InkPad.stroke(time: Long, vararg xy: Float): InkPad.Read {
        down(xy[0], xy[1])
        for (i in 2 until xy.size step 2) move(xy[i], xy[i + 1])
        return up(time)!!
    }

    @Test
    fun `each stroke ended asks for the piece to be read, later reads numbered higher`() {
        val pad = InkPad()
        val first = pad.stroke(0, 0f, 0f, 10f, 0f)
        assertEquals(1, first.strokes.size)
        assertArrayEquals(floatArrayOf(0f, 0f, 10f, 0f), first.strokes[0], 0f)
        assertEquals(pad.piece, first.piece)
        val second = pad.stroke(100, 5f, -5f, 5f, 5f)
        assertEquals(2, second.strokes.size)
        assertEquals(first.piece, second.piece)
        assertTrue(second.id > first.id)
    }

    @Test
    fun `the pause that ends a piece is the user's to set`() {
        val pad = InkPad()
        pad.finishMillis = 300
        pad.stroke(1000, 0f, 0f, 1f, 1f)
        assertFalse(pad.finish(1299))
        assertTrue(pad.finish(1300))
        assertThrows(IllegalArgumentException::class.java) { pad.finishMillis = 0 }
    }

    @Test
    fun `backspace takes the last stroke back, the rest read again, none read as nothing`() {
        val pad = InkPad()
        pad.stroke(0, 0f, 0f, 1f, 1f)
        val two = pad.stroke(10, 2f, 2f, 3f, 3f)
        val one = pad.undo(20)!!
        assertEquals(1, one.strokes.size)
        assertEquals(two.piece, one.piece)
        assertTrue(one.id > two.id)
        assertTrue(pad.undo(30)!!.strokes.isEmpty())
        assertNull(pad.undo(40))
        // not while a stroke is drawn
        pad.down(0f, 0f)
        assertNull(pad.undo(50))
    }

    @Test
    fun `the pause after backspace counts from it, the stroke taken back written again in the same piece`() {
        val pad = InkPad()
        pad.stroke(1000, 0f, 0f, 1f, 1f)
        pad.stroke(1500, 2f, 2f, 3f, 3f)
        pad.undo(2000)
        // the pen up long enough since the stroke left went up, not yet since the backspace
        assertFalse(pad.finish(1500 + InkPad.FINISH_MILLIS))
        assertFalse(pad.finish(2000 + InkPad.FINISH_MILLIS - 1))
        assertTrue(pad.finish(2000 + InkPad.FINISH_MILLIS))
    }

    @Test
    fun `the finish is tried its pause after it was asked, the stroke's own time judging`() {
        val pad = InkPad().apply { finishMillis = 500 }
        assertNull(pad.tick(10_000))
        val stroke = pad.stroke(1_000, 0f, 0f, 10f, 0f)
        // asked a little after the lift, as the platform runs it
        pad.finishLater(1_020)
        assertEquals(1_520L, pad.wakeAt)
        assertNull(pad.tick(1_519))
        assertEquals(1, pad.finished.size)
        val ended = pad.tick(1_520)
        assertArrayEquals(stroke.strokes[0], ended!![0], 0f)
        assertTrue(pad.finished.isEmpty())
        assertEquals(InkPad.NEVER, pad.wakeAt)
    }

    @Test
    fun `a wait called off or come too soon after an undo ends nothing`() {
        val pad = InkPad().apply { finishMillis = 500 }
        pad.stroke(0, 0f, 0f, 10f, 0f)
        pad.finishLater(0)
        pad.finishOff()
        assertEquals(InkPad.NEVER, pad.wakeAt)
        pad.stroke(100, 0f, 5f, 10f, 5f)
        pad.finishLater(100)
        // the pause counts from the undo, the wait from before it
        pad.undo(400)
        assertNull(pad.tick(600))
        assertEquals(1, pad.finished.size)
        assertEquals(InkPad.NEVER, pad.wakeAt)
    }
}

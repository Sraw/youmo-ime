/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Action
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Out
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class GlideInputTouchTest {

    // keys 100 by 140: a b c on the left half, g past a gap of one key
    private val keys = listOf(
        'a' to intArrayOf(0, 0, 100, 140),
        'b' to intArrayOf(100, 0, 200, 140),
        'c' to intArrayOf(200, 0, 300, 140),
        'g' to intArrayOf(400, 0, 500, 140),
    )

    private class Pointer(val id: Int, val x: Float, val y: Float)

    private class Ev(
        override val action: Action,
        override val time: Long,
        private val pointers: List<Pointer>,
        override val index: Int = 0,
        // the older places first, each of every pointer in [pointers]' order
        private val history: List<List<Pointer>> = emptyList(),
    ) : GlideInputTouch.Event {
        override val historySize = history.size
        override fun id(i: Int) = pointers[i].id
        override fun x(i: Int) = pointers[i].x
        override fun y(i: Int) = pointers[i].y
        override fun historicalX(i: Int, h: Int) = history[h][i].x
        override fun historicalY(i: Int, h: Int) = history[h][i].y
        override fun indexOf(id: Int) = pointers.indexOfFirst { it.id == id }
    }

    private fun ev(action: Action, time: Long, x: Float, y: Float) = Ev(action, time, listOf(Pointer(0, x, y)))

    private class FakeInk : GlideInputTouch.Ink {
        val calls = mutableListOf<String>()
        override val loadable = true
        override fun down(x: Float, y: Float) {
            calls += "down $x,$y"
        }
        override fun move(x: Float, y: Float) {
            calls += "move $x,$y"
        }
        override fun up(time: Long) {
            calls += "up $time"
        }
        override fun cancel() {
            calls += "cancel"
        }
    }

    private inner class FakePort : GlideInputTouch.Port<IntArray> {
        override var enabled = true
        override var strokes = false
        override var writes = false
        override var ink: GlideInputTouch.Ink? = null
        override val longPressMillis = 300L
        override val strokeLift = 48f
        override var keyHolds = false
        val glides = mutableListOf<Pair<FloatArray, GlideLayout>>()
        val strokesDrawn = mutableListOf<FloatArray>()
        val taps = mutableListOf<Pair<Float, Float>>()
        val logged = mutableListOf<String>()

        override fun letters() = keys
        override fun place(key: IntArray, out: GlideInputTouch.Box) = out.set(key[0], key[1], key[2], key[3])
        override fun stroked(path: FloatArray) {
            strokesDrawn += path
        }
        override fun tapKey(x: Float, y: Float) {
            taps += x to y
        }
        override fun strokeKeys() = emptyList<IntArray>()
        override fun ownWays(x: Float, y: Float) = KeySwipe.Ways.None
        override fun writingArea(x: Float, y: Float) = y < 140f
        override fun glided(path: FloatArray, layout: GlideLayout) {
            glides += path to layout
        }
        override fun log(line: String) {
            logged += line
        }
    }

    private fun touch(port: FakePort, trace: StrokeTapTrace? = null) =
        GlideInputTouch(GlideGesture.DOWN, strokeStart = 24f, trace = trace, traced = "Test", port = port)

    @Test
    fun aGlideAcrossTheLettersCancelsTheKeysOnceAndGivesTheLayoutInKeyUnits() {
        val port = FakePort()
        val t = touch(port)
        assertEquals(Out.KEYS_KEPT, t.dispatch(ev(Action.DOWN, 0, 50f, 70f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.MOVE, 20, 60f, 70f)))
        assertEquals(Out.CANCEL_KEYS, t.dispatch(ev(Action.MOVE, 40, 150f, 70f)))
        assertTrue(t.trailDrawn)
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.MOVE, 60, 250f, 70f)))
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.UP, 80, 250f, 70f)))
        assertFalse(t.shown)
        val (path, layout) = port.glides.single()
        assertEquals(0.5f, path[0], 1e-5f)
        val unitY = 140f / GlideLayout.ROW_HEIGHT
        // the centres: x in key widths, y in rows
        assertEquals(listOf('a' to (0.5f to 70f / unitY), 'b' to (1.5f to 70f / unitY)), layout.keys.take(2))
        assertEquals('g' to (4.5f to 70f / unitY), layout.keys.last())
    }

    @Test
    fun aTouchAKeysSwipeHoldsNeverGlides() {
        val port = FakePort()
        val t = touch(port)
        assertEquals(Out.KEYS_KEPT, t.dispatch(ev(Action.DOWN, 0, 50f, 70f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.MOVE, 20, 50f, 110f)))
        // 滑选 reached on the way down: the move across that would start a glide is the key's
        port.keyHolds = true
        assertEquals(Out.KEYS, t.dispatch(ev(Action.MOVE, 40, 150f, 110f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.MOVE, 60, 250f, 110f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.UP, 80, 250f, 110f)))
        assertFalse(t.shown)
        assertTrue(port.glides.isEmpty())
    }

    @Test
    fun glideTypingOffADownIsTheKeysAlone() {
        val port = FakePort().apply { enabled = false }
        val t = touch(port)
        assertEquals(Out.KEYS, t.dispatch(ev(Action.DOWN, 0, 50f, 70f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.MOVE, 40, 250f, 70f)))
        assertEquals(Out.KEYS, t.dispatch(ev(Action.UP, 60, 250f, 70f)))
        assertTrue(port.glides.isEmpty())
    }

    @Test
    fun aStrokeIsReadAsDrawnDownInKeyWidthsAndAShortOneIsItsKeysTap() {
        val port = FakePort().apply { strokes = true }
        val t = touch(port)
        t.dispatch(ev(Action.DOWN, 0, 50f, 20f))
        assertEquals(Out.CANCEL_KEYS, t.dispatch(ev(Action.MOVE, 30, 50f, 60f)))
        // drawn at a stroke's pace, read at its lift
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.UP, 250, 50f, 120f)))
        val drawn = port.strokesDrawn.single()
        // 100 pixels down is a key width, not 100 / unitY rows
        assertEquals(1f, drawn[drawn.size - 1] - drawn[1], 1e-5f)
        assertTrue(port.glides.isEmpty())
        // lifted short of its 48 pixels: the key it came down on tapped, where it came down
        t.dispatch(ev(Action.DOWN, 300, 150f, 70f))
        assertEquals(Out.CANCEL_KEYS, t.dispatch(ev(Action.MOVE, 330, 180f, 70f)))
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.UP, 340, 190f, 70f)))
        assertEquals(listOf(150f to 70f), port.taps)
        assertEquals(1, port.strokesDrawn.size)
    }

    // a fast tap drifting toward the next key: quick and short, it waits; the next letter down in time makes it a tap
    @Test
    fun aQuickShortStrokeWaitsForWhatComesNext() {
        val port = FakePort().apply { strokes = true }
        val t = touch(port)
        fun quickStroke(at: Long) {
            t.dispatch(ev(Action.DOWN, at, 50f, 20f))
            t.dispatch(ev(Action.MOVE, at + 40, 50f, 60f))
            t.dispatch(ev(Action.UP, at + 90, 50f, 110f))
        }
        quickStroke(0)
        assertTrue(port.strokesDrawn.isEmpty())
        assertEquals(240L, t.wakeAt)
        // its touch tells: no timer while it is down, a tap at its lift, the held one's first
        assertEquals(Out.KEYS_KEPT, t.dispatch(ev(Action.DOWN, 130, 150f, 70f)))
        assertTrue(port.taps.isEmpty())
        assertEquals(KeyHoldClock.NEVER, t.wakeAt)
        t.dispatch(ev(Action.UP, 190, 150f, 70f))
        assertEquals(listOf(50f to 20f), port.taps)
        // nothing after it: sent at its wake, not before
        quickStroke(1000)
        t.wake(1239)
        assertTrue(port.strokesDrawn.isEmpty())
        t.wake(1240)
        assertEquals(1, port.strokesDrawn.size)
        // a down off the letters in time sends it first
        quickStroke(2000)
        t.dispatch(ev(Action.DOWN, 2120, 350f, 200f))
        assertEquals(2, port.strokesDrawn.size)
        t.dispatch(ev(Action.UP, 2180, 350f, 200f))
        // two thumbs: another finger down while the quick short one is still down makes it a tap, that finger the keys'
        t.dispatch(ev(Action.DOWN, 3000, 50f, 20f))
        t.dispatch(ev(Action.MOVE, 3040, 50f, 110f))
        val both = listOf(Pointer(0, 50f, 110f), Pointer(1, 150f, 70f))
        assertEquals(Out.KEYS, t.dispatch(Ev(Action.POINTER_DOWN, 3060, both, index = 1)))
        assertEquals(listOf(50f to 20f, 50f to 20f), port.taps)
        assertEquals(2, port.strokesDrawn.size)
    }

    // 笔画筛选 drawn at speed: the next stroke down on a letter soon after the last lift keeps it a stroke
    @Test
    fun quickShortStrokesOneAfterAnotherStayStrokes() {
        for (gap in listOf(60L, 100L, 120L, 140L)) {
            val port = FakePort().apply { strokes = true }
            val t = touch(port)
            var at = 0L
            repeat(3) {
                t.dispatch(ev(Action.DOWN, at, 50f, 20f))
                t.dispatch(ev(Action.MOVE, at + 40, 50f, 60f))
                t.dispatch(ev(Action.UP, at + 90, 50f, 110f))
                at += 90 + gap
            }
            t.wake(at + 1000)
            assertEquals("$gap ms apart", 3, port.strokesDrawn.size)
            assertTrue(port.taps.isEmpty())
            assertEquals(KeyHoldClock.NEVER, t.wakeAt)
        }
    }

    // dropped by a cancel or its field's end; from the split gap, with no key to tap, sent though a letter follows; the
    // other thumb off the letters lets the stroke go on
    @Test
    fun aHeldStrokeDroppedSentFromTheGapAndGoingOnPastAnotherFinger() {
        val port = FakePort().apply { strokes = true }
        val t = touch(port)
        fun quickStroke(at: Long, x: Float = 50f) {
            t.dispatch(ev(Action.DOWN, at, x, 20f))
            t.dispatch(ev(Action.MOVE, at + 40, x, 60f))
            t.dispatch(ev(Action.UP, at + 90, x, 110f))
        }
        quickStroke(0)
        t.dispatch(ev(Action.DOWN, 120, 150f, 70f))
        t.dispatch(ev(Action.CANCEL, 180, 150f, 70f))
        quickStroke(1000)
        t.forget()
        assertEquals(KeyHoldClock.NEVER, t.wakeAt)
        t.dispatch(ev(Action.DOWN, 1120, 150f, 70f))
        t.dispatch(ev(Action.UP, 1180, 150f, 70f))
        t.wake(5000)
        assertTrue(port.strokesDrawn.isEmpty())
        assertTrue(port.taps.isEmpty())
        quickStroke(2000, x = 350f)
        t.dispatch(ev(Action.DOWN, 2120, 450f, 70f))
        t.dispatch(ev(Action.UP, 2180, 450f, 70f))
        assertEquals(1, port.strokesDrawn.size)
        assertTrue(port.taps.isEmpty())
        t.dispatch(ev(Action.DOWN, 3000, 50f, 20f))
        t.dispatch(ev(Action.MOVE, 3040, 50f, 110f))
        val both = listOf(Pointer(0, 50f, 110f), Pointer(1, 350f, 200f))
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_DOWN, 3060, both, index = 1)))
        t.dispatch(Ev(Action.POINTER_UP, 3080, both, index = 0))
        assertEquals(2, port.strokesDrawn.size)
        assertTrue(port.taps.isEmpty())
    }

    @Test
    fun theSplitGapIsInTheGapAndAStrokeFromItIsKeptThoughNoKeyTakesIt() {
        val port = FakePort()
        val t = touch(port)
        assertTrue(t.inGap(350f, 70f))
        assertFalse(t.inGap(150f, 70f))
        assertFalse(t.inGap(350f, 200f))
        // glide typing: not from the gap
        assertEquals(Out.KEYS, t.dispatch(ev(Action.DOWN, 0, 350f, 70f)))
        t.dispatch(ev(Action.UP, 10, 350f, 70f))
        port.strokes = true
        assertEquals(Out.KEYS_KEPT, t.dispatch(ev(Action.DOWN, 100, 350f, 70f)))
    }

    @Test
    fun inkIsFedToItsPadFromTheDownAndLiftedOrCancelled() {
        val ink = FakeInk()
        val port = FakePort().apply {
            writes = true
            this.ink = ink
        }
        val t = touch(port)
        // the glide's from its down: no key pressed
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.DOWN, 0, 50f, 70f)))
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.MOVE, 20, 60f, 80f)))
        // drawn by its pad, not as a trail
        assertTrue(t.shown)
        assertFalse(t.trailDrawn)
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.UP, 40, 70f, 90f)))
        assertEquals(listOf("down 50.0,70.0", "move 60.0,80.0", "move 70.0,90.0", "up 40"), ink.calls)
        // ink is no path read
        assertTrue(port.glides.isEmpty())
        ink.calls.clear()
        t.dispatch(ev(Action.DOWN, 100, 50f, 70f))
        t.dispatch(ev(Action.CANCEL, 120, 60f, 80f))
        assertEquals(listOf("down 50.0,70.0", "cancel"), ink.calls)
        // off the letter area: the keys'
        ink.calls.clear()
        assertEquals(Out.KEYS, t.dispatch(ev(Action.DOWN, 200, 50f, 300f)))
        assertTrue(ink.calls.isEmpty())
    }

    @Test
    fun aKeyHeldWhileWritingAFingerOnTheLettersWritesTheHeldKeyCancelled() {
        val ink = FakeInk()
        val port = FakePort().apply {
            writes = true
            this.ink = ink
        }
        val t = touch(port)
        // a thumb on space, below the letters
        assertEquals(Out.KEYS, t.dispatch(ev(Action.DOWN, 0, 50f, 300f)))
        val second = Ev(Action.POINTER_DOWN, 20, listOf(Pointer(0, 50f, 300f), Pointer(1, 150f, 70f)), index = 1)
        assertEquals(Out.CANCEL_KEYS, t.dispatch(second))
        assertEquals(listOf("down 150.0,70.0"), ink.calls)
    }

    @Test
    fun aTracedTouchIsLoggedAtItsLiftAndABackspaceAfter() {
        val port = FakePort()
        val t = touch(port, StrokeTapTrace(density = 2f, touchSlop = 16f))
        t.dispatch(ev(Action.DOWN, 0, 50f, 70f))
        t.dispatch(ev(Action.UP, 30, 52f, 70f))
        val line = port.logged.single()
        assertTrue(line, line.startsWith("kb=Test ") && line.endsWith("res=L"))
        t.backspaced(130)
        assertEquals("bksp since=100", port.logged.last())
        // off every letter: no trace
        t.dispatch(ev(Action.DOWN, 200, 350f, 300f))
        t.dispatch(ev(Action.UP, 230, 350f, 300f))
        assertEquals(2, port.logged.size)
    }

    @Test
    fun aMovesHistoryIsInThePathBeforeItsPlaceInTheOrderItCame() {
        val port = FakePort()
        val t = touch(port)
        t.dispatch(ev(Action.DOWN, 0, 50f, 70f))
        val move = Ev(
            Action.MOVE, 40, listOf(Pointer(0, 150f, 70f)),
            history = listOf(listOf(Pointer(0, 60f, 70f)), listOf(Pointer(0, 100f, 70f))),
        )
        assertEquals(Out.CANCEL_KEYS, t.dispatch(move))
        t.dispatch(ev(Action.UP, 60, 250f, 70f))
        val path = port.glides.single().first
        // x in key widths
        assertEquals(listOf(0.5f, 0.6f, 1f, 1.5f, 2.5f), path.filterIndexed { i, _ -> i % 2 == 0 })
    }

    @Test
    fun theGlidingFingerLiftedFirstEndsTheGlideAndTheOtherIsSwallowedToItsLiftTracedAllTheSame() {
        val port = FakePort()
        val t = touch(port, StrokeTapTrace(density = 2f, touchSlop = 16f))
        t.dispatch(ev(Action.DOWN, 0, 50f, 70f))
        assertEquals(Out.CANCEL_KEYS, t.dispatch(ev(Action.MOVE, 40, 150f, 70f)))
        // a thumb down below the letters while it glides: the glide's
        val both = listOf(Pointer(0, 150f, 70f), Pointer(1, 50f, 300f))
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_DOWN, 50, both, index = 1)))
        // a move without the gliding finger in it keeps the glide
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.MOVE, 55, listOf(Pointer(1, 50f, 300f)))))
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_UP, 60, listOf(Pointer(0, 250f, 70f), Pointer(1, 50f, 300f)), index = 0)))
        assertEquals(listOf(0.5f, 1.5f, 2.5f), port.glides.single().first.filterIndexed { i, _ -> i % 2 == 0 })
        // the thumb is none of the keys' till it lifts, its lift the trace's
        assertEquals(Out.TAKEN, t.dispatch(Ev(Action.MOVE, 70, listOf(Pointer(1, 60f, 300f)))))
        assertTrue(port.logged.isEmpty())
        assertEquals(Out.TAKEN, t.dispatch(Ev(Action.UP, 80, listOf(Pointer(1, 60f, 300f)))))
        assertEquals(1, port.logged.size)
        // the next touch is its own
        assertEquals(Out.KEYS_KEPT, t.dispatch(ev(Action.DOWN, 200, 50f, 70f)))
    }

    @Test
    fun writingWithAThumbRestingTheWritingFingerLiftedEndsItsStrokeAndAFingerDownAgainWritesTheNext() {
        val ink = FakeInk()
        val port = FakePort().apply {
            writes = true
            this.ink = ink
        }
        val t = touch(port)
        assertEquals(Out.REDRAW, t.dispatch(ev(Action.DOWN, 0, 50f, 70f)))
        val thumb = Pointer(1, 50f, 300f)
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_DOWN, 10, listOf(Pointer(0, 50f, 70f), thumb), index = 1)))
        // the writing finger up first: its stroke ends where it lifted
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_UP, 20, listOf(Pointer(0, 60f, 80f), thumb), index = 0)))
        assertEquals(listOf("down 50.0,70.0", "move 60.0,80.0", "up 20"), ink.calls)
        ink.calls.clear()
        // a finger down off the letters: still swallowed, nothing written
        assertEquals(Out.TAKEN, t.dispatch(Ev(Action.POINTER_DOWN, 30, listOf(thumb, Pointer(2, 150f, 300f)), index = 1)))
        assertTrue(ink.calls.isEmpty())
        // one down on them: the next stroke, from there
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.POINTER_DOWN, 40, listOf(thumb, Pointer(3, 150f, 70f)), index = 1)))
        assertEquals(Out.REDRAW, t.dispatch(Ev(Action.MOVE, 50, listOf(thumb, Pointer(3, 160f, 80f)))))
        assertEquals(listOf("down 150.0,70.0", "move 160.0,80.0"), ink.calls)
    }
}

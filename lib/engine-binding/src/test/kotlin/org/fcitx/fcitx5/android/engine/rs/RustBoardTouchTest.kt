/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.input.keyboard.GlideGesture
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Action
import org.fcitx.fcitx5.android.input.keyboard.GlideInputTouch.Out
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keyboard.ScrollColumnTouch
import org.fcitx.fcitx5.android.input.keyboard.StrokeShape
import org.fcitx.fcitx5.android.input.keyboard.StrokeTapTrace
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import kotlin.random.Random

/** The doors of `board_touch_door.rs` beside Kotlin's classes, the oracle: the same touches do the same, in the same order. */
class RustBoardTouchTest {

    private class Finger(val id: Int, var x: Float, var y: Float, val dx: Float, val dy: Float)

    private class Event(
        override val action: Action,
        override val index: Int,
        override val time: Long,
        private val now: List<FloatArray>,
        private val past: List<List<FloatArray>> = emptyList(),
    ) : GlideInputTouch.Event {
        val pointers get() = now.size
        override val historySize get() = past.size
        override fun id(i: Int) = now[i][0].toInt()
        override fun x(i: Int) = now[i][1]
        override fun y(i: Int) = now[i][2]
        override fun historicalX(i: Int, h: Int) = past[h][i][1]
        override fun historicalY(i: Int, h: Int) = past[h][i][2]
        override fun indexOf(id: Int) = now.indexOfFirst { it[0].toInt() == id }
    }

    /** Ten letters a row, two rows; [inside] runs in what the touch does. */
    private class Board(val random: Random) : GlideInputTouch.Port<Int>, GlideInputTouch.Ink {
        val told = mutableListOf<String>()
        var inside: () -> Unit = {}
        private fun act(what: String) {
            told += what
            inside()
        }

        // drawn or written down, nothing typed
        private fun tell(what: String) {
            told += what
        }

        override val enabled = random.nextInt(4) > 0
        override val strokes = random.nextInt(3) == 0
        override val writes = random.nextInt(3) == 0
        override val ink get() = this
        override val loadable = true
        override val longPressMillis = 300L
        override val strokeLift = 60f
        // the crate's medium, a key's height (175) held to 64dp: the oracle's 60 px
        override val density = 60f / 64f
        val ways = KeySwipe.Ways(random.nextBoolean(), random.nextBoolean(), random.nextBoolean(), random.nextBoolean())
        override val keyHolds = random.nextInt(4) == 0
        // another keyboard's letters on the same keys
        var shift = 0
        override fun letters() = List(20) { 'a' + (it + shift) % 20 to it }
        override fun strokeKeys() = listOf(20)
        override fun place(key: Int, out: GlideInputTouch.Box) =
            out.set(key % 10 * 108 + if (key % 10 > 4) 200 else 0, key / 10 * 175, (key % 10 + 1) * 108 + if (key % 10 > 4) 200 else 0, (key / 10 + 1) * 175)
        override fun ownWays(x: Float, y: Float) = ways
        override fun writingArea(x: Float, y: Float) = y < 350
        override fun stroked(path: FloatArray) = act("stroked ${path.toList()} ${StrokeShape.classify(path)} ${RustBoardTouch.strokeOf(path)}")
        override fun tapKey(x: Float, y: Float) = act("tap $x $y")
        override fun glided(path: FloatArray, layout: GlideLayout) = act("glided ${path.toList()} ${layout.keys}")
        override fun log(line: String) = tell(line)
        override fun down(x: Float, y: Float) = tell("ink down $x $y")
        override fun move(x: Float, y: Float) = tell("ink move $x $y")
        override fun up(time: Long) = act("ink up $time")
        override fun cancel() = tell("ink cancel")
    }

    private class Driven(
        val dispatch: (Event) -> Out,
        val state: () -> String,
        val inGap: (Float, Float) -> Boolean,
        val wakeAt: () -> Long,
        val wake: (Long) -> Unit,
    )

    private fun kotlins(board: Board, trace: StrokeTapTrace?) = GlideInputTouch(GlideGesture.DOWN, 24f, trace, "kb", board).run {
        Driven(::dispatch, { "$shown $trailDrawn ${if (trailDrawn) points.take(count) else 0}" }, ::inGap, { wakeAt }, ::wake)
    }

    private fun rusts(board: Board, trace: StrokeTapTrace?) = RustBoardTouch(GlideGesture.DOWN, 24f, trace, "kb", board).run {
        Driven({ dispatch(it, it.pointers) }, {
            readPoints()
            "$shown $trailDrawn ${if (trailDrawn) points.take(count) else 0}"
        }, ::inGap, { wakeAt }, ::wake)
    }

    @Suppress("CyclomaticComplexMethod")
    private fun run(seed: Int, of: (Board, StrokeTapTrace?) -> Driven): List<String> {
        val random = Random(seed)
        val board = Board(random)
        val touch = of(board, StrokeTapTrace(1f, 20f).takeIf { seed % 2 == 0 })
        var now = 1000L
        val down = mutableListOf<Finger>()
        fun places() = down.map { floatArrayOf(it.id.toFloat(), it.x, it.y) }
        // a keyboard taken away by what its touch did: a cancel, inside
        board.inside = {
            if (seed % 3 == 0 && board.told.size % 7 == 0 && down.isNotEmpty()) {
                val was = board.inside
                board.inside = {}
                board.told += "inside ${touch.dispatch(Event(Action.CANCEL, 0, now, places()))}"
                board.inside = was
            }
        }
        repeat(80) {
            now += random.nextInt(0, 60)
            // the platform's timer for a stroke held after its lift
            if (random.nextInt(8) == 0) {
                board.told += "wake ${touch.wakeAt()}"
                touch.wake(now)
            }
            val roll = random.nextInt(16)
            val event = when {
                down.isEmpty() || roll == 0 && down.size < 3 -> {
                    val id = (0..3).first { n -> down.none { it.id == n } }
                    val way = if (random.nextInt(3) == 0) 1 else 40
                    down += Finger(id, random.nextInt(1280).toFloat(), random.nextInt(400).toFloat(), random.nextInt(-way, way + 1).toFloat(), random.nextInt(-way, way + 1).toFloat())
                    Event(if (down.size == 1) Action.DOWN else Action.POINTER_DOWN, down.size - 1, now, places())
                }
                roll < 3 -> {
                    val i = random.nextInt(down.size)
                    Event(if (down.size == 1) Action.UP else Action.POINTER_UP, i, now, places()).also { down.removeAt(i) }
                }
                roll == 3 && random.nextInt(3) == 0 -> Event(Action.CANCEL, 0, now, places()).also { down.clear() }
                roll == 4 && random.nextInt(3) == 0 -> Event(Action.OTHER, 0, now, places())
                else -> {
                    fun go() = down.forEach {
                        it.x += it.dx
                        it.y += it.dy
                    }
                    val past = List(random.nextInt(3)) {
                        go()
                        places()
                    }
                    go()
                    Event(Action.MOVE, 0, now, places(), past)
                }
            }
            board.told += "${event.action} ${touch.dispatch(event)} ${touch.state()} ${touch.inGap(event.x(0), event.y(0))}"
        }
        return board.told
    }

    // a quick short stroke on a held for the next touch, the keys changed meanwhile: the door tells another letter there,
    // so it goes as drawn, not as a tap of what is there now
    @Test
    fun `a held stroke whose key changed under it goes as drawn`() {
        for (changed in listOf(false, true)) {
            val board = generateSequence(0) { it + 1 }.map { Board(Random(it)) }
                .first { it.enabled && it.strokes && !it.writes && !it.keyHolds && it.ways == KeySwipe.Ways.None }
            val touch = rusts(board, null)
            fun at(action: Action, time: Long, id: Int, x: Float, y: Float) = touch.dispatch(Event(action, 0, time, listOf(floatArrayOf(id.toFloat(), x, y))))
            at(Action.DOWN, 1000, 0, 54f, 40f)
            at(Action.MOVE, 1040, 0, 54f, 130f)
            at(Action.UP, 1080, 0, 54f, 130f)
            at(Action.DOWN, 1100, 1, 270f, 87f)
            if (changed) board.shift = 1
            at(Action.UP, 1150, 1, 270f, 87f)
            assertEquals(board.told.toString(), changed, board.told.any { it.startsWith("stroked") })
            assertEquals(board.told.toString(), !changed, "tap 54.0 40.0" in board.told)
        }
    }

    @Test
    fun `random touches on a keyboard, one cancelled from inside what it does, go as Kotlin's`() {
        val told = (1..SEEDS).flatMap { seed ->
            val kotlin = run(seed, ::kotlins)
            assertEquals("seed $seed", kotlin.joinToString("\n"), run(seed, ::rusts).joinToString("\n"))
            kotlin
        }
        for (what in listOf("stroked", "tap", "glided", "ink up", "ink cancel", "inside", "MOVE CANCEL_KEYS")) assertTrue(what, told.any { it.startsWith(what) })
    }

    @Test
    fun `random touches on a scroll column go as Kotlin's`() {
        val random = Random(6)
        val due = (0 until 4000).count { seed ->
            val kotlin = ScrollColumnTouch<String>(16)
            val rust = RustScrollTouch<String>(16)
            var now = 0L
            var opened = false
            repeat(12) { step ->
                now += random.nextInt(0, 200)
                val at = random.nextInt(0, 24).toFloat()
                val scrolled = random.nextInt(12) / 11
                val items = if (random.nextInt(5) == 0) listOf("c", "b") else listOf("a", "b")
                val (a, b) = when (if (step == 0) 0 else random.nextInt(1, 9)) {
                    0 -> {
                        val item = random.nextInt(-1, 2)
                        val pressed = items.getOrNull(item)
                        kotlin.down(now, at, 0f, scrolled, item, pressed, 300) to rust.down(now, at, 0f, scrolled, item, pressed, 300)
                    }
                    1 -> kotlin.up() to rust.up()
                    2 -> kotlin.crowded(scrolled) to rust.crowded(scrolled)
                    3 -> kotlin.cancel() to rust.cancel()
                    4, 5 -> kotlin.moved(at, 0f, scrolled) to rust.moved(at, 0f, scrolled)
                    else -> {
                        val k = kotlin.wake(now, items::getOrNull)
                        val r = rust.wake(now, items::getOrNull)
                        if (k >= 0) {
                            opened = true
                            kotlin.menuOpened()
                            rust.menuOpened()
                        }
                        k to r
                    }
                }
                assertEquals("column $seed, step $step", listOf(a, kotlin.live, kotlin.wakeAt), listOf(b, rust.live, rust.wakeAt))
                assertEquals(ScrollColumnTouch.itemAt(at - 4, 7, 2), RustScrollTouch.itemAt(at - 4, 7, 2))
            }
            opened
        }
        assertTrue("$due menus", due > 100)
    }

    @Test
    fun aScrollColumnRestsOnTheNearestWholeItemThroughTheDoor() {
        // 56 px items, four of ten in view: stopped 34 px in, the next item comes to the top
        assertEquals(1, RustScrollTouch.restItem(34f, 56, 10, 4))
        assertEquals(0, RustScrollTouch.restItem(27f, 56, 10, 4))
        assertEquals(6, RustScrollTouch.restItem(900f, 56, 10, 4))
        TouchLibrary.answerInTests = { false }
        try {
            assertEquals(-1, RustScrollTouch.restItem(34f, 56, 10, 4))
        } finally {
            TouchLibrary.answerInTests = null
        }
    }

    // where the library did not load the column scrolls and clicks, and a second finger is still no tap: else two pick an item
    @Test
    fun aScrollColumnWithoutTheLibraryTakesASecondFingerAsNoTap() {
        TouchLibrary.answerInTests = { false }
        try {
            val rust = RustScrollTouch<String>(16)
            rust.down(0, 4f, 0f, 0, 0, "a", 300)
            assertTrue(rust.live)
            assertTrue(rust.crowded(0))
        } finally {
            TouchLibrary.answerInTests = null
        }
    }

    private companion object {
        const val SEEDS = 600
    }
}

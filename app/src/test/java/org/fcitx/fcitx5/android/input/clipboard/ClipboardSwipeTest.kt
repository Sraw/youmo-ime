/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

import android.app.Activity
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewGroup
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.rs.RustClipboardChunks
import org.fcitx.fcitx5.android.scene.engine.PanelLooks
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipboardSwipeTest {

    private fun grid(text: String, cut: Boolean = false): ClipboardChunksUi {
        val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
        val ui = ClipboardChunksUi(activity, TestThemes.PixelLight, PanelLooks.Clipboard(Argb(0xFFFFFFFF.toInt()), 8.0, false, Argb(0xFF000000.toInt())), text, cut, onCopy = {}) {}
        activity.setContentView(ui.root, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, HEIGHT))
        ui.show(RustClipboardChunks.chunks(text))
        idle(0)
        return ui
    }

    private fun idle(ms: Long) = shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(ms))

    private var downAt = 0L
    private var at = 0f to 0f

    private fun ClipboardChunksUi.finger(action: Int, x: Float, y: Float) {
        val now = SystemClock.uptimeMillis()
        if (action == MotionEvent.ACTION_DOWN) downAt = now
        val e = MotionEvent.obtain(downAt, now, action, x, y, 0)
        root.dispatchTouchEvent(e)
        e.recycle()
        at = x to y
    }

    private fun ClipboardChunksUi.moveTo(x: Float, y: Float, steps: Int = 6) {
        val (x0, y0) = at
        for (i in 1..steps) {
            idle(16)
            finger(MotionEvent.ACTION_MOVE, x0 + (x - x0) * i / steps, y0 + (y - y0) * i / steps)
        }
    }

    private fun ClipboardChunksUi.over(position: Int): Pair<Float, Float> =
        root.findViewHolderForAdapterPosition(position)!!.itemView.let { (it.left + it.right) / 2f to (it.top + it.bottom) / 2f }

    private fun ClipboardChunksUi.pickedTexts() = picked.map { it.text }

    // letters only: a digit would be a piece of its own
    private fun word(i: Int) = "w" + ('a' + i / 26) + ('a' + i % 26)

    private val long = (0 until 300).joinToString(" ", transform = ::word)

    // one frame at a time: the auto-scroll asks for the next as each runs, so an idle never returns
    private fun frames() = repeat(FRAMES) { shadowOf(Looper.getMainLooper()).runOneTask() }

    @Test
    fun heldAtTheBottomTheGridScrollsAndTheRangeFollows() = assertRows(
        "held in the bottom band" to { heldAt(HEIGHT - 4f) },
        "dragged out past the panel's bottom" to { heldAt(HEIGHT + 40f) },
    )

    private fun heldAt(fingerY: Float) {
        val ui = grid(long)
        val lastShown = (0 until ui.root.childCount).maxOf { ui.root.getChildAdapterPosition(ui.root.getChildAt(it)) }
        val (x, y) = ui.over(1)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        // lifted whatever fails, so no scroll frame is left posted for the next row
        try {
            ui.over(3).let { (tx, ty) -> ui.moveTo(tx, ty) }
            // one move: an idle while the grid scrolls never returns
            ui.moveTo(at.first, fingerY, steps = 1)
            frames()
            val offset = ui.root.computeVerticalScrollOffset()
            val size = ui.picked.size
            assertTrue("scrolled", offset > 0)
            assertEquals(word(1), ui.pickedTexts().first())
            assertTrue(ui.pickedTexts().toString(), size > lastShown)
            frames()
            assertTrue("scrolled on", ui.root.computeVerticalScrollOffset() > offset)
            assertTrue(ui.pickedTexts().toString(), ui.picked.size > size)
        } finally {
            ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        }
    }

    // not all on the screen again for each piece a sweep passes
    @Test
    fun aPieceSweptOverIsBoundWithoutTheOthers() {
        val ui = grid(long)
        assertTrue("${ui.root.childCount} shown", ui.root.childCount > 20)
        fun order(position: Int) = (ui.root.findViewHolderForAdapterPosition(position)!!.itemView as ViewGroup).let { (it.getChildAt(1) as TextView).text.toString().takeIf { _ -> it.getChildAt(1).isShown } }
        val (x, y) = ui.over(1)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        ui.over(2).let { (tx, ty) -> ui.moveTo(tx, ty) }
        idle(16)
        val before = ui.bound
        ui.over(3).let { (tx, ty) -> ui.moveTo(tx, ty) }
        ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        idle(16)
        val swept = ui.bound - before
        ui.show(RustClipboardChunks.chunks(long))
        idle(16)
        val all = ui.bound - before - swept
        // the piece, and the line the grid measures past the bottom
        assertTrue("$swept bound of $all", swept * 2 < all)
        assertEquals(listOf(null, "1", "2", "3", null), (0..4).map(::order))
        // the first let go: the others' numbers follow
        ui.root.findViewHolderForAdapterPosition(1)!!.itemView.performClick()
        idle(16)
        assertEquals(listOf(null, null, "1", "2", null), (0..4).map(::order))
        ui.resetButton.performClick()
        idle(16)
        assertEquals(List(5) { null }, (0..4).map(::order))
    }

    @Test
    fun aSecondFingerEndsTheSweep() {
        val ui = grid(long)
        val (x, y) = ui.over(0)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        ui.over(2).let { (tx, ty) -> ui.moveTo(tx, ty) }
        val props = Array(2) { MotionEvent.PointerProperties().apply { id = it; toolType = MotionEvent.TOOL_TYPE_FINGER } }
        val coords = arrayOf(
            MotionEvent.PointerCoords().apply { this.x = at.first; this.y = at.second },
            MotionEvent.PointerCoords().apply { this.x = x; this.y = HEIGHT - 20f },
        )
        val e = MotionEvent.obtain(downAt, SystemClock.uptimeMillis(), MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT),
            2, props, coords, 0, 0, 1f, 1f, 0, 0, 0, 0)
        ui.root.dispatchTouchEvent(e)
        e.recycle()
        ui.over(4).let { (tx, ty) -> ui.moveTo(tx, ty) }
        ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        assertEquals((0..2).map(::word), ui.pickedTexts())
    }

    @Test
    fun aSidewaysSweepAlongTheTopRowDoesNotScroll() {
        val ui = grid(long)
        val rowStart = (1 until ui.root.childCount).first { ui.over(it).first < ui.over(it - 1).first && ui.over(it).second > HEIGHT / 2 }
        ui.root.scrollBy(0, ui.root.findViewHolderForAdapterPosition(rowStart)!!.itemView.top - ui.root.paddingTop)
        idle(0)
        val offset = ui.root.computeVerticalScrollOffset()
        val (x, y) = ui.over(rowStart)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        ui.over(rowStart + 3).let { (tx, ty) -> ui.moveTo(tx, ty) }
        frames()
        ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        assertEquals(offset, ui.root.computeVerticalScrollOffset())
        assertEquals((rowStart..rowStart + 3).map(::word), ui.pickedTexts())
    }

    @Test
    fun thePiecesReplacedMidSweepEndIt() {
        val ui = grid(long)
        val (x, y) = ui.over(0)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        ui.over(2).let { (tx, ty) -> ui.moveTo(tx, ty) }
        assertEquals((0..2).map(::word), ui.pickedTexts())
        ui.show(RustClipboardChunks.chunks(long))
        idle(0)
        ui.over(4).let { (tx, ty) -> ui.moveTo(tx, ty) }
        ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        assertEquals((0..2).map(::word), ui.pickedTexts())
    }

    @Test
    fun aSweepFromTheCutNotePicksNothing() {
        val ui = grid("a b c", cut = true)
        val (x, y) = ui.over(3)
        ui.finger(MotionEvent.ACTION_DOWN, x, y)
        ui.moveTo(x - 60f, y)
        ui.moveTo(x + 60f, y)
        ui.finger(MotionEvent.ACTION_UP, at.first, at.second)
        assertEquals(emptyList<String>(), ui.pickedTexts())
    }

    private companion object {
        const val HEIGHT = 300
        const val FRAMES = 60
    }
}

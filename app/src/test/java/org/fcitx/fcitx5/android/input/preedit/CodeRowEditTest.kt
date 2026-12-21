/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.app.Activity
import android.graphics.Paint
import android.os.Looper
import android.os.SystemClock
import android.view.InputDevice
import android.view.MotionEvent
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.host.HostEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.util.concurrent.TimeUnit

/** A tap grows the code row till the cursor is at the end again; a finger held there moves it, a magnifier over it. */
@RunWith(RobolectricTestRunner::class)
// the legacy text layout of API 36 puts every place inside a word at its end
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class CodeRowEditTest {

    private val context = RuntimeEnvironment.getApplication()
    private val looper = shadowOf(Looper.getMainLooper())

    private fun row(): CodeRowUi = CodeRowUi(context, TestThemes.PixelDark) {}.also { row ->
        Robolectric.buildActivity(Activity::class.java).setup().get()
            .setContentView(FrameLayout(context).apply { addView(row.root, FrameLayout.LayoutParams(1000, 100)) })
    }

    private fun CodeRowUi.show(code: String, cursor: Int) {
        update(HostEvent.InputPanel(FormattedText(arrayOf(code), intArrayOf(0), cursor), FormattedText.Empty, FormattedText.Empty))
        looper.idle()
    }

    private var downAt = 0L

    // at the clock's time: the long press is a message timed from the press
    private fun CodeRowUi.touch(action: Int, x: Float) {
        val now = SystemClock.uptimeMillis()
        if (action == MotionEvent.ACTION_DOWN) downAt = now
        MotionEvent.obtain(downAt, now, action, x, 5f, 0).also {
            it.source = InputDevice.SOURCE_TOUCHSCREEN
            root.dispatchTouchEvent(it)
            it.recycle()
        }
    }

    @Test
    @Uat("PY-354")
    fun aTapGrowsTheRowWhichStaysSoTillTheCursorIsAtTheEnd() {
        val row = row()
        val grown = ArrayList<Boolean>()
        row.onEnlarged = { grown += it }
        row.onTap = { row.show("ni hao", it) }
        row.show("ni hao", 6)
        row.touch(MotionEvent.ACTION_DOWN, 1f)
        row.touch(MotionEvent.ACTION_UP, 1f)
        looper.idle()
        assertEquals(listOf(true), grown)
        row.show("ni hao", 3)
        row.show("nihao", 2)
        assertEquals(listOf(true), grown)
        row.show("ni hao", 6)
        assertEquals(listOf(true, false), grown)
    }

    @Test
    @Uat("PY-355")
    fun aFingerHeldMovesTheCursorStepByStepUnderAMagnifierGoneAsItLifts() {
        val row = row()
        val taps = ArrayList<Int>()
        var steps = 0
        var magnified: Pair<String, String>? = null
        var lifted = false
        row.onTap = {
            taps += it
            row.show("ni hao", it)
        }
        row.onStep = { steps++ }
        row.onMagnify = { _, before, after -> magnified = before to after }
        row.onMagnified = { lifted = true }
        row.show("ni hao", 6)
        row.touch(MotionEvent.ACTION_DOWN, 1f)
        looper.idleFor(1, TimeUnit.SECONDS)
        assertEquals(listOf(0), taps)
        assertEquals("" to "ni h", magnified)
        val text = (row.root.findViewById<ViewGroup>(R.id.code_row_text)).getChildAt(0) as TextView
        val end = text.layout.getPrimaryHorizontal(text.text.length) + text.totalPaddingLeft
        row.touch(MotionEvent.ACTION_MOVE, end + 5f)
        assertTrue("moved to the end: $taps", taps.size == 2 && taps.last() == 6)
        assertEquals(1, steps)
        assertEquals(" hao" to "", magnified)
        row.touch(MotionEvent.ACTION_UP, end + 5f)
        assertTrue(lifted)
    }

    // the host's answers to the last moves may come after the lift: grown as with a slow one, till the next key
    @Test
    fun movedToTheEndAndLiftedBeforeTheAnswersTheRowStaysGrown() {
        val row = row()
        val grown = ArrayList<Boolean>()
        row.onEnlarged = { grown += it }
        row.show("ni hao", 6)
        row.touch(MotionEvent.ACTION_DOWN, 1f)
        looper.idleFor(1, TimeUnit.SECONDS)
        row.show("ni hao", 0)
        val text = (row.root.findViewById<ViewGroup>(R.id.code_row_text)).getChildAt(0) as TextView
        val end = text.layout.getPrimaryHorizontal(text.text.length) + text.totalPaddingLeft + 5f
        val taps = ArrayList<Int>()
        row.onTap = { taps += it }
        row.touch(MotionEvent.ACTION_MOVE, text.layout.getPrimaryHorizontal(4) + text.totalPaddingLeft)
        row.touch(MotionEvent.ACTION_MOVE, end)
        row.touch(MotionEvent.ACTION_UP, end)
        assertEquals("$taps", 2, taps.size)
        taps.forEach { row.show("ni hao", it) }
        assertEquals("at the end", 6, taps.last())
        assertEquals(listOf(true), grown)
        row.show("ni haoa", 7)
        assertEquals(listOf(true, false), grown)
    }

    // the host drops the moves asked on the code before: waited for still, they would keep the row grown keys later
    @Test
    fun aKeyBeforeTheMovesAreAnsweredEndsThem() {
        val row = row()
        val grown = ArrayList<Boolean>()
        row.onEnlarged = { grown += it }
        row.show("ni hao", 6)
        row.touch(MotionEvent.ACTION_DOWN, 1f)
        looper.idleFor(1, TimeUnit.SECONDS)
        val text = (row.root.findViewById<ViewGroup>(R.id.code_row_text)).getChildAt(0) as TextView
        val end = text.layout.getPrimaryHorizontal(text.text.length) + text.totalPaddingLeft + 5f
        val taps = ArrayList<Int>()
        row.onTap = { taps += it }
        row.touch(MotionEvent.ACTION_MOVE, text.layout.getPrimaryHorizontal(4) + text.totalPaddingLeft)
        row.touch(MotionEvent.ACTION_MOVE, end)
        row.touch(MotionEvent.ACTION_UP, end)
        assertEquals("$taps", 2, taps.size)
        row.show("ni haoa", 7)
        row.show("ni haoab", 8)
        assertEquals(listOf(true, false), grown)
    }

    @Test
    fun theCursorIsAsHighAsTheTextItStandsIn() {
        val span = PreeditUi.CursorSpan(context, 0)
        for (size in listOf(16f, 40f)) {
            val paint = Paint().apply { textSize = size }
            span.getSize(paint, "|", 0, 1, null)
            val metrics = paint.fontMetricsInt
            assertEquals("$size px", metrics.ascent to metrics.bottom, span.getDrawable().bounds.let { it.top to it.bottom })
        }
    }
}

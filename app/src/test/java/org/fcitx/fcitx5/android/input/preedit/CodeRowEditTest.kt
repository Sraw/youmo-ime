/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

import android.app.Activity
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
import java.util.concurrent.TimeUnit

/** A tap grows the code row till the cursor is at the end again; a finger held there moves it, a magnifier over it. */
@RunWith(RobolectricTestRunner::class)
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
}

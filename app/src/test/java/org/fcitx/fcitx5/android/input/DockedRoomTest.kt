/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.app.Activity
import android.os.Looper
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import kotlin.math.roundToInt

/** The keys are recomputed only where the laid-out room moved by more than a dp, once a frame. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w851dp-h393dp-land-440dpi")
class DockedRoomTest {

    private val ctx get() = RuntimeEnvironment.getApplication()
    private fun dp(v: Double) = (v * ctx.resources.displayMetrics.density).roundToInt()

    // a view not attached runs nothing it posts
    private val activity = Robolectric.buildActivity(Activity::class.java).setup().get()
    private val view = FrameLayout(activity).also { activity.setContentView(FrameLayout(activity).apply { addView(it, FrameLayout.LayoutParams(100, 1)) }) }
    private val kept = View(activity).also { view.addView(it, FrameLayout.LayoutParams(1, 1)) }
    private var relayouts = 0
    private var docked = true

    private val room: DockedRoom = DockedRoom(view, kept, { docked }) {
        relayouts++
        room.take()
    }

    private fun laidOut(height: Int) {
        view.layoutParams.height = height
        view.measure(View.MeasureSpec.makeMeasureSpec(100, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY))
        view.layout(0, 0, 100, height)
    }

    private fun frame() = shadowOf(Looper.getMainLooper()).idle()

    @Test
    fun predictedUntilLaidOutThenTheRoomLaidOut() {
        assertNull(room.take())
        laidOut(dp(300.0))
        frame()
        // the first layout: computed in the prediction, so once again in the room laid out
        assertEquals(1, relayouts)
        assertEquals(dp(300.0), room.take())
        frame()
        assertEquals("worked out in it: no more", 1, relayouts)
    }

    @Test
    fun theHeightMeasuredIsTheRoomBeforeTheLayout() {
        // worked out in the measure, the first frame is the last: nothing posted after the layout
        val spec = View.MeasureSpec.makeMeasureSpec(dp(300.0), View.MeasureSpec.EXACTLY)
        assertTrue(room.roomChangedBy(spec))
        assertEquals(dp(300.0), room.take())
        assertFalse("taken: the same height measured again is no news", room.roomChangedBy(spec))
        laidOut(dp(300.0))
        frame()
        assertEquals(0, relayouts)
        assertFalse("not exact: no height to take", room.roomChangedBy(View.MeasureSpec.makeMeasureSpec(dp(200.0), View.MeasureSpec.AT_MOST)))
    }

    // a measure not exact (the window's height not settled) is no height to keep: the one laid out stands
    @Test
    fun aMeasureNotExactForgetsTheHeightMeasuredBefore() {
        laidOut(dp(300.0))
        frame()
        room.take()
        assertTrue(room.roomChangedBy(View.MeasureSpec.makeMeasureSpec(dp(250.0), View.MeasureSpec.EXACTLY)))
        assertFalse(room.roomChangedBy(View.MeasureSpec.makeMeasureSpec(dp(200.0), View.MeasureSpec.AT_MOST)))
        assertEquals("the height laid out, not the one measured before", dp(300.0), room.take())
    }

    @Test
    fun aDpOrLessIsNoNewRoom() {
        laidOut(dp(300.0))
        frame()
        room.take()
        relayouts = 0
        laidOut(dp(300.0) + 2) // 2 px, under a dp
        frame()
        assertEquals(0, relayouts)
        laidOut(dp(300.0) - dp(48.0))
        frame()
        assertEquals("the bar's insets came: worked out again", 1, relayouts)
    }

    @Test
    fun aLayoutAndTheInsetsInOneFrameAreOneRelayout() {
        laidOut(dp(300.0))
        frame()
        room.take()
        relayouts = 0
        (kept.layoutParams as ViewGroup.MarginLayoutParams).bottomMargin = dp(48.0)
        room.check()
        laidOut(dp(200.0))
        frame()
        assertEquals(1, relayouts)
    }

    // the input view replaced between the post and its frame: nothing of it laid out again
    @Test
    fun aViewDetachedBeforeTheFrameIsNotLaidOutAgain() {
        laidOut(dp(300.0))
        frame()
        room.take()
        relayouts = 0
        laidOut(dp(200.0))
        (view.parent as ViewGroup).removeView(view)
        frame()
        assertEquals(0, relayouts)
    }

    @Test
    fun floatingHasNoRoom() {
        docked = false
        assertFalse("measured: nothing to work out", room.roomChangedBy(View.MeasureSpec.makeMeasureSpec(dp(300.0), View.MeasureSpec.EXACTLY)))
        laidOut(dp(300.0))
        frame()
        assertEquals(0, relayouts)
    }

    // Android 14 and older: floating, the window is told of none
    @Test
    @Uat("ST-39")
    fun floatingItSaysNothingOfTheBar() {
        KeyboardArea.forgetDisplay()
        room.barTold(dp(48.0))
        docked = false
        room.barTold(0)
        assertEquals(dp(48.0), KeyboardArea.navUnder(activity, null))
        KeyboardArea.forgetDisplay()
    }
}

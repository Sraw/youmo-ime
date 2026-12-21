/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.app.Activity
import android.os.Looper
import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ScrollView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.theme.TestThemes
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
import java.time.Duration

/** The nine keys' side column comes to rest on a whole item, as its place is kept: by item, not by pixels. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class)
class ScrollColumnRestTest {

    private val column = ScrollColumn(
        RuntimeEnvironment.getApplication(), TestThemes.PixelLight, vertical = true, show = 4,
        labels = { (1..10).map { ScrollColumn.Label("$it") } }, pick = {},
    ).apply { refresh(ScrollRefresh(anew = true, typing = false, sameItems = false, closesMenu = true)) }

    private val view = column.view as ScrollView

    // in a window: what it posts runs (an unattached view's posts wait for an attach)
    init {
        Robolectric.buildActivity(Activity::class.java).setup().get().let {
            it.setContentView(FrameLayout(it).apply { addView(view, FrameLayout.LayoutParams(WIDTH, HEIGHT)) })
        }
    }

    private fun lay(height: Int) {
        view.layoutParams = FrameLayout.LayoutParams(WIDTH, height)
        repeat(3) { shadowOf(Looper.getMainLooper()).idle() }
    }

    private val item: Int get() = ((view.getChildAt(0) as ViewGroup).getChildAt(0)).height

    // past the settling pause, then the smooth scroll's frames run out
    private fun rest() {
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(200))
        repeat(3) {
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(400))
            view.computeScroll()
        }
    }

    private fun touch(action: Int) {
        val now = SystemClock.uptimeMillis()
        MotionEvent.obtain(now, now, action, WIDTH / 2f, 10f, 0).also {
            view.dispatchTouchEvent(it)
            it.recycle()
        }
    }

    @Test
    @Uat("T9-102")
    fun stoppedBetweenTwoItemsItComesToRestOnTheNearest() {
        lay(HEIGHT)
        // the user's screenshot: 0.6 of an item past the first
        view.scrollTo(0, item * 6 / 10)
        rest()
        assertEquals(item, view.scrollY)
        view.scrollTo(0, item * 2 + item / 3)
        rest()
        assertEquals(item * 2, view.scrollY)
    }

    @Test
    fun heldStillItStaysTillTheFingerLifts() {
        lay(HEIGHT)
        touch(MotionEvent.ACTION_DOWN)
        view.scrollTo(0, item / 2 + 2)
        rest()
        assertEquals(item / 2 + 2, view.scrollY)
        touch(MotionEvent.ACTION_UP)
        rest()
        assertEquals(item, view.scrollY)
    }

    @Test
    fun aNewHeightKeepsTheSameItemAtTheTop() {
        lay(HEIGHT)
        view.scrollTo(0, item * 3)
        rest()
        lay(HEIGHT * 3 / 4)
        rest()
        assertEquals(item * 3, view.scrollY)
    }

    // scrolled past the top, an item still lies in the padding there: not drawn, not to be picked
    @Test
    fun aTouchInThePaddingIsOnTheNearestItemInSight() {
        lay(HEIGHT)
        view.scrollTo(0, item * 2)
        val top = view.paddingTop
        val bottom = view.height - view.paddingBottom
        assertTrue("a padding to touch", top > 0)
        fun picked(y: Float) = column.itemAt(WIDTH / 2f, y + column.intoSight(WIDTH / 2f, y).second)
        assertEquals(2, picked(0f))
        assertEquals(2, picked(top + 1f))
        assertEquals(column.itemAt(WIDTH / 2f, bottom - 1f), picked(view.height - 1f))
    }

    private companion object {
        const val WIDTH = 120
        const val HEIGHT = 480
    }
}

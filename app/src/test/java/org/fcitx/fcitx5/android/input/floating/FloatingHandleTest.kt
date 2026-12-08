/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.floating

import android.app.Activity
import android.os.Looper
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.rs.RustHandoffTouch
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import java.util.concurrent.TimeUnit

@RunWith(RobolectricTestRunner::class)
class FloatingHandleTest {

    private val detached = ArrayList<Pair<Float, Float>>()
    private val touches = ArrayList<RustHandoffTouch?>()
    private val activities = ArrayList<ActivityController<Activity>>()

    @After
    fun destroy() = activities.forEach { it.pause().stop().destroy() }

    // attached: its long press is posted to the view
    private fun docked(side: FloatingHandleSide = FloatingHandleSide.Bottom) = FloatingHandle(
        PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, side,
        FloatingHandle.Mode.Docked { x, y, touch ->
            detached += x to y
            touches += touch
        },
    ).also {
        Robolectric.buildActivity(Activity::class.java).setup().also(activities::add).get()
            .setContentView(it, ViewGroup.LayoutParams(1000, 24))
        it.layout(0, 0, 1000, 24)
    }

    private fun waitLongPress() =
        shadowOf(Looper.getMainLooper()).idleFor(ViewConfiguration.getLongPressTimeout() + 50L, TimeUnit.MILLISECONDS)

    private fun touch(handle: FloatingHandle, action: Int, x: Float, y: Float = 12f) =
        handle.onTouchEvent(MotionEvent.obtain(7, 7, action, x, y, 0))

    private fun floatingDrops(end: Int): List<Boolean> {
        val drops = ArrayList<Boolean>()
        val handle = FloatingHandle(PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, FloatingHandleSide.entries.first(), FloatingHandle.Mode.Floating({ _, _ -> }, { drops += it }, {}, NoResize))
        handle.onTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 0f, 0f, 0))
        handle.onTouchEvent(MotionEvent.obtain(0, 1, MotionEvent.ACTION_MOVE, 100f, 0f, 0))
        handle.onTouchEvent(MotionEvent.obtain(0, 2, end, 100f, 0f, 0))
        handle.onTouchEvent(MotionEvent.obtain(0, 3, MotionEvent.ACTION_UP, 100f, 0f, 0))
        return drops
    }

    // only a lift drops the keyboard where it is; a cancel or a second finger ends the drag not lifted
    @Test
    fun aDragEndsLiftedOnlyOnAnUp() = assertRows(
        "a finger lifted drops it where it is" to { assertEquals(listOf(true), floatingDrops(MotionEvent.ACTION_UP)) },
        "a cancel ends the drag as not lifted" to { assertEquals(listOf(false), floatingDrops(MotionEvent.ACTION_CANCEL)) },
        "a second finger ends the drag as not lifted" to {
            assertEquals(listOf(false), floatingDrops(MotionEvent.ACTION_POINTER_DOWN))
        },
    )

    @Test
    fun dockedItsGripHeldLetsTheKeyboardGoAtTheFingerAndItsRightEndIsEmpty() {
        val handle = docked()
        assertEquals("the grip alone, no dock button", 1, handle.childCount)
        touch(handle, MotionEvent.ACTION_DOWN, 500f)
        touch(handle, MotionEvent.ACTION_MOVE, 503f)
        waitLongPress()
        assertEquals(listOf(503f to 12f), detached)
        assertEquals(listOf(0), touches.map { it!!.pointerId })
        waitLongPress()
        assertEquals(1, detached.size)
    }

    // which slide or end lets go is GripPress's (GripPressTest); each row its own handle, no state between rows
    private fun noHoldAfter(vararg steps: Pair<Int, Float>) {
        detached.clear()
        val handle = docked()
        steps.forEach { (action, x) -> touch(handle, action, x) }
        waitLongPress()
        assertEquals(emptyList<Pair<Float, Float>>(), detached)
    }

    @Test
    fun dockedNoDetachWithoutAStillPressOnTheGrip() = assertRows(
        "the strip's end, nothing to hold" to { noHoldAfter(MotionEvent.ACTION_DOWN to 990f) },
        "a tap on the grip" to { noHoldAfter(MotionEvent.ACTION_DOWN to 500f, MotionEvent.ACTION_UP to 500f) },
        "a slide off the grip" to { noHoldAfter(MotionEvent.ACTION_DOWN to 500f, MotionEvent.ACTION_MOVE to 700f) },
    )

    @Test
    fun oneFingerAtATimeOnTheFloatingStrip() {
        val log = ArrayList<String>()
        val resize = object : FloatingHandle.Resizing {
            override fun start() { log += "resize" }
            override fun move(dx: Float, dy: Float) { log += "resize move" }
            override fun end() { log += "resize end" }
            override fun step(bigger: Boolean) = false
        }
        val handle = FloatingHandle(
            PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, FloatingHandleSide.Bottom,
            FloatingHandle.Mode.Floating({ _, _ -> log += "drag" }, { log += "drop" }, { log += "dock" }, resize),
        )
        Robolectric.buildActivity(Activity::class.java).setup().also(activities::add).get()
            .setContentView(handle, ViewGroup.LayoutParams(1000, 24))
        handle.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(24, View.MeasureSpec.EXACTLY))
        handle.layout(0, 0, 1000, 24)
        val button = handle.resizeButton!!
        val onButton = button.left + button.width / 2f
        fun two(action: Int, first: Float, second: Float) = MotionEvent.obtain(
            0, 0, action, 2, arrayOf(MotionEvent.PointerProperties().apply { id = 0 }, MotionEvent.PointerProperties().apply { id = 1 }),
            arrayOf(MotionEvent.PointerCoords().apply { x = first; y = 12f }, MotionEvent.PointerCoords().apply { x = second; y = 12f }),
            0, 0, 1f, 1f, 0, 0, 0, 0,
        )
        assertRows(
            "a resize, a second finger on the strip" to {
                log.clear()
                handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, onButton, 12f, 0))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), onButton, 500f))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_MOVE, onButton - 30f, 400f))
                assertEquals(listOf("resize", "resize end"), log)
            },
            "a drag, a second finger on the resize button" to {
                log.clear()
                handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, 500f, 12f, 0))
                handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_MOVE, 450f, 12f, 0))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), 450f, onButton))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_MOVE, 400f, onButton - 30f))
                assertEquals(listOf("drag", "drop"), log)
            },
            "a resize, a second finger tapping the dock button" to {
                log.clear()
                val onDock = 1000f - 10f
                handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_DOWN, onButton, 12f, 0))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_POINTER_DOWN or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), onButton, onDock))
                handle.dispatchTouchEvent(two(MotionEvent.ACTION_POINTER_UP or (1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT), onButton, onDock))
                handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_UP, onButton, 12f, 0))
                assertEquals(listOf("resize", "resize end"), log)
            },
        )
    }

    // a tap or a touch within the slop moves nothing; on top, the strip's edge against the bar starts no drag, its buttons still work
    @Test
    @Uat("TB-91")
    fun onlyADragPastTheSlopMovesItAndOnTopTheBarsEdgeIsLeftAlone() {
        fun strip(side: FloatingHandleSide, log: MutableList<String>): FloatingHandle {
            val handle = FloatingHandle(
                PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, side,
                FloatingHandle.Mode.Floating(
                    { dx, dy -> log += "drag $dx,$dy" }, { log += "drop" }, { log += "dock" },
                    object : FloatingHandle.Resizing {
                        override fun start() { log += "resize" }
                        override fun move(dx: Float, dy: Float) = Unit
                        override fun end() { log += "resize end" }
                        override fun step(bigger: Boolean) = false
                    },
                ),
            )
            Robolectric.buildActivity(Activity::class.java).setup().also(activities::add).get()
                .setContentView(handle, ViewGroup.LayoutParams(1000, 24))
            handle.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(24, View.MeasureSpec.EXACTLY))
            handle.layout(0, 0, 1000, 24)
            return handle
        }
        val slop = ViewConfiguration.get(RuntimeEnvironment.getApplication()).scaledTouchSlop.toFloat()
        fun touch(handle: FloatingHandle, action: Int, x: Float, y: Float) = handle.dispatchTouchEvent(MotionEvent.obtain(0, 0, action, x, y, 0))
        assertRows(
            "a tap" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Bottom, log)
                touch(handle, MotionEvent.ACTION_DOWN, 500f, 12f)
                touch(handle, MotionEvent.ACTION_UP, 500f, 12f)
                assertEquals(emptyList<String>(), log)
            },
            "a move within the slop, then past it: the keyboard follows from where the finger went down" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Bottom, log)
                touch(handle, MotionEvent.ACTION_DOWN, 500f, 12f)
                touch(handle, MotionEvent.ACTION_MOVE, 500f + slop / 2, 12f)
                assertEquals(emptyList<String>(), log)
                touch(handle, MotionEvent.ACTION_MOVE, 500f + slop * 2, 12f)
                touch(handle, MotionEvent.ACTION_UP, 500f + slop * 2, 12f)
                assertEquals(listOf("drag ${slop * 2},0.0", "drop"), log)
            },
            "on top, a swipe from its edge against the bar" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Top, log)
                assertEquals(false, touch(handle, MotionEvent.ACTION_DOWN, 500f, 22f))
                touch(handle, MotionEvent.ACTION_MOVE, 300f, 12f)
                touch(handle, MotionEvent.ACTION_UP, 300f, 12f)
                assertEquals(emptyList<String>(), log)
            },
            "on top, the buttons' lower edge still taps dock and starts a resize" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Top, log)
                val onDock = handle.dockButton!!.let { it.left + it.width / 2f }
                val onResize = handle.resizeButton!!.let { it.left + it.width / 2f }
                touch(handle, MotionEvent.ACTION_DOWN, onDock, 22f)
                touch(handle, MotionEvent.ACTION_UP, onDock, 22f)
                // a click is posted
                shadowOf(Looper.getMainLooper()).idle()
                touch(handle, MotionEvent.ACTION_DOWN, onResize, 22f)
                touch(handle, MotionEvent.ACTION_UP, onResize, 22f)
                assertEquals(listOf("dock", "resize", "resize end"), log)
            },
            "on top, a drag from the rest of it, sideways too" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Top, log)
                touch(handle, MotionEvent.ACTION_DOWN, 500f, 6f)
                touch(handle, MotionEvent.ACTION_MOVE, 400f, 6f)
                assertEquals(listOf("drag -100.0,0.0"), log)
            },
            "docked on top: a hold on its edge against the bar detaches nothing, the rest of the grip does" to {
                detached.clear()
                val handle = docked(FloatingHandleSide.Top)
                assertEquals(false, this@FloatingHandleTest.touch(handle, MotionEvent.ACTION_DOWN, 500f, 22f))
                waitLongPress()
                assertEquals(emptyList<Pair<Float, Float>>(), detached)
                this@FloatingHandleTest.touch(handle, MotionEvent.ACTION_UP, 500f, 22f)
                this@FloatingHandleTest.touch(handle, MotionEvent.ACTION_DOWN, 500f)
                waitLongPress()
                assertEquals(listOf(500f to 12f), detached)
            },
            "at the bottom, its lower edge drags as the rest" to {
                val log = ArrayList<String>()
                val handle = strip(FloatingHandleSide.Bottom, log)
                touch(handle, MotionEvent.ACTION_DOWN, 500f, 22f)
                touch(handle, MotionEvent.ACTION_MOVE, 400f, 22f)
                assertEquals(listOf("drag -100.0,0.0"), log)
            },
        )
    }

    // right to left: the dock button still at the right end, not under the resize button (Gravity.END is the left there)
    @Test
    @Uat("TB-24")
    fun rightToLeftTheDockButtonStaysAtTheRightEnd() {
        val handle = FloatingHandle(
            PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelDark, FloatingHandleSide.Bottom,
            FloatingHandle.Mode.Floating({ _, _ -> }, {}, {}, NoResize),
        )
        handle.layoutDirection = View.LAYOUT_DIRECTION_RTL
        Robolectric.buildActivity(Activity::class.java).setup().also(activities::add).get()
            .setContentView(handle, ViewGroup.LayoutParams(1000, 24))
        handle.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(24, View.MeasureSpec.EXACTLY))
        handle.layout(0, 0, 1000, 24)
        assertEquals("laid out right to left", View.LAYOUT_DIRECTION_RTL, handle.layoutDirection)
        assertEquals(listOf(1000, 0), listOf(handle.dockButton!!.right, handle.resizeButton!!.left))
    }

    // TalkBack's long press is no touch: nothing to carry on, or a later touch would be taken for it
    @Test
    fun dockedTalkBacksLongPressLetsItGoWithNoTouch() {
        val handle = docked()
        handle.performLongClick()
        assertEquals(1, detached.size)
        assertEquals(listOf<RustHandoffTouch?>(null), touches)
    }
}

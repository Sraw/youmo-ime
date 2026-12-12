/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.Looper
import android.view.MotionEvent
import android.view.View
import androidx.test.core.app.ApplicationProvider
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustKeyGesture
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Event
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowSystemClock
import java.time.Duration
import java.util.concurrent.TimeUnit

/** [KeyWakeTimer], the platform timer a [KeyGesture] asks for: one at a time, none left once the hold ends. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class KeyGestureTimerTest {

    @get:Rule
    val prefs = PrefsRule()

    private val looper get() = shadowOf(Looper.getMainLooper())
    private val delay get() = KeyWakeTimer.longPressDelay.toLong()

    private class HeldKey : KeyGesture.Key {
        var repeats = 0

        /** Ms the next [repeat] takes, as a janky frame would. */
        var slowOnce = 0L

        override val keyWidth = 100
        override val keyHeight = 100
        override val keyEnabled = true
        override fun showPressed(pressed: Boolean) = Unit
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
        private val view = View(ApplicationProvider.getApplicationContext())

        /** False: its view taken off the window, no scope to look up. */
        var attached = true
        val timer = KeyWakeTimer({ view }, { check(attached); scope }) { gesture.wake(it) }
        lateinit var gesture: RustKeyGesture
        override fun click() = true
        override fun longClick() = true

        override fun doubleTap() = Unit
        override fun repeat() {
            repeats++
            if (slowOnce > 0) ShadowSystemClock.advanceBy(slowOnce, TimeUnit.MILLISECONDS)
            slowOnce = 0
        }

        override fun onGesture(event: Event): Boolean? = null
    }

    private val key = HeldKey()
    private val gesture = RustKeyGesture(key, key.timer, touchSlop = 8f).also { key.gesture = it }

    @After
    fun stopTimers() {
        key.scope.cancel()
    }

    private fun touch(action: Int) = gesture.onTouch(action, 50f, 50f, 0, android.os.SystemClock.uptimeMillis())

    private fun noTimerLeft() = assertEquals(Duration.ZERO, looper.nextScheduledTaskTime)

    // a repeat that overran its interval: the lift still leaves no timer
    @Test
    fun aLateTickLeavesNoTimerAfterTheLift() {
        gesture.repeatEnabled = true
        touch(MotionEvent.ACTION_DOWN)
        key.slowOnce = 60
        looper.idleFor(Duration.ofMillis(delay))
        // the late one still waits a ms, so a lift can come in first
        assertEquals(1, key.repeats)
        looper.idleFor(Duration.ofMillis(1))
        assertEquals(2, key.repeats)
        touch(MotionEvent.ACTION_UP)
        noTimerLeft()
        looper.idleFor(Duration.ofSeconds(1))
        assertEquals(2, key.repeats)
    }

    // a view taken off without ACTION_CANCEL (a recycled row) while its key is held: the timer keeps the scope it found
    @Test
    fun aKeyHeldAsItsViewIsTakenOffKeepsItsScope() {
        gesture.repeatEnabled = true
        touch(MotionEvent.ACTION_DOWN)
        key.attached = false
        // pressed again later: the timer is set again
        looper.idleFor(Duration.ofMillis(10))
        touch(MotionEvent.ACTION_DOWN)
        looper.idleFor(Duration.ofMillis(delay + 100))
        assertEquals(true, key.repeats > 0)
        touch(MotionEvent.ACTION_UP)
        noTimerLeft()
    }

    /** A timer whose wake is [wake] (given the timer and the time), with the times it woke at. */
    private fun timer(wake: (KeyWakeTimer, Long) -> Long): Pair<KeyWakeTimer, List<Long>> {
        val woke = ArrayList<Long>()
        lateinit var timer: KeyWakeTimer
        timer = KeyWakeTimer({ View(ApplicationProvider.getApplicationContext()) }, { key.scope }) { at -> woke += at; wake(timer, at) }
        return timer to woke
    }

    private fun wokeAfter(ms: Long, woke: List<Long>): Int {
        looper.idleFor(Duration.ofMillis(ms))
        return woke.size
    }

    // the timer alone: a gesture sets it again and again, sets NEVER, and sets it from inside its own wake
    @Test
    fun theTimerWakesOnceAtTheLastTimeSet() {
        val now = { android.os.SystemClock.uptimeMillis() }
        assertRows(
            "set again: only the last time wakes" to {
                val (t, woke) = timer { _, _ -> KeyGesture.NEVER }
                val start = now()
                t.wakeAt(start + 100)
                t.wakeAt(start + 50)
                assertEquals(listOf(0, 1, 1), listOf(wokeAfter(49, woke), wokeAfter(1, woke), wokeAfter(100, woke)))
                noTimerLeft()
            },
            "NEVER takes back the time set" to {
                val (t, woke) = timer { _, _ -> KeyGesture.NEVER }
                t.wakeAt(now() + 50)
                t.wakeAt(KeyGesture.NEVER)
                assertEquals(0, wokeAfter(200, woke))
                noTimerLeft()
            },
            "the next time a wake answers is waited for; NEVER ends it" to {
                var first = true
                val (t, woke) = timer { _, at -> if (first) (at + 30).also { first = false } else KeyGesture.NEVER }
                t.wakeAt(now() + 50)
                assertEquals(listOf(1, 1, 2, 2), listOf(wokeAfter(50, woke), wokeAfter(29, woke), wokeAfter(1, woke), wokeAfter(200, woke)))
                noTimerLeft()
            },
            // the gesture's own wakeAt from inside its wake: the loop it ran in ends, its answer not waited for
            "set from inside its wake: one timer, the new time's" to {
                var first = true
                val (t, woke) = timer { self, at ->
                    if (first) {
                        first = false
                        self.wakeAt(at + 30)
                        at + 10
                    } else KeyGesture.NEVER
                }
                t.wakeAt(now() + 50)
                assertEquals(listOf(1, 1, 2, 2), listOf(wokeAfter(50, woke), wokeAfter(20, woke), wokeAfter(10, woke), wokeAfter(200, woke)))
                noTimerLeft()
            },
        )
    }

    // ime-core's own, put in from the platform's touches as they are
    @Test
    fun theActionsAreMotionEvents() {
        assertEquals(MotionEvent.ACTION_DOWN, KeyGesture.ACTION_DOWN)
        assertEquals(MotionEvent.ACTION_UP, KeyGesture.ACTION_UP)
        assertEquals(MotionEvent.ACTION_MOVE, KeyGesture.ACTION_MOVE)
        assertEquals(MotionEvent.ACTION_CANCEL, KeyGesture.ACTION_CANCEL)
        assertEquals(MotionEvent.INVALID_POINTER_ID, KeyGesture.INVALID_POINTER)
    }
}

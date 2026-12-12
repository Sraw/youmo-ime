/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Companion.ACTION_CANCEL
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Companion.ACTION_DOWN
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Companion.ACTION_MOVE
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Companion.ACTION_UP
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.Companion.NEVER
import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A key's touch on a virtual clock: the platform's timer is [FakeKey.wakeAt], run by [FakeKey.pass]. */
class KeyGestureTest {

    private class FakeKey : KeyGesture.Key, KeyGesture.Platform {
        var now = 1000L
        var wake = NEVER
        var wakesAsked = 0
        val did = mutableListOf<String>()
        val events = mutableListOf<KeyGesture.Event>()
        var enabled = true
        var onLongClick: () -> Unit = {}
        lateinit var gesture: KeyGesture

        override val keyWidth = 100
        override val keyHeight = 100
        override val keyEnabled get() = enabled
        override fun showPressed(pressed: Boolean) {
            did += "pressed $pressed"
        }

        override val uptimeMs get() = now
        override val longPressDelayMs = DELAY
        override fun wakeAt(atMs: Long) {
            wakesAsked++
            wake = atMs
        }

        override fun buzz(longPress: Boolean) {
            did += if (longPress) "buzz long" else "buzz"
        }

        override fun sound(key: SoundKey, system: SoundKey) {
            did += "sound $key"
        }

        override fun click(): Boolean {
            did += "click ${gesture.clickAt}"
            return true
        }

        override fun longClick(): Boolean {
            did += "long"
            onLongClick()
            return true
        }

        override fun doubleTap() {
            did += "double"
        }

        override fun repeat() {
            did += "repeat"
        }

        override fun onGesture(event: KeyGesture.Event): Boolean? {
            events += event
            return null
        }

        fun pass(ms: Long) {
            val until = now + ms
            while (wake <= until) {
                now = wake
                wake = NEVER
                wake = gesture.wake(now)
            }
            now = until
        }

        fun count(what: String) = did.count { it == what }
    }

    private val key = FakeKey()
    private val gesture = KeyGesture(key, key, touchSlop = 8f).also { key.gesture = it }

    private fun touch(action: Int, x: Float = 50f, y: Float = 50f, pointer: Int = 0) =
        gesture.onTouch(action, x, y, pointer, key.now)

    @Test
    fun aTapClicksWhereItCameDownAndFeelsOnce() {
        touch(ACTION_DOWN, x = 25f)
        key.pass(16)
        touch(ACTION_UP, x = 25f)
        assertEquals(listOf("pressed true", "buzz", "sound LETTER", "pressed false", "click 0.25"), key.did)
        assertTrue(gesture.clickAt.isNaN())
        assertEquals(listOf(GestureType.Down, GestureType.Up), key.events.map { it.type })
    }

    @Test
    fun aHeldKeyLongPressesOnceAndTheLiftTypesNothing() {
        gesture.longPressEnabled = true
        touch(ACTION_DOWN)
        key.pass(DELAY - 1)
        assertEquals(0, key.count("long"))
        key.pass(1)
        assertEquals(1, key.count("long"))
        assertEquals(1, key.count("buzz long"))
        key.pass(DELAY)
        touch(ACTION_UP)
        assertEquals(1, key.count("long"))
        assertTrue(key.did.none { it.startsWith("click") })
        assertEquals(NEVER, key.wake)
    }

    @Test
    fun aLongPressWithoutItsBuzzStillFires() {
        gesture.longPressEnabled = true
        gesture.longPressFeedbackEnabled = false
        touch(ACTION_DOWN)
        key.pass(DELAY)
        assertEquals(1, key.count("long"))
        assertEquals(0, key.count("buzz long"))
    }

    @Test
    fun aLongPressNotOfferedNowStaysATap() {
        gesture.longPressEnabled = true
        gesture.longPressNow = { false }
        touch(ACTION_DOWN)
        key.pass(DELAY + 10)
        touch(ACTION_UP)
        assertEquals(0, key.count("long"))
        assertEquals(1, key.did.count { it.startsWith("click") })
    }

    // slid off the key past the slop, as off a view's edge
    @Test
    fun aFingerSlidOffCallsTheLongPressOff() {
        gesture.longPressEnabled = true
        touch(ACTION_DOWN)
        touch(ACTION_MOVE, x = -10f)
        key.pass(DELAY + 10)
        assertEquals(0, key.count("long"))
        assertEquals(NEVER, key.wake)
    }

    @Test
    fun movesInsideTheSlopLeaveTheTimerSet() {
        gesture.longPressEnabled = true
        touch(ACTION_DOWN)
        val asked = key.wakesAsked
        repeat(5) { touch(ACTION_MOVE, x = 51f + it) }
        assertEquals(asked, key.wakesAsked)
    }

    // the platform's timer that fired is spent as wake runs: a time asked for from inside would be lost to it
    @Test
    fun aWakeAsksForNoTimerAndReturnsTheNext() {
        gesture.repeatEnabled = true
        touch(ACTION_DOWN)
        val asked = key.wakesAsked
        key.pass(DELAY + 200)
        assertTrue(key.count("repeat") > 1)
        assertEquals(asked, key.wakesAsked)
        assertTrue(key.wake != NEVER)
        touch(ACTION_UP)
        assertEquals(asked + 1, key.wakesAsked)
        assertEquals(NEVER, key.wake)
        assertEquals(NEVER, gesture.wake(key.now))
    }

    @Test
    fun aHeldBackspaceRepeatsEveryIntervalTillTheLift() {
        gesture.repeatEnabled = true
        touch(ACTION_DOWN)
        key.pass(DELAY + 2 * KeyHoldClock.REPEAT_MS)
        assertEquals(3, key.count("repeat"))
        touch(ACTION_UP)
        assertEquals(NEVER, key.wake)
        key.pass(1000)
        assertEquals(3, key.count("repeat"))
        assertTrue(key.did.none { it.startsWith("click") })
    }

    @Test
    fun aKeyThatCanRepeatNoMoreStopsWaking() {
        gesture.repeatEnabled = true
        touch(ACTION_DOWN)
        key.pass(DELAY + KeyHoldClock.REPEAT_MS)
        assertEquals(2, key.count("repeat"))
        key.enabled = false
        key.pass(KeyHoldClock.REPEAT_MS)
        assertEquals(2, key.count("repeat"))
        assertEquals(NEVER, key.wake)
    }

    @Test
    fun aStoppedHoldRepeatsNoMore() {
        gesture.repeatEnabled = true
        touch(ACTION_DOWN)
        key.pass(DELAY)
        gesture.hold.press(composing = true)
        gesture.hold.repeat(composing = false)
        key.pass(KeyHoldClock.REPEAT_MS)
        assertEquals(1, key.count("repeat"))
        assertEquals(NEVER, key.wake)
    }

    // the long press's own action called the touch off: the repeat due with it is not sent, as when they were two timers
    @Test
    fun aLongPressThatCancelsTheTouchSendsNoRepeat() {
        gesture.longPressEnabled = true
        gesture.repeatEnabled = true
        key.onLongClick = { gesture.cancelGestures() }
        touch(ACTION_DOWN)
        key.pass(DELAY + 4 * KeyHoldClock.REPEAT_MS)
        assertEquals(1, key.count("long"))
        assertEquals(0, key.count("repeat"))
        assertEquals(NEVER, key.wake)
    }

    @Test
    fun aCancelEndsWhatItShowsAndTypesNothing() {
        gesture.repeatEnabled = true
        touch(ACTION_DOWN)
        touch(ACTION_CANCEL)
        key.pass(DELAY + 100)
        assertEquals(0, key.count("repeat"))
        assertTrue(key.events.last().cancelled)
        assertTrue(key.did.none { it.startsWith("click") })
    }

    @Test
    fun twoQuickTapsAreADoubleTap() {
        gesture.doubleTapEnabled = true
        touch(ACTION_DOWN)
        touch(ACTION_UP)
        key.pass(50)
        touch(ACTION_DOWN)
        touch(ACTION_UP)
        assertEquals(1, key.count("double"))
    }

    @Test
    fun aDisabledKeyTakesNoDown() {
        key.enabled = false
        assertFalse(touch(ACTION_DOWN))
        assertTrue(key.did.isEmpty())
    }

    // 14 键's UI typed fast: the second finger re-arms the hold, each lift clicks where its own finger came down
    @Test
    fun aSecondFingerOnTheKeyReArmsAndEachLiftHasItsPlace() {
        gesture.longPressEnabled = true
        touch(ACTION_DOWN, x = 20f, pointer = 0)
        key.pass(DELAY - 10)
        touch(ACTION_DOWN, x = 80f, pointer = 1)
        key.pass(20)
        assertEquals(0, key.count("long"))
        touch(ACTION_UP, x = 20f, pointer = 0)
        touch(ACTION_UP, x = 80f, pointer = 1)
        assertEquals(0, key.count("long"))
        // 0.8 is also where the touch last came down: each lift's own place, not that twice
        assertEquals(listOf("click 0.2", "click 0.8"), key.did.filter { it.startsWith("click") })
    }

    @Test
    fun aTapAfterAStrokeClicksAtItsPlace() {
        gesture.tap(30f, 50f)
        assertEquals(listOf("click 0.3"), key.did)
        assertTrue(gesture.fellAt.isNaN())
    }

    private companion object {
        const val DELAY = 300L
    }
}

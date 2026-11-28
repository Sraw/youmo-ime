/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A key that types is the key pressed till the finger is a key away ([KeyGestureRecognizer.cancelDistanceKeys]). */
class KeyGestureRecognizerSlideOffTest {

    // a user's 九键 4 as logged: 237 x 167 px, slop 24, 上滑 108 px, no sideways swipe, long press on
    private fun four(cancelDistanceKeys: Float = 1f) = recognizer(longPress = true, width = 237, height = 167, thresholdX = 2400f, thresholdY = 108f)
        .apply {
            touchSlop = 24f
            this.cancelDistanceKeys = cancelDistanceKeys
        }

    private fun KeyGestureRecognizer.tap(vararg path: Pair<Int, Int>): Boolean {
        onDown(path.first().first.toFloat(), path.first().second.toFloat())
        path.drop(1).forEach { (x, y) -> move(x.toFloat(), y.toFloat()) }
        liftAt(path.last().first.toFloat(), path.last().second.toFloat())
        val click = onUp(1000L, longPressTriggered = false, repeatStarted = false).performClick
        resetForNextTouch()
        return click
    }

    // down, the first move past the slop, the first off the key, the lift: each rolled off toward 3, lifted over 5
    private val lost = listOf(
        "266" to arrayOf(172 to 135, 218 to 115, 266 to 89, 266 to 89),
        "324" to arrayOf(189 to 132, 239 to 101, 292 to 71, 292 to 71),
        "445" to arrayOf(216 to 129, 268 to 97, 268 to 96, 355 to 61),
        "568" to arrayOf(205 to 104, 301 to 64, 301 to 63, 355 to 48),
        "625" to arrayOf(207 to 132, 302 to 69, 302 to 68, 307 to 66),
    )

    @Test
    fun theFiveTapsTheUsersLogLostAreTheirKeysNow() {
        for ((line, path) in lost) {
            assertTrue("line $line", four().tap(*path))
            assertFalse("line $line was lost by the old rule", four(cancelDistanceKeys = 0f).tap(*path))
        }
    }

    @Test
    fun aSlideOfAKeyOrMoreIsNoTapThoughItComesBack() {
        val r = four()
        assertFalse("1.1 keys right", r.tap(118 to 83, 380 to 83))
        assertFalse("out and back on the key", r.tap(118 to 83, 380 to 83, 118 to 83))
        assertTrue("0.9 keys right", r.tap(118 to 83, 331 to 83))
        assertFalse("a key down", r.tap(118 to 83, 118 to 250))
    }

    // a lift a key away with no move there first: an emulator's `input motionevent`, a sample batched into the lift
    @Test
    fun aLiftAKeyAwayIsNoTapThoughNoMoveWentThere() {
        val r = four()
        r.onDown(118f, 83f)
        r.move(260f, 83f)
        r.liftAt(400f, 83f)
        assertFalse(r.onUp(1000L, longPressTriggered = false, repeatStarted = false).performClick)
        r.resetForNextTouch()
        val enter = four(cancelDistanceKeys = 0f)
        enter.onDown(118f, 83f)
        enter.liftAt(-60f, 83f)
        assertFalse("a function key lifted off it", enter.onUp(2000L, longPressTriggered = false, repeatStarted = false).performClick)
    }

    // in widths across and heights down: 0.6 of each is 0.85 of a key, 0.75 of each 1.06
    @Test
    fun aSlantedSlideIsMeasuredInTheKeysWidthAndHeight() {
        val r = four()
        assertTrue(r.tap(118 to 83, 118 + 142 to 83 + 100))
        assertFalse(r.tap(118 to 83, 118 + 178 to 83 + 125))
    }

    @Test
    fun aFunctionKeySlidOffIsStillTakenBack() {
        val r = four(cancelDistanceKeys = 0f)
        assertFalse("half a key past its edge", r.tap(118 to 83, 237 + 118 to 83))
        assertTrue("within the slop", r.tap(118 to 83, 237 + 20 to 83))
    }

    @Test
    fun upAndDownSwipesStepAsBefore() {
        val r = four()
        r.onDown(118f, 120f)
        assertEquals(0, r.move(118f, 20f).countY)
        assertEquals(-1, r.move(118f, 10f).countY)
        assertEquals(-1, r.swipeTotalY)
        r.resetForNextTouch()
        r.onDown(118f, 40f)
        assertEquals(1, r.move(118f, 150f).countY)
    }

    // the look shows what the lift types
    @Test
    fun aKeyOfNoSwipeLooksPressedTillTheFingerIsAKeyAway() {
        val r = four().apply { swipeEnabled = false }
        r.onDown(118f, 83f)
        assertFalse("off the key", r.move(300f, 83f).releasePressedState)
        assertTrue("a key away", r.move(360f, 83f).releasePressedState)
        assertFalse("once", r.move(400f, 83f).releasePressedState)
    }

    // a finger off the key and held is no long press, as before; lifted, it is the key's tap
    @Test
    fun offTheKeyTheLongPressIsCancelledButTheTapStands() {
        val r = four()
        r.onDown(200f, 83f)
        assertTrue(r.move(270f, 83f).cancelLongPress)
        assertFalse(r.slidOff)
        assertTrue(r.onUp(1000L, longPressTriggered = false, repeatStarted = false).performClick)
    }

    @Test
    fun aKeyOfNoSizeYetIsLeftAtItsEdge() {
        val r = recognizer(width = 0, height = 0).apply { cancelDistanceKeys = 1f }
        assertFalse(r.tap(0 to 0, 40 to 0))
    }
}

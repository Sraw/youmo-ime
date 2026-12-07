/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.KeyGesture.GestureType
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.theme.SoundKey
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Calendar

class KeySwipeTouchTest {

    private val did = mutableListOf<String>()
    private var slots = SwipeSlots.Default
    private var ways = KeySwipe.Ways(up = true, down = true)
    private var menuOpens = true

    private val touch = KeySwipeTouch<SwipeFirst>(24f, 800f, 10f, 28f, { Calendar.getInstance() }, object : KeySwipeTouch.Port {
        override val inPasswordField = false
        override val slots get() = this@KeySwipeTouchTest.slots
        override val ways get() = this@KeySwipeTouchTest.ways
        override fun lines(steps: Int): List<SpaceCursor.Line> = emptyList()
        override fun swipeSelect(steps: Int, lines: List<SpaceCursor.Line>) {
            did += "select $steps"
        }
        override fun beginSwipeSelect() {
            did += "begin"
        }
        override fun endSwipeSelect() {
            did += "end"
        }
        override fun runShortcut(shortcut: KeyShortcut) {
            did += "run $shortcut"
        }
        override fun commandLabel(command: KeyCommand) = command.name
        override fun previewUpdate(key: KeyRef, content: String, words: Boolean, shown: Boolean) {
            did += "preview $content${if (words) " words" else ""}${if (shown) " shown" else ""}"
        }
        override fun dismiss(key: KeyRef) {
            did += "dismiss"
        }
        override fun popupChangeFocus(key: KeyRef, x: Float, y: Float): Boolean {
            did += "focus"
            return true
        }
        override fun popupTrigger(key: KeyRef, cancelled: Boolean): Boolean {
            did += "trigger"
            return false
        }
    })

    private open inner class Key(
        override val key: SwipeKey,
        private val first: SwipeFirst = Output,
        override val placed: Boolean = true,
    ) : KeySwipeTouch.Target<SwipeFirst> {
        override val ref = KeyRef.view(1)
        var asked = 0
        override fun first(): SwipeFirst {
            asked++
            return first
        }
        override fun buzz() {
            did += "buzz"
        }
        override fun click() {
            did += "click"
        }
        override fun showBubble(content: String) {
            did += "bubble $content"
        }
        override fun showEditMenu(password: Boolean, down: Boolean): Boolean {
            did += "edit menu"
            return menuOpens
        }
        override fun showInputMethodMenu(down: Boolean): Boolean {
            did += "im menu"
            return menuOpens
        }
        override fun typeFirst(first: SwipeFirst) {
            did += "type ${first.preview("own")}"
        }
    }

    private object Output : SwipeFirst {
        override val kind = SwipeFirst.Kind.Output
        override fun preview(alternative: String) = "!"
    }

    private val a = SwipeKey("full/a", ownSwipe = false, bothWays = false)

    private fun up(slot: SwipeSlot) {
        slots = slots.with("full/a", up = true, slot)
    }

    private fun event(type: GestureType, countY: Int = 0, totalY: Int = 0, x: Float = 0f, swiped: Boolean = false, tapGone: Boolean = false) =
        KeyGesture.Event(type, consumed = false, x = x, y = 0f, countX = 0, countY = countY, totalX = 0, totalY = totalY, swipedY = swiped, tapGone = tapGone)

    private fun KeySwipeTouch<SwipeFirst>.swipe(key: KeySwipeTouch.Target<SwipeFirst>, held: KeySwipeTouch.Held, longPopup: LongPopup = LongPopup()): List<Boolean> = listOf(
        touched(key, event(GestureType.Down), held, longPopup),
        touched(key, event(GestureType.Move, countY = -1, totalY = -1), held, longPopup),
        touched(key, event(GestureType.Up, totalY = -1, swiped = true), held, longPopup),
    )

    @Test
    fun aSwipeToTextRunsItOnTheLift() {
        up(SwipeSlot.Text("hi"))
        assertEquals(listOf(false, false, true), touch.swipe(Key(a), KeySwipeTouch.Held()))
        assertEquals(listOf("buzz", "run ${KeyShortcut.Text("hi")}"), did)
    }

    @Test
    fun aSwipeToTheFirstTypesWhatItsTouchBeganWith() {
        up(SwipeSlot.First)
        val key = Key(a)
        assertEquals(listOf(false, false, true), touch.swipe(key, KeySwipeTouch.Held()))
        assertEquals(listOf("buzz", "type !"), did)
        assertEquals("asked once a touch", 1, key.asked)
    }

    @Test
    fun swipeSelectTakesTheTouchTillTheLift() {
        up(SwipeSlot.Command(KeyCommand.SwipeSelect))
        val key = Key(a)
        val held = KeySwipeTouch.Held()
        val longPopup = LongPopup()
        assertFalse(touch.touched(key, event(GestureType.Down), held, longPopup))
        assertTrue(touch.touched(key, event(GestureType.Move, countY = -1, totalY = -1, x = 0f), held, longPopup))
        assertTrue(touch.touched(key, event(GestureType.Move, countY = 0, totalY = -1, x = 25f), held, longPopup))
        // its bubble names it while it lasts, the finger anywhere
        touch.bubble(key, event(GestureType.Move, totalY = 3), "own", "a", longPopup)
        assertTrue(touch.touched(key, event(GestureType.Up, totalY = -1, swiped = true), held, longPopup))
        assertEquals(listOf("buzz", "begin", "select 2", "preview SwipeSelect words", "end"), did)
    }

    @Test
    fun swipeSelectLeftWithoutItsLiftEndsAtTheNextDown() {
        up(SwipeSlot.Command(KeyCommand.SwipeSelect))
        val key = Key(a)
        val held = KeySwipeTouch.Held()
        val longPopup = LongPopup()
        touch.touched(key, event(GestureType.Down), held, longPopup)
        assertTrue(touch.touched(key, event(GestureType.Move, countY = -1, totalY = -1), held, longPopup))
        // its keyboard cancelled it: no Up came
        touch.touched(key, event(GestureType.Down), held, longPopup)
        assertEquals(listOf("buzz", "begin", "end"), did)
    }

    @Test
    fun aMenuOnAKeyNotDrawnOpensNothingAndIsNotFelt() {
        up(SwipeSlot.Command(KeyCommand.EditMenu))
        val held = KeySwipeTouch.Held()
        touch.touched(Key(a, placed = false), event(GestureType.Down), held, LongPopup())
        assertFalse(touch.touched(Key(a, placed = false), event(GestureType.Move, countY = -1, totalY = -1), held, LongPopup()))
        assertEquals(emptyList<String>(), did)
    }

    @Test
    fun anOpenedMenuTakesTheMovesAndTheLift() {
        up(SwipeSlot.Command(KeyCommand.EditMenu))
        val key = Key(a)
        val held = KeySwipeTouch.Held()
        val longPopup = LongPopup()
        touch.touched(key, event(GestureType.Down), held, longPopup)
        assertTrue(touch.touched(key, event(GestureType.Move, countY = -1, totalY = -1), held, longPopup))
        assertTrue(touch.touched(key, event(GestureType.Move, totalY = -2), held, longPopup))
        assertTrue(touch.touched(key, event(GestureType.Up, totalY = -2, swiped = true), held, longPopup))
        assertEquals(listOf("edit menu", "buzz", "focus", "trigger", "dismiss"), did)
    }

    @Test
    fun aMenuWithNoRoomLeavesTheLiftToRunTheCommand() {
        up(SwipeSlot.Command(KeyCommand.EditMenu))
        menuOpens = false
        assertEquals(listOf(false, false, true), touch.swipe(Key(a), KeySwipeTouch.Held()))
        assertEquals(listOf("edit menu", "run ${KeyShortcut.Command(KeyCommand.EditMenu)}"), did)
    }

    @Test
    fun underALongPressPopupNoSwipeIsReached() {
        up(SwipeSlot.Text("hi"))
        val key = Key(a)
        val held = KeySwipeTouch.Held()
        val longPopup = LongPopup()
        touch.touched(key, event(GestureType.Down), held, longPopup)
        longPopup.shown = true
        assertFalse(touch.touched(key, event(GestureType.Move, countY = -1, totalY = -1), held, longPopup))
        assertFalse(touch.touched(key, event(GestureType.Up, totalY = -1, swiped = true), held, longPopup))
        assertEquals(emptyList<String>(), did)
    }

    @Test
    fun aTapGoneTakesTheBubbleTillAStepBringsItBack() {
        up(SwipeSlot.Text("hi"))
        val key = Key(a)
        touch.began(key.ref)
        touch.bubble(key, event(GestureType.Move, tapGone = true), "own", "a", LongPopup())
        touch.bubble(key, event(GestureType.Move, tapGone = true), "own", "a", LongPopup())
        touch.bubble(key, event(GestureType.Move, totalY = -1), "own", "a", LongPopup())
        assertEquals(listOf("dismiss", "bubble a", "preview hi words"), did)
    }

    @Test
    fun aKeyReplacedUnderItsRefIsAskedAgain() {
        up(SwipeSlot.First)
        val one = Key(a)
        val other = Key(SwipeKey("full/a", ownSwipe = false, bothWays = false))
        touch.bubble(one, event(GestureType.Move, totalY = -1), "own", "a", LongPopup())
        touch.bubble(one, event(GestureType.Move, totalY = -1), "own", "a", LongPopup())
        touch.bubble(other, event(GestureType.Move, totalY = -1), "own", "a", LongPopup())
        assertEquals(1, one.asked)
        assertEquals(1, other.asked)
        assertEquals(listOf("preview ! shown", "preview ! shown", "preview ! shown"), did)
    }

    @Test
    fun theLastFingerUpTakesTheBubble() {
        touch.bubbleLifted(KeyRef.view(1), event(GestureType.Up).copy(lastFinger = false))
        touch.bubbleLifted(KeyRef.view(1), event(GestureType.Up))
        assertEquals(listOf("dismiss"), did)
    }

    @Test
    fun ownWaysAreTheNamedKeysAlone() {
        assertEquals(KeySwipe.Ways.None, touch.ownWays(null))
        assertEquals(KeySwipe.Ways.None, touch.ownWays(SwipeKey(null, ownSwipe = true, bothWays = false)))
        assertEquals(KeySwipe.ownWays(slots, "full/a", ways), touch.ownWays(a))
    }

    @Test
    fun attachSetsTheGestureUpForTheKeysWithSwipes() {
        val gesture = gesture()
        assertTrue(touch.attach(gesture, SwipeKey("fn/space", ownSwipe = false, bothWays = true)))
        assertTrue(gesture.swipeEnabled)
        assertTrue(gesture.axisLock)
        assertEquals(24f, gesture.swipeThresholdY)
        assertEquals("a function key's taps roll off it", 0f, gesture.cancelDistanceKeys)
        ways = KeySwipe.Ways(up = false, down = false)
        assertTrue(gesture.swipesOff())

        val letter = gesture()
        assertTrue(touch.attach(letter, a))
        assertEquals(800f, letter.swipeThresholdX)
        assertEquals(1f, letter.cancelDistanceKeys)

        assertFalse(touch.attach(gesture(), SwipeKey(null, ownSwipe = false, bothWays = false)))
        assertTrue(touch.attach(gesture(), SwipeKey(null, ownSwipe = true, bothWays = false)))
    }

    private fun gesture(): KeyGesture {
        val key = object : KeyGesture.Key, KeyGesture.Platform {
            override val uptimeMs = 0L
            override val longPressDelayMs = 300L
            override fun wakeAt(atMs: Long) = Unit
            override fun buzz(longPress: Boolean) = Unit
            override fun sound(key: SoundKey, system: SoundKey) = Unit
            override val keyWidth = 100
            override val keyHeight = 50
            override val keyEnabled = true
            override fun showPressed(pressed: Boolean) = Unit
            override fun click() = true
            override fun longClick() = false
            override fun doubleTap() = Unit
            override fun repeat() = Unit
            override fun onGesture(event: KeyGesture.Event): Boolean? = null
        }
        return KeyGesture(key, key, touchSlop = 8f)
    }
}

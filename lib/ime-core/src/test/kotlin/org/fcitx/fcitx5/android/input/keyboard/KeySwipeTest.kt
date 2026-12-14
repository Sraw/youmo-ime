/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Key
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Outcome
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Preview
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Ways
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class KeySwipeTest {

    private val selectAll = KeyShortcut.Command(KeyCommand.SelectAll)
    private val copy = KeyShortcut.Command(KeyCommand.Copy)
    private val first = SwipeSlot.First
    private val a = Key(char = true, up = first, down = SwipeSlot.of(selectAll))
    private val s = Key(char = true, up = first, down = SwipeSlot.Empty)
    private val space = Key(char = false, up = SwipeSlot.Command(KeyCommand.EditMenu), down = SwipeSlot.Empty)
    private val off = Ways(up = false, down = false)

    // no slot here fills in variables: any time
    private val anyTime = { java.util.Calendar.getInstance() }

    @Suppress("LongParameterList")
    private fun up(
        key: Key,
        totalY: Int,
        ways: Ways = Ways.Both,
        swiped: Boolean = totalY != 0,
        consumed: Boolean = false,
        cancelled: Boolean = false,
        password: Boolean = false,
    ) = KeySwipe.decide(key, ways, totalY, swiped, consumed, cancelled, password, anyTime)

    @Test
    fun eachWayReachesItsSlot() {
        assertEquals(Outcome.Symbol, up(a, -1))
        assertEquals(Outcome.Shortcut(selectAll), up(a, 2))
        val flipped = a.copy(up = a.down, down = a.up)
        assertEquals(Outcome.Shortcut(selectAll), up(flipped, -1))
        assertEquals(Outcome.Symbol, up(flipped, 1))
    }

    @Test
    fun aTextSlotIsRunAsATextShortcut() {
        val q = Key(char = true, up = SwipeSlot.Text("你好"), down = first)
        assertEquals(Outcome.Shortcut(KeyShortcut.Text("你好")), up(q, -1))
    }

    // a stroke runs as a command, never the key's tap, in a password too: it reads nothing of the field
    @Test
    fun aStrokeSlotIsRunAsItsCommand() {
        val pie = KeyShortcut.Command(KeyCommand.StrokePie)
        val three = Key(char = true, up = SwipeSlot.of(pie), down = first)
        assertEquals(Outcome.Shortcut(pie), up(three, -1))
        assertEquals(Outcome.Shortcut(pie), up(three, -1, password = true))
        assertEquals(Preview.Shortcut(pie), KeySwipe.preview(three, Ways.Both, -1, password = false, now = anyTime))
        assertEquals("the way off: a tap, as any slot's", Outcome.Tap, up(three, -1, Ways(up = false, down = true)))
    }

    @Test
    fun anEmptySlotOrAWayOffIsATap() {
        assertEquals("no shortcut", Outcome.Tap, up(s, 1))
        assertEquals("long press off: no first", Outcome.Tap, up(a.copy(hasFirst = false), -1))
        assertEquals("the way off", Outcome.Tap, up(a, -1, Ways(up = false, down = true)))
        assertEquals("the other way on", Outcome.Shortcut(selectAll), up(a, 1, Ways(up = false, down = true)))
    }

    @Test
    @Uat("ST-15")
    fun bothOffLeavesTheKeyAsItWas() {
        assertEquals(Outcome.None, up(a, -1, off))
        assertEquals(Outcome.None, up(a, 0, off, swiped = true))
        // 关 is 0.5.0's 禁用: a function key swiped out and back still taps
        assertEquals(Outcome.None, up(space, 0, off, swiped = true))
        assertEquals(Outcome.None, up(space, 2, off))
    }

    @Test
    fun swipedAndBackIsCancelled() {
        assertEquals(Outcome.Cancel, up(a, 0, swiped = true))
        assertEquals(Outcome.Cancel, up(space, 0, swiped = true))
    }

    @Test
    fun noSwipeALongPressOrTheSystemsIsNotTheSwipes() {
        assertEquals(Outcome.None, up(a, 0))
        assertEquals(Outcome.None, up(a, -1, consumed = true))
        assertEquals(Outcome.None, up(a, -1, cancelled = true))
    }

    @Test
    fun aPasswordRunsNoCopyNorCut() {
        assertEquals(Outcome.Cancel, up(Key(true, SwipeSlot.of(copy), first), -1, password = true))
        assertEquals(Outcome.Shortcut(selectAll), up(a, 1, password = true))
        assertEquals(Outcome.Cancel, up(Key(false, SwipeSlot.of(copy), SwipeSlot.of(copy)), 1, password = true))
    }

    @Test
    fun aFunctionKeyWithNothingThereIsAsItWas() {
        assertEquals(Outcome.Shortcut(KeyShortcut.Command(KeyCommand.EditMenu)), up(space, -1))
        assertEquals("nothing set down", Outcome.None, up(space, 1))
        val both = Key(false, SwipeSlot.of(selectAll), SwipeSlot.of(copy))
        assertEquals(Outcome.Shortcut(copy), up(both, 1))
        assertEquals("the way off", Outcome.None, up(both, 1, Ways(up = true, down = false)))
        assertEquals(Outcome.None, up(both, -1, off))
        // the comma's long press's first, swiped to
        assertEquals(Outcome.Symbol, up(Key(false, first, SwipeSlot.Empty), -1))
        assertEquals(Outcome.None, up(Key(false, first, SwipeSlot.Empty, hasFirst = false), -1))
    }

    // a key no layout names: its swipe the way every key's long press's first goes, its tap the other; flipped with them
    @Test
    fun anUnnamedKeyFollowsTheOrientation() {
        val firstUp = Key.unnamed(SwipeOrientation.FirstUp, hasFirst = true)
        val firstDown = Key.unnamed(SwipeOrientation.FirstDown, hasFirst = true)
        fun lift(key: Key, totalY: Int) = KeySwipe.decide(key, Ways.Both, totalY, swiped = true, consumed = false, cancelled = false, password = false, now = anyTime)
        assertEquals(Outcome.Symbol, lift(firstUp, -1))
        assertEquals(Outcome.Tap, lift(firstUp, 1))
        assertEquals(Outcome.Symbol, lift(firstDown, 1))
        assertEquals(Outcome.Tap, lift(firstDown, -1))
        // its way off: a tap; both off: nothing of the swipe's
        assertEquals(Outcome.Tap, KeySwipe.decide(firstDown, Ways(up = true, down = false), 1, swiped = true, consumed = false, cancelled = false, password = false, now = anyTime))
        assertEquals(Outcome.None, KeySwipe.decide(firstDown, Ways(up = false, down = false), 1, swiped = true, consumed = false, cancelled = false, password = false, now = anyTime))
    }

    // the key's own preview where the lift does nothing (swiped back, a password's copy): no shortcut shown that won't run
    @Test
    fun thePreviewIsWhatTheLiftWouldDoTheKeysOwnWhereItDoesNothing() {
        assertEquals(Preview.Shortcut(selectAll), KeySwipe.preview(a, Ways.Both, 1, password = false, now = anyTime))
        assertEquals(Preview.Symbol, KeySwipe.preview(a, Ways.Both, -1, password = false, now = anyTime))
        assertEquals(Preview.Own, KeySwipe.preview(s, Ways.Both, 1, password = false, now = anyTime))
        assertEquals(Preview.Own, KeySwipe.preview(a, Ways.Both, 0, password = false, now = anyTime))
        assertEquals(Preview.Own, KeySwipe.preview(Key(true, SwipeSlot.of(copy), first), Ways.Both, -1, password = true, now = anyTime))
    }

    // the ways 笔画筛选's stroke gives way to: what the user set, not presets
    @Test
    @Uat("KB-144")
    fun theWaysAKeysOwnSwipeWinsAreTheOnesTheUserSetToATextOrACommand() {
        val heng = SwipeSlot.Command(KeyCommand.StrokeHeng)
        val slots = SwipeSlots.Default
            .with("full/q", up = false, heng)
            .with("full/w", up = true, SwipeSlot.Text("w!"))
            .with("full/e", up = false, SwipeSlot.Empty)
            // 长按首选 moved down: set, but no command of the user's
            .with("full/r", up = false, SwipeSlot.First)
        assertEquals(Ways(up = false, down = true), KeySwipe.ownWays(slots, "full/q", Ways.Both))
        assertEquals(Ways(up = true, down = false), KeySwipe.ownWays(slots, "full/w", Ways.Both))
        assertEquals("an empty slot", Ways.None, KeySwipe.ownWays(slots, "full/e", Ways.Both))
        assertEquals("长按首选 down", Ways.None, KeySwipe.ownWays(slots, "full/r", Ways.Both))
        assertEquals("the presets: up 长按首选, down the key's shortcut", Ways.None, KeySwipe.ownWays(slots, "full/a", Ways.Both))
        assertEquals("下滑 off: no swipe of the key's to win", Ways.None, KeySwipe.ownWays(slots, "full/q", Ways(up = true, down = false)))
    }

    @Test
    fun aMoveIsAlongAWayNearerUpOrDownThanAcross() {
        val down = Ways(up = false, down = true)
        assertTrue(down.along(0f, 10f))
        assertTrue("45 degrees", down.along(-10f, 10f))
        assertFalse(down.along(-11f, 10f))
        assertFalse("up", down.along(0f, -10f))
        assertTrue(Ways(up = true, down = false).along(3f, -10f))
        assertFalse("not moved", Ways.Both.along(0f, 0f))
        assertFalse(Ways.None.along(0f, 10f))
    }

    @Test
    fun leftAndRightAreACharacterKeysAndOffByDefault() {
        assertFalse(Ways.Both.sideways)
        val right = Ways(up = false, down = false, right = true)
        assertTrue("0.5's 禁用 is up and down alone", right.allOff)
        assertFalse(right.charsOff)
        assertTrue(Ways.None.charsOff)
        assertEquals("滑行输入 takes the sideways moves", Ways.Both, Ways.effective(up = true, down = true, left = true, right = true, glide = true))
        assertEquals(Ways(up = true, down = false, left = true, right = false), Ways.effective(up = true, down = false, left = true, right = false, glide = false))
    }

    @Test
    fun aMoveIsAlongItsLongerAxisATieUpright() {
        val left = Ways(up = false, down = true, left = true)
        assertTrue(left.along(-5f, 2f))
        assertFalse("right off", left.along(5f, 2f))
        assertFalse("a tie is up, off", left.along(-3f, -3f))
        assertTrue(left.along(3f, 3f))
    }

    @Test
    fun theWaysAreSaidAsBeforeWithLeftAndRightOff() {
        assertEquals("Ways(up=true, down=false)", Ways(up = true, down = false).toString())
        assertEquals("Ways(up=true, down=false, left=false, right=true)", Ways(up = true, down = false, right = true).toString())
    }

    @Test
    fun aKeysOwnWaysAreTheSetOnesOn() {
        val slots = SwipeSlots.Default.with("full/a", SwipeWay.Right, SwipeSlot.Text("x")).with("full/a", SwipeWay.Left, SwipeSlot.Empty)
        val four = Ways(up = true, down = true, left = true, right = true)
        assertEquals("an empty slot is no own way", Ways(up = false, down = false, right = true), KeySwipe.ownWays(slots, "full/a", four))
        assertEquals(Ways.None, KeySwipe.ownWays(slots, "full/a", Ways.Both))
    }
}

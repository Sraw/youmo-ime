/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Down
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Edge
import org.fcitx.fcitx5.android.input.pet.PetTouchOwner.Where
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PetTouchOwnerTest {

    private fun owner() = PetTouchOwner(PetTouchGate(slop = 24f, longPressMs = 400, doubleMs = 300))

    // one finger down and up on the input view, the pet's or not, as the input view tells it
    private fun PetTouchOwner.tap(id: Int, nowMs: Long) {
        arriving(Edge.DOWN, 1)
        handedOn(Edge.DOWN, id, nowMs)
        arriving(Edge.UP, 1)
        handedOn(Edge.UP, id, nowMs)
    }

    @Test
    fun aboveItTakesAllButFadedElsewhereOnlyWithAGestureAndNoWriting() {
        for (writes in listOf(false, true)) for (set in listOf(false, true)) {
            assertTrue(PetTouchOwner.takes(Where.ABOVE, faded = false, writes = writes, gesturesSet = set))
            assertFalse(PetTouchOwner.takes(Where.ABOVE, faded = true, writes = writes, gesturesSet = set))
            assertFalse("not placed yet", PetTouchOwner.takes(Where.UNPLACED, faded = false, writes = writes, gesturesSet = set))
        }
        assertTrue(PetTouchOwner.takes(Where.OVER_KEYS, faded = false, writes = false, gesturesSet = true))
        assertFalse("decoration", PetTouchOwner.takes(Where.OVER_KEYS, faded = false, writes = false, gesturesSet = false))
        assertFalse("strokes start anywhere on the keys", PetTouchOwner.takes(Where.OVER_KEYS, faded = false, writes = true, gesturesSet = true))
    }

    @Test
    fun onlyItsDrawnCellsAreIts() {
        val cells = listOf(PetHitShape.Cells(1, 1, 3, 2), PetHitShape.Cells(2, 2, 3, 4))
        assertTrue(PetTouchOwner.drawn(cells, 10, 15f, 15f))
        assertTrue(PetTouchOwner.drawn(cells, 10, 29.9f, 39.9f))
        assertFalse("a see-through corner", PetTouchOwner.drawn(cells, 10, 5f, 5f))
        assertFalse(PetTouchOwner.drawn(cells, 10, 15f, 25f))
        assertFalse("past the last cell", PetTouchOwner.drawn(cells, 10, 30f, 15f))
        assertFalse("no cells read yet", PetTouchOwner.drawn(cells, 0, 15f, 15f))
    }

    @Test
    fun aFingerOffItsCellsOrWhereItTakesNothingPassesThrough() {
        val o = owner()
        o.arriving(Edge.DOWN, 1)
        assertEquals(Down.PASS, o.down(1000, 0f, 0f, 0, drawn = false, takes = true, where = Where.ABOVE))
        assertEquals(Down.PASS, o.down(1000, 0f, 0f, 0, drawn = true, takes = false, where = Where.ABOVE))
        assertEquals(PetTouchOwner.NONE, o.finger)
        assertEquals(Down.COUNT, o.down(1000, 0f, 0f, 0, drawn = true, takes = true, where = Where.OVER_KEYS))
        assertEquals(0, o.finger)
    }

    @Test
    fun typingThatBrushesItIsTheKeysOverThemAndNobodysAbove() {
        val o = owner()
        assertTrue("no tap waits for nothing", o.key(1000))
        o.arriving(Edge.DOWN, 1)
        assertEquals(Down.PASS, o.down(1100, 0f, 0f, 3, drawn = true, takes = true, where = Where.OVER_KEYS))
        assertEquals(PetTouchOwner.NONE, o.finger)
        o.arriving(Edge.DOWN, 1)
        assertEquals(Down.KEEP, o.down(1100, 0f, 0f, 3, drawn = true, takes = true, where = Where.ABOVE))
        assertEquals(3, o.finger)
        o.arriving(Edge.DOWN, 1)
        assertEquals("quiet over", Down.COUNT, o.down(1400, 0f, 0f, 3, drawn = true, takes = true, where = Where.OVER_KEYS))
    }

    @Test
    fun aFingerItDidNotTakeQuietsItAndRunsAWaitingTap() {
        val o = owner()
        o.arriving(Edge.DOWN, 1)
        assertTrue("a waiting tap runs", o.handedOn(Edge.DOWN, 0, 1000))
        o.arriving(Edge.UP, 1)
        assertFalse("going up runs nothing", o.handedOn(Edge.UP, 0, 1050))
        o.arriving(Edge.DOWN, 1)
        assertEquals(Down.PASS, o.down(1300, 0f, 0f, 0, drawn = true, takes = true, where = Where.OVER_KEYS))
        assertEquals(Down.COUNT, o.down(1350, 0f, 0f, 0, drawn = true, takes = true, where = Where.OVER_KEYS))
    }

    @Test
    fun itsOwnFingerGoingUpIsNoOtherAndEndsTheTouch() {
        val o = owner()
        o.arriving(Edge.DOWN, 1)
        assertEquals(Down.COUNT, o.down(1000, 0f, 0f, 0, drawn = true, takes = true, where = Where.ABOVE))
        assertFalse(o.handedOn(Edge.DOWN, 0, 1000))
        o.arriving(Edge.MOVE, 1)
        assertFalse(o.handedOn(Edge.MOVE, PetTouchOwner.NONE, 1100))
        o.arriving(Edge.UP, 1)
        assertFalse(o.handedOn(Edge.UP, 0, 1200))
        assertEquals(PetTouchOwner.NONE, o.finger)
        assertEquals(0, o.fingers)
        o.arriving(Edge.DOWN, 1)
        assertEquals("not quieted by its own", Down.COUNT, o.down(1250, 0f, 0f, 0, drawn = true, takes = true, where = Where.ABOVE))
    }

    @Test
    fun anotherFingerDownMakesATouchOnItNone() {
        val o = owner()
        o.arriving(Edge.DOWN, 1)
        o.handedOn(Edge.DOWN, 0, 0)
        o.arriving(Edge.POINTER_DOWN, 2)
        assertEquals(2, o.fingers)
        assertEquals(Down.PASS, o.down(1000, 0f, 0f, 1, drawn = true, takes = true, where = Where.OVER_KEYS))
        assertEquals(Down.KEEP, o.down(1000, 0f, 0f, 1, drawn = true, takes = true, where = Where.ABOVE))
        o.arriving(Edge.POINTER_UP, 2)
        assertEquals(1, o.fingers)
        assertFalse(o.handedOn(Edge.POINTER_UP, 1, 1100))
        assertEquals(PetTouchOwner.NONE, o.finger)
        o.arriving(Edge.CANCEL, 1)
        assertEquals(0, o.fingers)
    }

    @Test
    fun aTouchThatNeverEndedIsForgottenAtTheNextDownOrACancel() {
        val o = owner()
        o.arriving(Edge.DOWN, 1)
        o.down(1000, 0f, 0f, 0, drawn = true, takes = true, where = Where.ABOVE)
        assertEquals(0, o.finger)
        o.arriving(Edge.DOWN, 1)
        assertEquals(PetTouchOwner.NONE, o.finger)
        assertTrue("now another's", o.handedOn(Edge.DOWN, 0, 5000))
        o.down(9000, 0f, 0f, 0, drawn = true, takes = true, where = Where.ABOVE)
        o.arriving(Edge.CANCEL, 1)
        o.handedOn(Edge.CANCEL, PetTouchOwner.NONE, 9100)
        assertEquals(PetTouchOwner.NONE, o.finger)
    }

    @Test
    fun keysItsOwnCommandTypesAreNoTyping() {
        val o = owner()
        val ran = o.running { o.key(1000) }
        assertFalse(ran)
        o.arriving(Edge.DOWN, 1)
        assertEquals("not quieted", Down.COUNT, o.down(1100, 0f, 0f, 0, drawn = true, takes = true, where = Where.OVER_KEYS))
        o.tap(0, 1200)
        assertTrue("after it, keys are typing again", o.key(2000))
    }
}

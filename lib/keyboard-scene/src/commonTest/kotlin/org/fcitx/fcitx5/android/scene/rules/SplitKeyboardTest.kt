/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class SplitKeyboardTest {

    @Test
    fun theOtherBoardsGoToASideOnlyWhileTheLettersSplit() {
        val dock = SplitKeyboard.Dock.RIGHT
        assertEquals(dock, SplitKeyboard.side(dock, splitting = true, lettersShown = false, widthDp = 851))
        assertEquals(SplitKeyboard.Dock.LEFT, SplitKeyboard.side(SplitKeyboard.Dock.LEFT, splitting = true, lettersShown = false, widthDp = 851))
        assertEquals(null, SplitKeyboard.side(dock, splitting = true, lettersShown = true, widthDp = 851))
        assertEquals(null, SplitKeyboard.side(dock, splitting = false, lettersShown = false, widthDp = 851))
        assertEquals(null, SplitKeyboard.side(SplitKeyboard.Dock.FULL, splitting = true, lettersShown = false, widthDp = 851))
    }

    @Test
    fun theLayoutsPickersAndClipboardDockAndVoiceEditingAndTheLettersDoNot() {
        for (letters in listOf(true, false)) {
            assertTrue(SplitKeyboard.docks(SplitKeyboard.Window.OTHER_LAYOUT, lettersLast = letters))
            assertTrue(SplitKeyboard.docks(SplitKeyboard.Window.PICKER, lettersLast = letters))
            assertTrue(SplitKeyboard.docks(SplitKeyboard.Window.CLIPBOARD, lettersLast = letters))
            assertFalse(SplitKeyboard.docks(SplitKeyboard.Window.LETTERS, lettersLast = letters))
            // voice, editing, the status area
            assertFalse(SplitKeyboard.docks(SplitKeyboard.Window.OTHER, lettersLast = letters))
        }
    }

    @Test
    fun theExpandedCandidatesGoAsTheBoardTheyAreOpenedFrom() {
        assertFalse(SplitKeyboard.docks(SplitKeyboard.Window.EXPANDED_CANDIDATES, lettersLast = true))
        assertTrue(SplitKeyboard.docks(SplitKeyboard.Window.EXPANDED_CANDIDATES, lettersLast = false))
    }

    @Test
    fun aBoardGoesToASideOnlyWithRoomBesideIt() {
        val dock = SplitKeyboard.Dock.RIGHT
        // a phone upright split all the same: 320 of 360 dp at a side would leave a strip of nothing
        assertEquals(null, SplitKeyboard.side(dock, splitting = true, lettersShown = false, widthDp = 360))
        assertEquals(null, SplitKeyboard.side(dock, splitting = true, lettersShown = false, widthDp = 439))
        assertEquals(dock, SplitKeyboard.side(dock, splitting = true, lettersShown = false, widthDp = 440))
    }

    @Test
    fun aBoardAtASideIsOneThumbsWide() {
        // a phone on its side: about a phone's width upright
        assertEquals(357, SplitKeyboard.dockWidth(851))
        // a small one, and a tablet: within the bounds
        assertEquals(SplitKeyboard.DOCK_MIN_DP, SplitKeyboard.dockWidth(640))
        assertEquals(SplitKeyboard.DOCK_MAX_DP, SplitKeyboard.dockWidth(1280))
        // never wider than the keyboard
        assertEquals(300, SplitKeyboard.dockWidth(300))
    }

    @Test
    fun oneHandedEveryBoardGoesToItsSideTillTheLettersSplit() {
        val right = SplitKeyboard.Dock.RIGHT
        val left = SplitKeyboard.Dock.LEFT
        val full = SplitKeyboard.Dock.FULL
        // a phone upright: four fifths of it, the letters too
        assertEquals(SplitKeyboard.Placement(right, 288), SplitKeyboard.placement(right, left, splitting = false, lettersShown = true, widthDp = 360))
        assertEquals(SplitKeyboard.Placement(left, 288), SplitKeyboard.placement(left, right, splitting = false, lettersShown = false, widthDp = 360))
        // a tablet upright: a phone's width
        assertEquals(SplitKeyboard.Placement(left, SplitKeyboard.DOCK_MAX_DP), SplitKeyboard.placement(left, full, false, true, 800))
        assertNull(SplitKeyboard.placement(full, right, splitting = false, lettersShown = false, widthDp = 360))
        // 20% of 250 dp is 50, under a side button: the whole width; 280 leaves 56, just enough
        assertNull(SplitKeyboard.placement(right, full, splitting = false, lettersShown = true, widthDp = 250))
        assertEquals(SplitKeyboard.Placement(right, 224), SplitKeyboard.placement(right, full, false, true, 280))
        // split, the letters take the width, the other boards go as the split's setting says
        assertNull(SplitKeyboard.placement(left, right, splitting = true, lettersShown = true, widthDp = 800))
        assertEquals(SplitKeyboard.Placement(right, SplitKeyboard.dockWidth(800)), SplitKeyboard.placement(left, right, true, false, 800))
        assertNull(SplitKeyboard.placement(left, full, splitting = true, lettersShown = false, widthDp = 800))
    }
}

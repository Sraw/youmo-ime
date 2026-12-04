/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.theme

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class NavbarTintTest {

    @Test
    @Uat("ST-261")
    fun theSystemPaintsTheBarOnOneUi7OrWhereTheKeysHaveNoRoomUnderThem() {
        assertTrue(NavbarTint.systemPaints(35, oneUi = true, barShown = true, barRoomUnderKeys = true))
        assertFalse("One UI 6 lets the keys draw under it", NavbarTint.systemPaints(34, oneUi = true, barShown = true, barRoomUnderKeys = true))
        // any maker's: the bar shown, the window not under it
        assertTrue(NavbarTint.systemPaints(34, oneUi = false, barShown = true, barRoomUnderKeys = false))
        assertTrue(NavbarTint.systemPaints(36, oneUi = false, barShown = true, barRoomUnderKeys = false))
        assertFalse(NavbarTint.systemPaints(36, oneUi = false, barShown = true, barRoomUnderKeys = true))
        // no bar (gestures hidden): nothing to paint
        assertFalse(NavbarTint.systemPaints(34, oneUi = false, barShown = false, barRoomUnderKeys = false))
    }

    @Test
    @Uat("ST-261")
    fun theThemesOwnColourWinsThenThePicturesBottomRowThenTheBoard() {
        val own = 0xff112233.toInt()
        val bottom = 0xffe8e9ed.toInt()
        val background = 0xff202020.toInt()
        val board = 0xffeeeff3.toInt()
        assertEquals(own, NavbarTint.color(own, picture = true, pictureBottom = bottom, background = background, board = board))
        assertEquals(own, NavbarTint.color(own, picture = false, pictureBottom = null, background = background, board = board))
        assertEquals(bottom, NavbarTint.color(null, picture = true, pictureBottom = bottom, background = background, board = board))
        assertEquals("not read yet", background, NavbarTint.color(null, picture = true, pictureBottom = null, background = background, board = board))
        assertEquals("no picture drawn", board, NavbarTint.color(null, picture = false, pictureBottom = bottom, background = background, board = board))
    }

    @Test
    fun theBottomRowIsTheOneOnTheBoardsEdgeAsCropped() {
        // a picture of the board's shape: its own last row, all of it
        assertEquals(NavbarTint.Row(299, 0, 1080), NavbarTint.bottomRow(1080, 300, 1080, 300))
        // twice as tall as the board's shape: its middle's lower edge (the top and bottom quarters cut)
        assertEquals(NavbarTint.Row(449, 0, 1080), NavbarTint.bottomRow(1080, 600, 1080, 300))
        // twice as wide: the last row, the middle half of the columns
        assertEquals(NavbarTint.Row(299, 540, 1080), NavbarTint.bottomRow(2160, 300, 1080, 300))
        // smaller than the board: scaled up, still a row inside it
        assertEquals(NavbarTint.Row(99, 0, 540), NavbarTint.bottomRow(540, 100, 1080, 200))
    }

    @Test
    fun theAverageWeighsEachPixelByItsAlphaAndTakesTheBrightness() {
        val red = 0xffff0000.toInt()
        val blue = 0xff0000ff.toInt()
        assertEquals(0xff7f007f.toInt(), NavbarTint.average(intArrayOf(red, blue), 100))
        // a see-through pixel adds nothing
        assertEquals(red, NavbarTint.average(intArrayOf(red, 0x000000ff), 100))
        assertEquals("red at half brightness", 0xff7f0000.toInt(), NavbarTint.average(intArrayOf(red), 50))
        assertNull(NavbarTint.average(intArrayOf(0, 0), 100))
        assertNull(NavbarTint.average(intArrayOf(), 100))
    }
}

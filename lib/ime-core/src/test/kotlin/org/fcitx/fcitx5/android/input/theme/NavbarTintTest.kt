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

    private companion object {
        val FILL = 0xffd8dee9.toInt()
    }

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
    fun theThemesOwnColourWinsThenWhatTheKeysEndOn() {
        val own = 0xff112233.toInt()
        val bottom = 0xffe8e9ed.toInt()
        val background = 0xff202020.toInt()
        val board = 0xffeeeff3.toInt()
        fun color(own: Int?, keys: Int?, picture: Boolean, pictureBottom: Int?) =
            NavbarTint.color(own, keys, NavbarTint.base(board = board.takeUnless { picture }, pictureBottom = pictureBottom, background = background))
        assertEquals(own, color(own, null, picture = true, pictureBottom = bottom))
        assertEquals(own, color(own, FILL, picture = true, pictureBottom = bottom))
        assertEquals(own, color(own, null, picture = false, pictureBottom = null))
        // the keys' own fill covers the picture: the bar goes on in it, not in the picture's bottom
        assertEquals(FILL, color(null, FILL, picture = true, pictureBottom = bottom))
        assertEquals(FILL, color(null, FILL, picture = false, pictureBottom = null))
        // the picture seen through the keys
        assertEquals(bottom, color(null, null, picture = true, pictureBottom = bottom))
        assertEquals("not read yet", background, color(null, null, picture = true, pictureBottom = null))
        assertEquals("no picture drawn", board, color(null, null, picture = false, pictureBottom = bottom))
        // a see-through fill over what is under it (alpha 128 of 255), opaque
        assertEquals(0xff7f7f7f.toInt(), color(null, 0x80000000.toInt(), picture = true, pictureBottom = 0xffffffff.toInt()))
        assertEquals(0xff808080.toInt(), color(null, 0x80ffffff.toInt(), picture = true, pictureBottom = 0xff000000.toInt()))
        assertEquals("over the board", 0xff777779.toInt(), color(null, 0x80000000.toInt(), picture = false, pictureBottom = null))
    }

    @Test
    @Uat("ST-261")
    fun underTheKeysTheirFillIsLaidWhereTheBaseDoesNotShowIt() {
        val board = 0xffeeeff3.toInt()
        // over a picture (no board colour), the keys' solid fill: laid under the bar and their padding
        assertEquals(FILL, NavbarTint.underKeys(FILL, board = null))
        assertEquals(FILL, NavbarTint.strip(null, FILL, board = null))
        // the base already that colour, or the picture seen through: nothing laid
        assertNull(NavbarTint.underKeys(board, board))
        assertNull(NavbarTint.strip(null, board, board))
        assertNull(NavbarTint.strip(null, null, board = null))
        // the theme's own colour in the bar's room, the padding still the keys'
        assertEquals(0xff654321.toInt(), NavbarTint.strip(0xff654321.toInt(), FILL, board = null))
        assertEquals(FILL, NavbarTint.underKeys(FILL, board))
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

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

import org.fcitx.fcitx5.android.scene.rules.ScreenShape.Caps
import org.fcitx.fcitx5.android.scene.rules.ScreenShape.ScreenClass
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.Area
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.AreaKind
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.Dock
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.Placement
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.Wide
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard.WideSide
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Rust's scene/tests/wide_side.rs holds the same answers. */
class WideSideTest {

    @Test
    fun theShortSideFrom600DpIsLargeWithCaps() {
        assertEquals(ScreenClass.LARGE, ScreenShape.screenClass(673, 841, Caps.ALL))
        assertEquals(ScreenClass.LARGE, ScreenShape.screenClass(600, 900, Caps.ALL))
        assertEquals(ScreenClass.PHONE, ScreenShape.screenClass(599, 900, Caps.ALL))
        assertEquals(ScreenClass.LARGE, ScreenShape.screenClass(1280, 800, Caps.ALL))
        assertEquals(ScreenClass.PHONE_TURNED, ScreenShape.screenClass(914, 599, Caps.ALL))
        assertEquals(ScreenClass.PHONE, ScreenShape.screenClass(337, 841, Caps.ALL))
    }

    @Test
    fun noCapsIsNeverLargeAndOneCapIsEnough() {
        assertEquals(ScreenClass.PHONE, ScreenShape.screenClass(834, 1194, Caps.NONE))
        assertEquals(ScreenClass.PHONE_TURNED, ScreenShape.screenClass(1194, 834, Caps.NONE))
        assertEquals(ScreenClass.LARGE, ScreenShape.screenClass(834, 1194, Caps(splits = false, sideZone = true)))
        assertEquals(ScreenClass.LARGE, ScreenShape.screenClass(834, 1194, Caps(splits = true, sideZone = false)))
        assertTrue(ScreenShape.largeShortSide(834, 1194))
        assertFalse(ScreenShape.largeShortSide(599, 1194))
    }

    private fun docked(side: Dock, w: Int) = SplitKeyboard.placement(Dock.FULL, side, true, false, w)

    @Test
    fun aPadTakesTheFarSideWithTheSwapButtonBetween() {
        val w = 673
        val k = SplitKeyboard.dockWidth(w)
        val pad = minOf(k, w - k - SplitKeyboard.SWAP_DP)
        assertEquals(Wide(w - k, Area(AreaKind.PAD, 0, pad)), SplitKeyboard.wide(WideSide.PAD, docked(Dock.RIGHT, w), true, w))
        assertEquals(Wide(0, Area(AreaKind.PAD, w - pad, pad)), SplitKeyboard.wide(WideSide.PAD, docked(Dock.LEFT, w), true, w))
        val tablet = SplitKeyboard.wide(WideSide.PAD, docked(Dock.RIGHT, 1280), true, 1280)
        assertEquals(SplitKeyboard.DOCK_MAX_DP, tablet?.area?.widthDp)
        assertNull(SplitKeyboard.wide(WideSide.PAD, docked(Dock.RIGHT, w), false, w))
    }

    @Test
    fun columnsCentreTheKeyboardAndItsPanels() {
        val w = 673
        val k = SplitKeyboard.dockWidth(w)
        val c = (k * SplitKeyboard.COLUMN_SHARE).toInt()
        val x = (w - k - 2 * c) / 2
        assertEquals(
            Wide(x + c, Area(AreaKind.COLUMNS, x, k + 2 * c)),
            SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, w), true, w),
        )
        assertEquals(Wide((w - k) / 2, null), SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.RIGHT, w), false, w))
    }

    @Test
    fun aPhoneOnItsSideHasTheAreaTooWhereThereIsRoom() {
        val k = SplitKeyboard.dockWidth(780)
        assertEquals(Area(AreaKind.PAD, 780 - k, k), SplitKeyboard.wide(WideSide.PAD, docked(Dock.LEFT, 780), true, 780)?.area)
        assertEquals(AreaKind.COLUMNS, SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, 780), true, 780)?.area?.kind)
        assertNotNull(SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, 448), true, 448))
        assertNull(SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, 447), true, 447))
        assertNull(SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, 447), false, 447))
    }

    @Test
    fun noneFullOneHandedAndFloatingKeepTodays() {
        val w = 914
        assertNull(SplitKeyboard.wide(WideSide.NONE, docked(Dock.RIGHT, w), true, w))
        assertNull(SplitKeyboard.wide(WideSide.PAD, docked(Dock.FULL, w), true, w))
        assertNull(SplitKeyboard.wide(WideSide.PAD, null, true, w))
    }

    @Test
    fun aPadTooNarrowForItsKeysIsNotDrawn() {
        assertNotNull(SplitKeyboard.wide(WideSide.PAD, docked(Dock.RIGHT, 600), true, 600))
        val p = Placement(Dock.RIGHT, SplitKeyboard.dockWidth(480))
        assertNull(SplitKeyboard.wide(WideSide.PAD, p, true, 480))
    }

    @Test
    fun noSideKeyGoesUnderACutout() {
        val w = 851
        val k = SplitKeyboard.dockWidth(w)
        val left = SplitKeyboard.wide(WideSide.PAD, docked(Dock.LEFT, w), true, w, 56 to 30)!!
        assertEquals(0 to w - 30, left.boardXDp to left.area!!.let { it.xDp + it.widthDp })
        val right = SplitKeyboard.wide(WideSide.PAD, docked(Dock.RIGHT, w), true, w, 56 to 30)!!
        assertEquals(w - k to 56, right.boardXDp to right.area!!.xDp)
        val columns = SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, w), true, w, 56 to 30)!!.area!!
        assertEquals(56 + (w - 86 - columns.widthDp) / 2, columns.xDp)
        assertNull(SplitKeyboard.wide(WideSide.COLUMNS, docked(Dock.LEFT, 448), true, 448, 1 to 0))
    }
}

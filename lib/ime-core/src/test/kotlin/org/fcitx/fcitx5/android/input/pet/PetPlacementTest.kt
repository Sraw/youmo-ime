/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Above
import org.fcitx.fcitx5.android.input.pet.PetPlacement.BarEnd
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Dock
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Theme
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * At 3 px a dp: a 56 dp pet is 168 px, sinking at most 96 px; the keyboard's top at 1500 of a 2340 px high portrait screen,
 * the bar's end buttons 120 px wide.
 */
class PetPlacementTest {

    private val keys = Box(0, 1500, 1080, 2340)
    private val roomTop = 80
    private val size = 168
    private val sink = 96
    private val dock = Dock(0, 1080, 120, 12)
    private fun place(theme: Theme = Theme(false, 0, 0), spot: Spot? = null, keys: Box = this.keys, roomTop: Int = this.roomTop, ltr: Boolean = true, dock: Dock = this.dock) =
        PetPlacement.place(keys, roomTop, size, theme, spot, sink, ltr, dock)

    @Test
    fun theThemesEndsAndSink() {
        assertEquals(Above(912, 1332, 0, null), place())
        assertEquals(Above(24, 1332, 0, null), place(Theme(true, 24, 0)))
        // right to left: start is the right
        assertEquals(Above(888, 1332, 0, null), place(Theme(true, 24, 0), ltr = false))
        // sunk: the feet in the bar, just inside its end button, the words leaving it room on its side
        assertEquals(Above(786, 1428, 96, false), place(Theme(false, 0, 96)))
        assertEquals(Above(126, 1428, 96, true), place(Theme(true, 0, 200)))
        // pushed past the keys' edge: kept on them
        assertEquals(Above(0, 1332, 0, null), place(Theme(true, -96, 0)))
    }

    @Test
    fun sunkWhereverItWasItStandsInsideTheEndButton() {
        // 16 dp in from the end, or dragged short of it: the same place, so the words' room is its own width
        assertEquals(Above(786, 1404, 72, false), place(Theme(false, 48, 72)))
        assertEquals(Above(786, 1380, 48, false), place(spot = Spot(0.9, -0.5)))
        assertEquals(Above(126, 1380, 48, true), place(spot = Spot(0.1, -0.5)))
        // right to left, the theme's end is the left
        assertEquals(Above(126, 1428, 96, true), place(Theme(false, 0, 96), ltr = false))
        // one-handed: the bar wider than the keys, the pet by the bar's own end
        assertEquals(Above(786, 1428, 96, false), place(Theme(false, 0, 96), keys = Box(240, 1500, 900, 2340)))
        // a bar too narrow for both ends' buttons and the pet: it stands on the keys
        assertEquals(Above(912, 1332, 0, null), place(Theme(false, 0, 96), dock = Dock(0, 590, 120, 12)))
    }

    @Test
    fun oneHandedOrFloatingOverItsOwnKeys() {
        val oneHanded = Box(240, 1500, 1080, 2340)
        assertEquals(Above(240, 1332, 0, null), place(Theme(true, 0, 0), keys = oneHanded))
        val floating = Box(90, 1200, 990, 1900)
        assertEquals(Above(822, 1032, 0, null), place(keys = floating))
    }

    @Test
    fun shortOfRoomOrNotAllowedItGoesToTheBarsEnd() {
        // landscape: 161 dp above a 232 dp keyboard, under four times 56 dp
        val land = Box(0, 483, 2553, 1179)
        assertEquals(BarEnd(false), place(keys = land, roomTop = 0))
        assertEquals(BarEnd(true), place(Theme(true, 0, 0), keys = land, roomTop = 0))
        // sunk, it sticks out less: 72 dp × 4 fits in 161
        assertTrue(place(Theme(false, 0, 96), keys = land, roomTop = 0) is Above)
        // a dragged one by its half
        assertEquals(BarEnd(true), place(spot = Spot(0.3, 0.5), keys = land, roomTop = 0))
        assertEquals(BarEnd(false), place(spot = Spot(0.5, 0.5), keys = land, roomTop = 0))
        // exactly four times is room enough
        assertTrue(place(keys = Box(0, 672, 1080, 1500), roomTop = 0) is Above)
    }

    @Test
    fun aSpotIsSharesOfTheRange() {
        assertEquals(Above(456, 1332, 0, null), place(spot = Spot(0.5, 0.0)))
        // the top of the room: 1500 − 80 − 168 = 1252 px up at most
        assertEquals(Above(0, 80, 0, null), place(spot = Spot(0.0, 1.0)))
        assertEquals(Above(912, 706, 0, null), place(spot = Spot(1.0, 0.5)))
        assertEquals(Above(786, 1428, 96, false), place(spot = Spot(1.0, -1.0)))
        // sinking only at the ends
        assertEquals(Above(456, 1332, 0, null), place(spot = Spot(0.5, -1.0)))
        // a taller keyboard since: clamped under the status bar, the share kept
        assertEquals(Above(0, 80, 0, null), place(spot = Spot(0.0, 1.0), keys = Box(0, 900, 1080, 2340)))
    }

    @Test
    fun letGoItSnapsToTheTopAndTheSides() {
        fun spot(left: Int, top: Int) = PetPlacement.spot(keys, roomTop, size, left, top, sink, snap = 36)
        assertEquals(Spot(0.0, 0.0), spot(30, 1300))
        assertEquals(Spot(1.0, 0.0), spot(890, 1320))
        assertEquals(Spot(0.5, 0.0), spot(456, 1332))
        val up = spot(456, 1000)
        assertEquals(332.0 / 1252, up.y, 1e-9)
        // sunk at the right end, the most; in the middle, back on the top
        assertEquals(Spot(1.0, -1.0), spot(912, 1500))
        assertEquals(Spot(1.0, -0.5), spot(912, 1380))
        assertEquals(Spot(0.5, 0.0), spot(456, 1450))
        // past the room: the nearest place there is
        assertEquals(Spot(1.0, 1.0), spot(2000, -500))
        val (l, t) = PetPlacement.dragged(keys, roomTop, size, -50, 1700, sink)
        assertEquals(0 to 1428, l to t)
    }

    @Test
    fun nudgedATenthAtATime() {
        assertEquals(0.6, PetPlacement.nudged(keys, size, Spot(0.5, 0.0), 1, 0)!!.x, 1e-9)
        assertEquals(0.1, PetPlacement.nudged(keys, size, Spot(0.0, 0.0), 0, 1)!!.y, 1e-9)
        assertNull(PetPlacement.nudged(keys, size, Spot(1.0, 0.5), 1, 0))
        // down past the top: only at an end
        assertNull(PetPlacement.nudged(keys, size, Spot(0.5, 0.0), 0, -1))
        assertEquals(-0.1, PetPlacement.nudged(keys, size, Spot(0.0, 0.0), 0, -1)!!.y, 1e-9)
        assertEquals(Spot(1.0, 0.0), PetPlacement.spotOf(keys, roomTop, size, Above(912, 1332, 0, null), sink))
    }

    @Test
    fun theCursorUnderThePet() {
        val pet = Box(912, 1332, 1080, 1500)
        assertTrue(PetPlacement.covers(pet, 1000f, 1400f, 1450f))
        assertFalse(PetPlacement.covers(pet, 800f, 1400f, 1450f))
        assertFalse(PetPlacement.covers(pet, 1000f, 1200f, 1300f))
    }
}

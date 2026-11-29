/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetPlacement.Spot
import org.fcitx.fcitx5.android.input.pet.PetSpotStore.Where
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** `pet_actions` and `pet_spots`: read back as written, what this version cannot read kept, a later version's never written over. */
class PetStoresTest {

    // contract: the pet_actions text installed versions wrote, which a later version must read back
    @Test
    fun actionsWrittenAndReadBack() {
        val s = PetActionStore.Empty.with(Gesture.TAP, KeyCommand.Clipboard).with(Gesture.SWIPE, KeyCommand.Emoji)
        assertEquals("@1\ntap\tclipboard\nswipe\temoji", s.serialize())
        val back = PetActionStore.parse(s.serialize())
        assertEquals(s, back)
        assertEquals(KeyCommand.Clipboard, back[Gesture.TAP])
        assertNull(back[Gesture.DOUBLE])
        assertEquals("@1\nswipe\temoji", back.with(Gesture.TAP, null).serialize())
        assertTrue(PetActionStore.parse("").isEmpty)
        assertTrue(PetActionStore.parse(null).isEmpty)
    }

    @Test
    fun actionsOfALaterVersionKept() {
        val later = PetActionStore.parse("@1\ntap\tsummon_cat\nwiggle\tclipboard\ndouble\tswipe_select")
        assertNull(later[Gesture.TAP])
        assertNull(later[Gesture.DOUBLE])
        assertTrue(later.isEmpty)
        assertEquals("@1\ntap\tsummon_cat\nwiggle\tclipboard\ndouble\tswipe_select\nswipe\tvoice", later.with(Gesture.SWIPE, KeyCommand.Voice).serialize())
        val newer = PetActionStore.parse("@2\ntap: clipboard")
        assertTrue(newer.newer)
        assertEquals("@2\ntap: clipboard", newer.with(Gesture.TAP, KeyCommand.Emoji).serialize())
        // two later versions' texts are two stores, as each is written back as it was
        assertEquals(newer, PetActionStore.parse("@2\ntap: clipboard"))
        assertNotEquals(newer, PetActionStore.parse("@2\ntap: emoji"))
        assertNotEquals(PetSpotStore.parse("@9\na"), PetSpotStore.parse("@9\nb"))
    }

    @Test
    fun theCommandsOfferedPanelsFirstClearLast() {
        val o = PetActionStore.OFFERED
        assertEquals(listOf(KeyCommand.Clipboard, KeyCommand.QuickInput, KeyCommand.Emoji, KeyCommand.Voice), o.take(4))
        assertEquals(KeyCommand.Clear, o.last())
        assertFalse(KeyCommand.SwipeSelect in o)
        assertTrue(o.none { it.stroke != null })
        assertEquals(o.size, o.toSet().size)
    }

    // contract: the pet_spots text installed versions wrote, which a later version must read back
    @Test
    fun spotsWrittenAndReadBack() {
        val port = Where(landscape = false, floating = false)
        val land = Where(landscape = true, floating = true)
        val s = PetSpotStore.Empty.with(port, Spot(0.25, -0.5)).with(land, Spot(1.0 / 3, 0.0))
        assertEquals("@1\nport-docked\t0.25\t-0.5\nland-floating\t0.3333\t0.0", s.serialize())
        val back = PetSpotStore.parse(s.serialize())
        assertEquals(Spot(0.25, -0.5), back[port])
        assertEquals(0.3333, back[land]!!.x, 1e-9)
        assertNull(back[Where(landscape = false, floating = true)])
        assertTrue(back.cleared().isEmpty)
        assertEquals(PetSpotStore.Empty, PetSpotStore.parse("nonsense"))
    }

    @Test
    fun spotsOutOfRangeClampedUnreadKept() {
        val s = PetSpotStore.parse("@1\nport-docked\t7\t-3\nland-docked\tx\t0\nport-split\t0.1\t0.2")
        assertEquals(Spot(1.0, -1.0), s[Where(false, false)])
        assertNull(s[Where(true, false)])
        assertEquals("@1\nport-docked\t7\t-3\nland-docked\tx\t0\nport-split\t0.1\t0.2", s.serialize())
        val newer = PetSpotStore.parse("@9\nwhatever")
        assertTrue(newer.newer)
        assertNull(newer[Where(false, false)])
        assertEquals("@9\nwhatever", newer.with(Where(false, false), Spot(0.0, 0.0)).cleared().serialize())
    }
}

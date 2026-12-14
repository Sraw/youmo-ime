/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.Resized.Fate
import org.fcitx.fcitx5.android.input.Resized.Part
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ResizedTest {

    // board/src/resized.rs's the_code_and_its_page_stay_touches_go_overlays_close, row for row
    @Test
    fun theCodeAndItsPageStayTouchesGoOverlaysClose() {
        val rust = listOf(
            Part.CODE to Fate.KEPT,
            Part.CANDIDATE_PAGE to Fate.KEPT,
            Part.LEARNING to Fate.KEPT,
            Part.HELD_KEY to Fate.CANCELLED,
            Part.LONG_PRESS_POPUP to Fate.CANCELLED,
            Part.GLIDE to Fate.CANCELLED,
            Part.STROKE to Fate.CANCELLED,
            Part.SPACE_CURSOR to Fate.CANCELLED,
            Part.CANDIDATE_MENU to Fate.CLOSED,
            Part.EXPANDED_CANDIDATES to Fate.CLOSED,
            Part.EMOJI_TONES to Fate.CLOSED,
        )
        assertEquals(rust, Part.entries.map { it to it.fate })
        assertFalse(ViewRebuild.RESIZED.endsComposition)
    }

    @Test
    fun onlyASizeChangeIsAResize() {
        val size = 0x400 or 0x800
        val ignored = 0x10
        assertTrue(Resized.only(0x400, size, ignored))
        assertTrue(Resized.only(0x400 or 0x10, size, ignored))
        assertFalse("the keyboard alone resized nothing", Resized.only(0x10, size, ignored))
        assertFalse("a size and a density", Resized.only(0x400 or 0x1000, size, ignored))
        assertFalse(Resized.only(0, size, ignored))
    }
}

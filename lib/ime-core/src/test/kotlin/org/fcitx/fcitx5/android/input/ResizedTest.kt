/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.Resized.Fate
import org.fcitx.fcitx5.android.input.Resized.Part
import org.fcitx.fcitx5.android.input.editing.ContextMemory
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

    @Test
    fun theSameFieldStartedSoonAfterKeepsItsCodeAnotherDropsIt() {
        val kept = Resized.Kept(withinMs = 1000)
        kept.resized("a", composing = true, now = 0)
        assertTrue("onFinishInputView", kept.finishing(300))
        assertTrue("onFinishInput", kept.finishing(310))
        assertEquals(Resized.Kept.Start.KEEP, kept.started("a", 320))
        assertTrue("the keyboard hidden and shown again as the screen settles", kept.finishing(400))
        assertEquals(Resized.Kept.Start.KEEP, kept.started("a", 410))
        assertEquals("past the time", Resized.Kept.Start.NONE, kept.started("a", 1001))

        kept.resized("a", composing = true, now = 0)
        assertTrue(kept.finishing(300))
        assertEquals("another field: the focus out left out done now", Resized.Kept.Start.DROP, kept.started("b", 320))
        assertEquals(Resized.Kept.Start.NONE, kept.started("a", 330))

        kept.resized("a", composing = true, now = 0)
        assertFalse("too late: an ordinary finish", kept.finishing(1001))
        assertEquals(Resized.Kept.Start.NONE, kept.started("a", 1002))

        kept.resized("a", composing = true, now = 0)
        assertEquals("restarted in place, no finish", Resized.Kept.Start.KEEP, kept.started("a", 200))
        assertEquals("another field restarted: nothing was left out", Resized.Kept.Start.NONE, kept.started("b", 300))

        kept.resized("a", composing = true, now = 0)
        assertTrue(kept.finishing(300))
        assertEquals("kept past the time, then another field: still dropped", Resized.Kept.Start.DROP, kept.started("b", 5000))

        kept.resized("a", composing = false, now = 0)
        assertFalse("nothing typed: nothing kept", kept.finishing(10))
    }

    // the service's key: a page's fields share the browser view's id and type, told apart by name and hint
    @Test
    fun aFieldOfTheSamePageIsAnotherField() {
        val search = ContextMemory.field("com.android.chrome", 7, 1, null, "搜索")
        val name = ContextMemory.field("com.android.chrome", 7, 1, null, "姓名")
        val named = ContextMemory.field("com.android.chrome", 7, 1, "q", "搜索")
        val kept = Resized.Kept(withinMs = 2000)
        for (other in listOf(name, named)) {
            kept.resized(search, composing = true, now = 0)
            assertTrue(kept.finishing(300))
            assertEquals("not carried over to $other", Resized.Kept.Start.DROP, kept.started(other, 320))
        }
        kept.resized(search, composing = true, now = 0)
        assertEquals(Resized.Kept.Start.KEEP, kept.started(ContextMemory.field("com.android.chrome", 7, 1, null, "搜索"), 320))
    }
}

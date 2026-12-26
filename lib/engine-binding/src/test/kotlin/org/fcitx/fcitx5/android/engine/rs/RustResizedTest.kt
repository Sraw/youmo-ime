/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.RustResizeKept.Start
import org.fcitx.fcitx5.android.input.editing.FieldWritten
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// the service's rules through the door, against board/src/resized.rs's and keyboard_style.rs's own tests, step for step
class RustResizedTest {

    @Test
    fun theSameFieldStartedSoonAfterKeepsItsCodeAnotherDropsIt() {
        val kept = RustResizeKept(withinMs = 1000)
        kept.resized("a", composing = true, now = 0)
        assertTrue("onFinishInputView", kept.finishing(300))
        assertTrue("onFinishInput", kept.finishing(310))
        assertEquals(Start.KEEP, kept.started("a", 320))
        assertTrue("the keyboard hidden and shown again as the screen settles", kept.finishing(400))
        assertEquals(Start.KEEP, kept.started("a", 410))
        assertEquals("past the time", Start.NONE, kept.started("a", 1001))

        kept.resized("a", composing = true, now = 0)
        assertTrue(kept.finishing(300))
        assertEquals("another field: the focus out left out done now", Start.DROP, kept.started("b", 320))
        assertEquals(Start.NONE, kept.started("a", 330))

        kept.resized("a", composing = true, now = 0)
        assertFalse("too late: an ordinary finish", kept.finishing(1001))
        assertEquals(Start.NONE, kept.started("a", 1002))

        kept.resized("a", composing = true, now = 0)
        assertEquals("restarted in place, no finish", Start.KEEP, kept.started("a", 200))
        assertEquals("another field restarted: nothing was left out", Start.NONE, kept.started("b", 300))

        kept.resized("a", composing = true, now = 0)
        assertTrue(kept.finishing(300))
        assertEquals("kept past the time, then another field: still dropped", Start.DROP, kept.started("b", 5000))

        kept.resized("a", composing = false, now = 0)
        assertFalse("nothing typed: nothing kept", kept.finishing(10))
    }

    // a fold told twice, the second with no field: the code still waits for its field
    @Test
    fun aResizeWithNoFieldWhileHeldKeepsTheCodeForTheField() {
        val kept = RustResizeKept(withinMs = 2000)
        kept.resized("a", composing = true, now = 0)
        assertTrue(kept.finishing(300))
        kept.resized(null, composing = true, now = 400)
        assertEquals(Start.KEEP, kept.started("a", 2300))
    }

    // the service's key: a page's fields share the browser view's id and type, told apart by name and hint
    @Test
    fun aFieldOfTheSamePageIsAnotherField() {
        val search = FieldWritten.field("com.android.chrome", 7, 1, null, "搜索")
        val name = FieldWritten.field("com.android.chrome", 7, 1, null, "姓名")
        val named = FieldWritten.field("com.android.chrome", 7, 1, "q", "搜索")
        val kept = RustResizeKept(withinMs = 2000)
        for (other in listOf(name, named)) {
            kept.resized(search, composing = true, now = 0)
            assertTrue(kept.finishing(300))
            assertEquals("not carried over to $other", Start.DROP, kept.started(other, 320))
        }
        kept.resized(search, composing = true, now = 0)
        assertEquals(Start.KEEP, kept.started(FieldWritten.field("com.android.chrome", 7, 1, null, "搜索"), 320))
    }

    @Test
    fun theDockIsOfferedWhereEitherShapeSplits() {
        val phone = (false to 393) to (true to 851)
        val offered = { portrait: Pair<String, String>, turned: Pair<String, String>, screens: Pair<Pair<Boolean, Int>, Pair<Boolean, Int>> ->
            RustKeyboardStyles.splitDockOffered(portrait, turned, screens.first, screens.second, "", emptyList())
        }
        assertTrue("a phone on its side splits", offered("" to "", "" to "", phone))
        assertFalse(offered("" to "", "NORMAL" to "NORMAL", phone))
        assertTrue("floating over split", offered("" to "", "FLOATING" to "SPLIT", phone))
        assertFalse("too narrow either way", offered("" to "", "" to "", (false to 320) to (true to 560)))
        assertFalse("a tablet shows 横屏's alone", offered("" to "", "NORMAL" to "NORMAL", (true to 800) to (true to 1280)))
        assertTrue(offered("" to "", "" to "", (true to 800) to (true to 1280)))
    }

    @Test
    fun aBoardOfItsOwnStyle() {
        val normal = RustKeyboardStyles.General("NORMAL", "NORMAL", landscape = true, widthDp = 851)
        val boards = RustKeyboardStyles.with("", landscape = true, board = "nine", splits = true, users = emptyList())
        assertTrue(RustKeyboardStyles.splits(normal, boards, "nine"))
        assertFalse(RustKeyboardStyles.splits(normal, boards, "qwerty"))
        assertFalse(RustKeyboardStyles.splits(normal.copy(landscape = false), boards, "nine"))
        assertEquals(listOf(true, null), listOf("nine", "k14").map { RustKeyboardStyles.own(boards, landscape = true, board = it) })
        assertEquals("", RustKeyboardStyles.with(boards, landscape = true, board = "nine", splits = null, users = emptyList()))
        val mine = RustKeyboardStyles.with("", landscape = true, board = "mine", splits = true, users = listOf("other", "mine"))
        assertEquals("landscape SPLIT mine", mine)
        assertEquals("a layout gone", "landscape SPLIT nine", RustKeyboardStyles.with(mine, landscape = true, board = "nine", splits = true, users = listOf("other")))
        assertEquals(RustKeyboardStyles.madeWith(normal, ""), RustKeyboardStyles.madeWith(normal.copy(style = "ONE_HANDED"), ""))
    }
}

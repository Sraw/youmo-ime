/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** policy_door.rs's op 29 through [RustQuickSwitch]: the state crossing both ways keeps the board crate's answers. */
class RustQuickSwitchTest {
    private val all = listOf("pinyin", "keyboard-us", "wubi")

    @Test
    fun aPauseGoesBackAndPressesCloseTogetherGoOnPastIt() {
        assertTrue(TouchLibrary.loaded)
        val q = RustQuickSwitch("wubi")
        q.changed("pinyin")
        assertEquals("wubi", q.target("pinyin", all, 0, quick = true))
        assertEquals("a target keeps nothing", "wubi", q.target("pinyin", all, 0, quick = true))
        assertEquals("wubi", q.press("pinyin", all, 0, quick = true))
        assertEquals("keyboard-us", q.press("wubi", all, 400, quick = true))
        assertEquals("pinyin", q.previous)
        assertEquals("pinyin", q.press("keyboard-us", all, 800, quick = true))
        assertEquals("wubi", q.previous)
        assertEquals("wubi", q.press("pinyin", all, 60_000, quick = true))
    }

    @Test
    fun aBurstsOwnChangesToldLateLeaveItGoingOn() {
        val q = RustQuickSwitch(null)
        q.changed("pinyin")
        assertEquals("keyboard-us", q.press("pinyin", all, 0, quick = true))
        assertEquals("wubi", q.press("keyboard-us", all, 300, quick = true))
        q.changed("keyboard-us")
        q.changed("wubi")
        assertEquals("pinyin", q.press("wubi", all, 600, quick = true))
    }

    @Test
    fun aPasswordsOwnGoesBackToTheOneOtherFieldsAreOn() {
        val q = RustQuickSwitch("wubi")
        q.changed("pinyin")
        q.fieldPut("keyboard-us")
        val own = q.forPassword()
        assertEquals("pinyin", own.press("keyboard-us", all, 0, quick = true))
        assertEquals("keyboard-us", own.press("pinyin", all, 60_000, quick = true))
        assertEquals("wubi", q.previous)
    }

    @Test
    fun aPreviousNoLongerEnabledIsTheListsNext() {
        val q = RustQuickSwitch("stroke")
        q.changed("pinyin")
        assertEquals("keyboard-us", q.press("pinyin", all, 0, quick = true))
    }

    @Test
    fun offIsTheListAndOneGoesNowhere() {
        val q = RustQuickSwitch("wubi")
        q.changed("pinyin")
        assertEquals("keyboard-us", q.press("pinyin", all, 0, quick = false))
        assertNull(RustQuickSwitch(null).press("pinyin", listOf("pinyin"), 0, quick = true))
        assertNull(RustQuickSwitch("").previous)
    }
}

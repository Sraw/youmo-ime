/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Key
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe.Ways
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class KeySwipeTest {

    private val selectAll = KeyShortcut.Command(KeyCommand.SelectAll)
    private val copy = KeyShortcut.Command(KeyCommand.Copy)
    private val first = SwipeSlot.First
    private val a = Key(char = true, up = first, down = SwipeSlot.of(selectAll))
    private val s = Key(char = true, up = first, down = SwipeSlot.Empty)
    private val space = Key(char = false, up = SwipeSlot.Command(KeyCommand.EditMenu), down = SwipeSlot.Empty)
    private val off = Ways(up = false, down = false)

    // no slot here fills in variables: any time
    private val anyTime = { java.util.Calendar.getInstance() }

    @Test
    fun leftAndRightAreACharacterKeysAndOffByDefault() {
        assertFalse(Ways.Both.sideways)
        val right = Ways(up = false, down = false, right = true)
        assertTrue("0.5's 禁用 is up and down alone", right.allOff)
        assertFalse(right.charsOff)
        assertTrue(Ways.None.charsOff)
        assertEquals("滑行输入 takes the sideways moves", Ways.Both, Ways.effective(up = true, down = true, left = true, right = true, glide = true))
        assertEquals(Ways(up = true, down = false, left = true, right = false), Ways.effective(up = true, down = false, left = true, right = false, glide = false))
    }

    @Test
    fun theWaysAreSaidAsBeforeWithLeftAndRightOff() {
        assertEquals("Ways(up=true, down=false)", Ways(up = true, down = false).toString())
        assertEquals("Ways(up=true, down=false, left=false, right=true)", Ways(up = true, down = false, right = true).toString())
    }
}

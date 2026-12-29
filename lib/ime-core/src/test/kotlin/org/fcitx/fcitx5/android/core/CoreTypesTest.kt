/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CoreTypesTest {

    private val word = CandidateWord("1", "你好", "nǐ hǎo")
    private val entry = InputMethodEntry("pinyin", "拼音", "", "拼", "zh_CN")

    @Test
    fun entriesAndWordsAsTheUiShowsThem() {
        assertEquals("你好 nǐ hǎo", word.textWithComment())
        assertEquals("你好nǐ hǎo", word.copy(spaceBetweenComment = false).textWithComment())
        assertEquals("你好", word.copy(comment = " ").textWithComment())
        assertEquals("拼音", entry.displayName)
        assertEquals("x", InputMethodEntry("x").displayName)
        assertEquals("0x0061", KeySym(0x61).toString())
    }

    @Test
    fun keyStatesCombineAsFcitxsBits() {
        val states = KeyStates(KeyState.Ctrl, KeyState.Alt, KeyState.Meta, KeyState.NumLock, KeyState.CapsLock)
        assertTrue(states.ctrl && states.alt && states.meta && states.numLock && states.capsLock)
        assertFalse(states.shift || states.virtual)
        assertTrue(KeyStates.Virtual.virtual)
        assertEquals(KeyState.Ctrl_Shift.state, (0u + KeyState.Ctrl) + KeyState.Shift)
        assertEquals(KeyState.Ctrl.state, KeyState.Ctrl_Shift.state - KeyState.Shift)
        assertEquals(KeyState.Ctrl.state.toInt(), KeyStates.of(KeyState.Ctrl.state.toInt()).toInt())
        assertEquals(KeyStates.Empty, KeyStates(0u))
    }

    // @Uat("PY-430")
    @Test
    fun aRangeMarkedCutsThePiecesAtItsEnds() {
        val line = TextFormatFlag.Underline.flag
        val lit = line or TextFormatFlag.HighLight.flag
        val code = FormattedText(arrayOf("你", "hao ma"), intArrayOf(0, line), 7)
        assertEquals(
            FormattedText(arrayOf("你", "hao", " ma"), intArrayOf(0, lit, line), 7),
            code.highlighted(1..3)
        )
        assertEquals(FormattedText(arrayOf("你", "hao ma"), intArrayOf(TextFormatFlag.HighLight.flag, line), 7), code.highlighted(0..0))
    }
}

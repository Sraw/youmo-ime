/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.g14
import org.fcitx.fcitx5.android.engine.pinyin.nineSp
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PopupOverridesTest {

    private val preset = arrayOf("1", "Q")

    // whether a long press's item is refused: one code point and internal (any private use) alone
    @Test
    fun anInternalCodeAloneIsRejected() = assertRows(
        "the 14 keys' codes, first and last" to { assertTrue(PopupOverrides.rejects(g14("as")) && PopupOverrides.rejects(g14("zx"))) },
        "the 18 keys' codes, first and last" to { assertTrue(PopupOverrides.rejects("\uF8C0") && PopupOverrides.rejects(String(Character.toChars(NineKeyLetters.G18_BLOCK.last)))) },
        "the nine keys' 双拼's codes" to { assertTrue(PopupOverrides.rejects(nineSp("2")) && PopupOverrides.rejects(nineSp("9"))) },
        "the syllables' codes" to { assertTrue(PopupOverrides.rejects(Keyboard.SYLLABLES.first.toString())) },
        "a tap: supplementary, two chars, one code point" to { assertTrue(PopupOverrides.rejects(String(Character.toChars(Keyboard.TAPS.first)))) },
        // the codes of an earlier build (⒜–⒵, ⒉–⒐), and their neighbours: characters a user may want
        "enclosed letters and digits are text" to {
            for (c in listOf("⒜", "⒵", "⒉", "⒐", "①", "⑴", "⒈", "Ⓐ")) assertFalse(c, PopupOverrides.rejects(c))
        },
        // text of more characters is committed as text: never read as a key
        "a code within text is text" to {
            assertFalse(PopupOverrides.rejects("${g14("as")}x") || PopupOverrides.rejects("a${g14("bn")}") || PopupOverrides.rejects(nineSp("234")))
        },
    )
}

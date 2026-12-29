/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/03-t9.md and uat/06-pinyin.md: the syllable bar the code line's first, then longer first, on the nine, 14 and 18 keys. */
class SyllableOrderUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private class Bar(val why: String, val keys: String, val preedit: String, val bar: List<String>)

    private fun k14(word: String) = word.map(NineKeyLetters.G14::key).joinToString("")

    private fun k18(word: String) = word.map { String(Character.toChars(Keyboard.pinyin18Key(NineKeyLetters.G18.key(it)))) }.joinToString("")

    @Test
    @Uat("T9-78", "PY-167", "PY-168")
    fun theBarListsTheCodeLinesThenTheLongerOnEveryKeyboard() {
        val rows = listOf(
            Bar("nine keys 94664: the code line's zhong, the five-key ones, then three, then two, the initials of 9 last", EngineReplay.nineKeys("94664"), "zhong", listOf("zhong", "xiong", "xin", "yin", "yi", "zi", "xi", "w", "x", "y", "z", "W", "X", "Y", "Z")),
            Bar("nine keys 82424: the code line's ta over the longer tai", EngineReplay.nineKeys("82424"), "ta hai", listOf("ta", "tai", "t", "T", "U", "V")),
            Bar("14 keys ZX UI AS BN", k14("xian"), "xian", listOf("xian", "xuan", "zuan", "xia", "zi", "xu", "xi", "zu", "z", "x", "Z", "X")),
            Bar("18 keys XC IO A BN", k18("xian"), "xian", listOf("xian", "xia", "ci", "xi", "x", "c", "X", "C")),
        )
        assertRows(rows, { it.why }) {
            with(EngineReplay()) {
                type(it.keys)
                assertEquals(it.preedit, preedit)
                assertEquals(it.bar, panel.syllables)
            }
        }
    }

    @Test
    @Uat("T9-79")
    fun aSyllableTakenGoesFirstOfItsLengthOnly() = with(EngineReplay()) {
        type(EngineReplay.nineKeys("94"))
        assertEquals(listOf("yi", "zi", "xi"), panel.syllables.take(3))
        repeat(3) {
            focus("")
            type(EngineReplay.nineKeys("94"))
            syllable("xi")
            pickAt(0)
        }
        focus("")
        type(EngineReplay.nineKeys("94"))
        assertEquals("xi", panel.syllables.first())
        focus("")
        type(EngineReplay.nineKeys("9426"))
        val bar = panel.syllables
        assertEquals(listOf("xiao", "zhao", "xian", "zhan", "xia", "zha", "xi"), bar.take(7))
        assertTrue(bar.toString(), bar.indexOf("xi") < bar.indexOf("yi") && bar.indexOf("xi") < bar.indexOf("zi"))
    }
}

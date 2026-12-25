/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/03-t9.md and 07-shuangpin.md: the bar's capitals, a key's letters, typed one by one into a letter string. */
class ColumnLettersUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun EngineReplay.letters(vararg letters: String) = letters.forEach { syllable(it) }

    @Test
    @Uat("T9-112")
    fun abdIsTypedALetterAtATime() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("223"))
        assertEquals(listOf("A", "B", "C"), panel.syllables.takeLast(3))
        letters("A", "B", "D")
        expectFirst("abd")
        space()
        expectText("abd")
    }

    @Test
    @Uat("T9-113")
    fun ingAndVbAreTypedALetterAtATime() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("464"))
        letters("I", "N", "G")
        expectFirst("ing")
        enter()
        expectText("ing")
        type(EngineReplay.nineKeys("82"))
        letters("V", "B")
        space()
        expectText("ingvb")
    }

    @Test
    @Uat("T9-114")
    fun aLetterGoesBackAndNoneIsLearned() = with(EngineReplay(im = InputMethodCatalog.PINYIN)) {
        type(EngineReplay.nineKeys("223"))
        val first = panel.syllables.first()
        letters("A")
        backspace()
        assertEquals(listOf("A", "B", "C"), panel.syllables.takeLast(3))
        letters("A", "B", "D")
        space()
        expectText("abd")
        type(EngineReplay.nineKeys("223"))
        assertEquals(first, panel.syllables.first())
        assertTrue("$candidates", candidates.first() != "abd")
    }

    @Test
    @Uat("SP-100")
    fun shuangpinsNineKeysTakeLettersOneByOne() =
        with(EngineReplay(settings(EngineSettings(shuangpin = "Xiaohe")), im = InputMethodCatalog.SHUANGPIN)) {
            val nine = NineKeyLetters.NINE_SP
            type("abd".map { nine.key(it) }.joinToString(""))
            letters("A", "B", "D")
            expectFirst("abd")
            space()
            expectText("abd")
            type("hello".map { nine.key(it) }.joinToString(""))
            letters("H")
            assertTrue("${panel.syllables}", "E" in panel.syllables)
        }
}

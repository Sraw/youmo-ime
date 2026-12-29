/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** A grouped keyboard is named in several tables side by side; one left out swallows its codes silently. */
class KeyedKeyboardsTest {

    @Test
    fun theKeyedBlocksAndStrokesZeroDoNotOverlap() {
        // a block grown into the next (a ninth 笔画 key onto its 0) would read the other's codes as its own
        val blocks = with(Keyboard) {
            listOf(PINYIN_NINE, PINYIN_18, SHUANGPIN_14, ZHUYIN_NINE, ZHUYIN_FULL, STROKE_KEYS, STROKE_ZERO..STROKE_ZERO, CHAIZI_U, SHUANGPIN_OWN, TAPS, TAPS_18, PLACES, SHUANGPIN_PLACES, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, SHUANGPIN_TAPS_NINE)
        }
        for ((i, a) in blocks.withIndex()) for (b in blocks.drop(i + 1)) {
            assertTrue("$a $b", a.last < b.first || b.last < a.first)
        }
        assertEquals('0', Keyboard.keyedChar(Keyboard.STROKE_ZERO))
    }

    // @Uat("SP-111")
    @Test
    fun shuangpinsOwnCodesAreReadByItAloneAsTheLayoutsKeys() {
        for (code in NineKeyLetters.CUSTOM_BLOCK) {
            val alone = Keyboard.shuangpinOwnKey(code.toChar())
            assertEquals(code.toChar(), Keyboard.keyedChar(alone))
            val taps = listOf(0f to 0f, 0.5f to 0.5f, 1f to 1f).map { (x, y) -> Keyboard.shuangpinOwnTap(code.toChar(), x, y) }
            taps.forEach { assertEquals(code.toChar(), Keyboard.tappedCode(it)) }
            for (sent in taps + alone) {
                assertEquals(InputMethodCatalog.SHUANGPIN_KEYS_OWN, KeyedKeyboards.shuangpinKeyed(sent))
                assertEquals(null, KeyedKeyboards.pinyinKeyed(sent))
                assertTrue(InputMethodCatalog.isCode(sent) && OwnKeysTurn.isCode(sent))
                assertTrue(InputMethodCatalog.readsCode(InputMethodCatalog.SHUANGPIN, sent) && !InputMethodCatalog.readsCode(InputMethodCatalog.PINYIN, sent))
            }
        }
    }

    @Uat("PY-152")
    @Test
    fun shuangpinsTapsAreReadByItAloneAsItsKeyboardsCodes() {
        val keyboards = listOf(
            NineKeyLetters.G14 to InputMethodCatalog.SHUANGPIN_KEYS14, NineKeyLetters.G18 to InputMethodCatalog.SHUANGPIN_KEYS18,
            NineKeyLetters.NINE_SP to InputMethodCatalog.SHUANGPIN_NINE,
        )
        for ((letters, session) in keyboards) for (code in letters.codes.filter { it != NineKeyLetters.NINE_SP_SEMICOLON }) for (at in listOf(0f, 0.5f, 1f)) {
            val sent = Keyboard.shuangpinTap(code, at)
            assertEquals(code to at, Keyboard.untapped(sent))
            assertEquals(session, KeyedKeyboards.shuangpinKeyed(sent))
            assertEquals(null, KeyedKeyboards.pinyinKeyed(sent))
            assertTrue(InputMethodCatalog.isCode(sent) && !OwnKeysTurn.isCode(sent))
            assertTrue(InputMethodCatalog.readsCode(InputMethodCatalog.SHUANGPIN, sent) && !InputMethodCatalog.readsCode(InputMethodCatalog.PINYIN, sent))
        }
    }
}

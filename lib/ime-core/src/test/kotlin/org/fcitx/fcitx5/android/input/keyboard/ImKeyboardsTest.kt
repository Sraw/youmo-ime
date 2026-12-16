/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.CUSTOM
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.FULL
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.KEYS14
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.KEYS18
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.NINE_KEYS
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.ZHUYIN_FULL
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard.ZHUYIN_NINE
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Chosen
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Layout
import org.junit.Assert.assertEquals
import org.junit.Test

class ImKeyboardsTest {

    private val ziranma = ShuangpinScheme.ZIRANMA
    private val microsoft = ShuangpinScheme.MICROSOFT

    @Test
    fun eachInputMethodOffersItsKeyboardsInOrder() {
        assertEquals(listOf(FULL, KEYS18, KEYS14, NINE_KEYS, ZHUYIN_NINE, ZHUYIN_FULL), ImKeyboards.choices(PINYIN, ziranma))
        assertEquals(listOf(FULL, KEYS18, KEYS14, NINE_KEYS), ImKeyboards.choices(SHUANGPIN, ziranma))
        assertEquals(listOf(FULL, NINE_KEYS), ImKeyboards.choices(ENGLISH, ziranma))
        assertEquals(emptyList<ImKeyboard>(), ImKeyboards.choices(WUBI, ziranma))
    }

    @Test
    fun eachInputMethodShowsItsOwnChoice() {
        val chosen = Chosen(pinyin = NINE_KEYS, shuangpin = KEYS18, english = NINE_KEYS)
        assertEquals(Layout.PINYIN_NINE, ImKeyboards.layoutOf(PINYIN, chosen, ziranma))
        assertEquals(Layout.SHUANGPIN18, ImKeyboards.layoutOf(SHUANGPIN, chosen, ziranma))
        assertEquals(Layout.ENGLISH_NINE, ImKeyboards.layoutOf(ENGLISH, chosen, ziranma))
        assertEquals(Layout.TEXT, ImKeyboards.layoutOf(WUBI, chosen, ziranma))
        val rows = listOf(
            Triple(PINYIN, FULL, Layout.TEXT),
            Triple(PINYIN, KEYS18, Layout.PINYIN18),
            Triple(PINYIN, KEYS14, Layout.PINYIN14),
            Triple(PINYIN, NINE_KEYS, Layout.PINYIN_NINE),
            Triple(PINYIN, ZHUYIN_NINE, Layout.ZHUYIN_NINE),
            Triple(PINYIN, ZHUYIN_FULL, Layout.ZHUYIN_FULL),
            Triple(SHUANGPIN, FULL, Layout.TEXT),
            Triple(SHUANGPIN, KEYS18, Layout.SHUANGPIN18),
            Triple(SHUANGPIN, KEYS14, Layout.SHUANGPIN14),
            Triple(SHUANGPIN, NINE_KEYS, Layout.SHUANGPIN_NINE),
        )
        // each keyboard of pinyin's and 双拼's choice is its own layout
        assertRows(rows, { "${it.first} ${it.second}" }) { (im, k, layout) ->
            assertEquals(layout, ImKeyboards.layoutOf(im, Chosen(pinyin = k, shuangpin = k), ziranma))
        }
        // zhuyin is pinyin's alone: 双拼 set so (no build writes it) shows the full keyboard
        assertEquals(Layout.TEXT, ImKeyboards.layoutOf(SHUANGPIN, Chosen(shuangpin = ZHUYIN_NINE), ziranma))
        // English has no 18 or 14 keys: one set so (no build writes it) shows the full keyboard
        assertEquals(Layout.TEXT, ImKeyboards.layoutOf(ENGLISH, Chosen(english = KEYS14), ziranma))
        // a table has no choice: whatever pinyin's is
        assertEquals(FULL, Chosen(pinyin = NINE_KEYS).of(WUBI))
    }

    @Test
    fun englishInAPasswordFieldIsTheFullKeyboardWhateverItChose() {
        // the password typed as on a computer; pinyin's nine keys stay, it commits letters there anyway
        assertEquals(Layout.TEXT, ImKeyboards.layoutOf(ENGLISH, Chosen(english = NINE_KEYS), ziranma, password = true))
        assertEquals(Layout.PINYIN_NINE, ImKeyboards.layoutOf(PINYIN, Chosen(pinyin = NINE_KEYS), ziranma, password = true))
    }

    // a layout of the user's own: who may use it, what is shown, what stands in for it
    private val g18 = listOf("q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m")
    private val g14 = listOf("qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m")
    private val letters = CustomChoice("my-qwerty", "我的", "letters", "qwerty", tableExtras = true)
    private val nine = CustomChoice("my-nine", "九", "nine", "nine")
    private val k18 = CustomChoice("my-k18", "18", "grouped", "k18", g18.reversed())
    private val k14 = CustomChoice("my-k14", "14", "grouped", "k14", g14)
    private val k17 = CustomChoice("k17", "17", "grouped", "k18", listOf("qw", "er", "t", "y", "u", "io", "p", "as", "df", "g", "h", "jk", "l", "zx", "cv", "bn", "m"))

    private fun chosen(im: String, layout: CustomChoice, table: Boolean = false) = Chosen(
        pinyin = if (im == PINYIN) CUSTOM else FULL,
        shuangpin = if (im == SHUANGPIN) CUSTOM else FULL,
        english = if (im == ENGLISH) CUSTOM else FULL,
        table = if (table) CUSTOM else FULL,
        layouts = mapOf(ImKeyboards.slot(im) to layout.id),
        customs = mapOf(layout.id to layout),
    )
}

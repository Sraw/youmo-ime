/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.ENGLISH
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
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

    @Test
    fun eachInputMethodOffersItsKeyboardsInOrder() {
        assertEquals(listOf(FULL, KEYS18, KEYS14, NINE_KEYS, ZHUYIN_NINE, ZHUYIN_FULL), RustImKeyboards.choices(PINYIN, ziranma))
        assertEquals(listOf(FULL, KEYS18, KEYS14, NINE_KEYS), RustImKeyboards.choices(SHUANGPIN, ziranma))
        assertEquals(listOf(FULL, NINE_KEYS), RustImKeyboards.choices(ENGLISH, ziranma))
        assertEquals(listOf(FULL, KEYS18, KEYS14, NINE_KEYS), RustImKeyboards.choices(WUBI, ziranma))
    }

    @Test
    fun eachInputMethodShowsItsOwnChoice() {
        val chosen = Chosen(pinyin = NINE_KEYS, shuangpin = KEYS18, english = NINE_KEYS)
        assertEquals(Layout.PINYIN_NINE, RustImKeyboards.layoutOf(PINYIN, chosen, ziranma))
        assertEquals(Layout.SHUANGPIN18, RustImKeyboards.layoutOf(SHUANGPIN, chosen, ziranma))
        assertEquals(Layout.ENGLISH_NINE, RustImKeyboards.layoutOf(ENGLISH, chosen, ziranma))
        assertEquals(Layout.TEXT, RustImKeyboards.layoutOf(WUBI, chosen, ziranma))
        for ((k, layout) in listOf(KEYS18 to Layout.TABLE18, KEYS14 to Layout.TABLE14, NINE_KEYS to Layout.TABLE_NINE)) {
            val one = Chosen(tables = mapOf(WUBI to k))
            assertEquals(listOf(layout, Layout.TEXT), listOf(WUBI, InputMethodCatalog.CANGJIE).map { RustImKeyboards.layoutOf(it, one, ziranma) })
        }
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
            assertEquals(layout, RustImKeyboards.layoutOf(im, Chosen(pinyin = k, shuangpin = k), ziranma))
        }
        // zhuyin is pinyin's alone: 双拼 set so (no build writes it) shows the full keyboard
        assertEquals(Layout.TEXT, RustImKeyboards.layoutOf(SHUANGPIN, Chosen(shuangpin = ZHUYIN_NINE), ziranma))
        // English has no 18 or 14 keys: one set so (no build writes it) shows the full keyboard
        assertEquals(Layout.TEXT, RustImKeyboards.layoutOf(ENGLISH, Chosen(english = KEYS14), ziranma))
        // a table has no choice: whatever pinyin's is
        assertEquals(FULL, Chosen(pinyin = NINE_KEYS).of(WUBI))
    }

    @Test
    fun englishInAPasswordFieldIsTheFullKeyboardWhateverItChose() {
        // the password typed as on a computer; pinyin's nine keys stay, it commits letters there anyway
        assertEquals(Layout.TEXT, RustImKeyboards.layoutOf(ENGLISH, Chosen(english = NINE_KEYS), ziranma, password = true))
        assertEquals(Layout.PINYIN_NINE, RustImKeyboards.layoutOf(PINYIN, Chosen(pinyin = NINE_KEYS), ziranma, password = true))
    }
}

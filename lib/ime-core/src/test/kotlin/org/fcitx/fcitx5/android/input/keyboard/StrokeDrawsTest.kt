/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

class StrokeDrawsTest {
    private class Draws {
        var chosen = true
        var password = false
        var address = false
        var composing = true
        var tempMode = false
        var im = InputMethodCatalog.PINYIN
        var filters = true
    }

    @Test
    fun theKeysDrawWherePinyinIsTypedInAFieldOfWordsAndNotElsewhere() {
        class Row(val why: String, val keys: Boolean, val set: Draws.() -> Unit)
        assertRows(
            listOf(
                Row("笔画筛选, pinyin typed", true) {},
                Row("双拼", true) { im = InputMethodCatalog.SHUANGPIN },
                Row("九键", true) { im = InputMethodCatalog.T9 },
                Row("拼音 14 键", true) { im = InputMethodCatalog.PINYIN_KEYS },
                Row("拼音 18 键", true) { im = InputMethodCatalog.PINYIN_KEYS18 },
                Row("双拼九键", true) { im = InputMethodCatalog.SHUANGPIN_NINE },
                Row("a keyboard drawing none (注音's)", false) { filters = false },
                Row("在键上划 not 笔画筛选", false) { chosen = false },
                Row("a password's field", false) { password = true },
                Row("an address's field", false) { address = true },
                Row("nothing typed (联想 shown)", false) { composing = false },
                Row("快速输入", false) { tempMode = true },
                Row("English", false) { im = InputMethodCatalog.ENGLISH },
                Row("五笔", false) { im = InputMethodCatalog.WUBI },
            ),
            { it.why },
        ) { row ->
            val d = Draws().apply(row.set)
            assertEquals(row.keys, StrokeDraws.keys(d.chosen, d.password, d.address, d.composing, d.tempMode, d.im, d.filters))
        }
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.reading

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

class WordCardTest {

    private val rows = listOf(WordCard.Row("银", "yín", "ㄧㄣˊ", "钅", 11, null), WordCard.Row("行", "háng", "ㄏㄤˊ", "行", 6, null))

    @Test
    @Uat("AX-16")
    fun spoken() {
        val words = CharCard.Words("读音 ", "部首 ", "拆字 ", "笔顺 ", "、", "，", { "$it 画" }) { it.name }
        val c = WordCard("银行", listOf("yín", "háng"), listOf("ㄧㄣˊ", "ㄏㄤˊ"), rows)
        assertEquals("银行，读音 yín háng", c.spoken(words))
        assertEquals("行，háng，部首 行，6 画", c.rows[1].spoken(words))
        assertEquals("江", WordCard.Row("江", "", "", null, null, null).spoken(words))
    }

    @Test
    fun aLineReadsEachHanCharacterAndWritesTheRestAsItIs() = assertRows(
        "a word" to { assertEquals("yín háng", WordCard.line("银行", listOf("yín", "háng"))) },
        "Latin letters" to { assertEquals("kǎ lā OK", WordCard.line("卡拉OK", listOf("kǎ", "lā", "", ""))) },
        "a reading not known is left out" to { assertEquals("kǎ", WordCard.line("卡拉", listOf("kǎ", ""))) },
        "nothing read" to { assertEquals("", WordCard.line("OK", listOf("", ""))) },
    )
}

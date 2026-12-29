/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** uat/06-pinyin.md: the readings above candidates, on the shipped data (PinyinUatTest is at detekt's size). */
class PinyinReadingUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    // 囖 has no tone under lo in the tone table: pinyin shows it toneless, zhuyin as tone 1
    @Test
    @Uat("PY-121")
    fun aCharacterOfNoKnownToneReadsToneless() {
        fun reading(style: ReadingStyle, typed: String, text: String) = with(EngineReplay(settings(EngineSettings(candidateReading = style)))) {
            type(typed)
            expectAmong(text)
            readingOf(text)
        }
        assertRows(
            "pinyin, 囖: no tone known under lo, the typed syllable toneless" to { assertEquals("lo", reading(ReadingStyle.PINYIN, "lo", "囖")) },
            "pinyin, 春: its own tone, as before" to { assertEquals("chūn", reading(ReadingStyle.PINYIN, "chun", "春")) },
            "zhuyin, 囖: none, a toneless ㄌㄛ would read as tone 1" to { assertEquals("", reading(ReadingStyle.ZHUYIN, "lo", "囖")) },
            "zhuyin, 春: its own tone (tone 1, unmarked)" to { assertEquals("ㄔㄨㄣ", reading(ReadingStyle.ZHUYIN, "chun", "春")) },
        )
    }
}

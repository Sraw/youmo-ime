/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** After 双拼's capital U only what the dictionary has is learned: U盘, never the fallback's U你好. */
class EnginesShuangpinCapitalLearnTest : EnginesFixture() {

    init {
        pinyin = PinyinDataBuilder()
            .unigram("<unk>", -7f, 0f)
            .unigram("你", -2f, 0f).entry("你", syl("ni"))
            .unigram("好", -2.5f, 0f).entry("好", syl("hao"))
            .unigram("盘", -3f, 0f).entry("盘", syl("pan"))
            .unigram("U盘", -3f, 0f).entry("U盘", syl("U", "pan"))
            .build().toByteArray()
    }

    private fun learned(keys: String, pick: String): String {
        val dir = MemoryFiles()
        Engines(::load, dir, warmUps = inPlace).use { e ->
            e.onEvent(SHUANGPIN, EngineEvent.RESET, 0)
            val shown = e.type(SHUANGPIN, keys).candidates
            val at = shown.indexOf(pick)
            assertTrue("$pick in $shown", at >= 0)
            assertTrue(e.onEvent(SHUANGPIN, EngineEvent.PICK, at).commit == pick)
        }
        return records(dir).toString()
    }

    @Uat("SP-81")
    @Test
    fun aDictionaryWordAfterUIsLearnedWhatTheFallbackPutTogetherIsNot() {
        assertTrue(learned("Upj", "U盘").contains("U盘"))
        val made = learned("Unihk", "U你好")
        assertFalse(made, made.contains("U你"))
        // the same words without the U are learned as ever
        assertTrue(learned("nihk", "你好").contains("你好"))
    }
}

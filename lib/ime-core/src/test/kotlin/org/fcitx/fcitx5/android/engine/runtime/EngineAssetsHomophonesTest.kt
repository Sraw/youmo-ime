/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.ReadingSource
import org.fcitx.fcitx5.android.engine.data.TestCharLevels
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.UserWord.Kind.ADDED
import org.fcitx.fcitx5.android.engine.runtime.UserWord.Kind.LEARNED
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import org.junit.Assert.assertEquals
import org.junit.Test
import java.nio.ByteBuffer

/** EngineAssets' glue for VoiceHomophones: the readings, tones and counts it gives from pinyin data. */
class EngineAssetsHomophonesTest : EnginesFixture() {

    private val data = PinyinDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram("公式", -4.7f, 0f).entry("公式", syl("gong", "shi"))
        .unigram("攻势", -6f, 0f).entry("攻势", syl("gong", "shi"))
        .unigram("是", -2f, 0f).entry("是", syl("shi"))
        .unigram("十", -3f, 0f).entry("十", syl("shi"))
        .unigram("式", -4f, 0f).entry("式", syl("shi"))
        .unigram("势", -6f, 0f).entry("势", syl("shi"))
        .apply {
            for ((c, s, t) in listOf(
                Triple('徐', "xu", 2), Triple('许', "xu", 3), Triple('静', "jing", 4), Triple('公', "gong", 1),
                Triple('攻', "gong", 1), Triple('式', "shi", 4), Triple('势', "shi", 4), Triple('长', "chang", 2),
                Triple('长', "zhang", 3), Triple('掌', "zhang", 3), Triple('是', "shi", 4), Triple('十', "shi", 2),
            )) {
                charTone(c.code, Syllables.id(s), t)
                charReading(ReadingSource.MANDARIN, c.code, Syllables.id(s), t)
            }
            // 婧 with no tone in the tone table: its tone from its readings
            charReading(ReadingSource.MANDARIN, '婧'.code, Syllables.id("jing"), 4)
        }
        .build()
        .toByteArray()

    private val assets = EngineAssets({ if (it == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(data) else load(it) }, { throw it }, null)

    private fun replaced(word: String, pinyin: String, text: String, kind: UserWord.Kind = ADDED): String {
        val h = assets.voiceHomophones(listOf(UserWord(word, pinyin, kind, LEARNED_TAKES)))
        return assets.voicePick(h, text, "", emptyList())
    }

    @Test
    fun `the readings, tones and counts pinyin data gives decide what is put in`() = assertRows(
        "a tone the tone table has not is the character's reading's" to { assertEquals("找徐婧", replaced("徐婧", "xu jing", "找徐静")) },
        "the tones must match: 许 is xu3" to { assertEquals("找许静", replaced("徐婧", "xu jing", "找许静")) },
        "a character of several readings matches by any" to { assertEquals("掌掌", replaced("掌掌", "zhang zhang", "长长")) },
        // 攻势 is 1.3 less likely than 公式 by the model's log10 counts
        "a learned word 1.3 less likely than what was heard is past its 1: left" to { assertEquals("这个公式", replaced("攻势", "gong shi", "这个公式", LEARNED)) },
        "an added word (by hand or 记住) within its 1.5: put in over the common word" to { assertEquals("这个攻势", replaced("攻势", "gong shi", "这个公式")) },
        "a rare word of the dictionary read as the user's (攻势 gong1 shi4) is replaced" to { assertEquals("这个公式", replaced("公式", "gong shi", "这个攻势")) },
        "a word typed with a syllable it has no reading in takes no part" to { assertEquals("找徐静", replaced("徐婧", "xu qing", "找徐静")) },
    )

    @Test
    fun `other writings for voice to type are read the same, tones too, as long, and common for one character`() = assertRows(
        "a word: the dictionary's words of its reading" to { assertEquals(listOf("攻势"), assets.voiceAlike("公式")) },
        "a character: the common ones of its reading, commonest first; 十 is shi2, 势 too rare" to {
            // no charlevels.data here: the model's counts say what is common
            val noLevels = EngineAssets({ if (it == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(data) else load(it) }, {}, null)
            assertEquals(listOf("是", "式"), noLevels.voiceAlike("势"))
        },
        "a character with the levels read: 一级 and 二级 only, whatever the model says" to {
            val levels = EngineAssets({
                when (it) {
                    InputMethodCatalog.PINYIN_DATA -> ByteBuffer.wrap(data)
                    InputMethodCatalog.CHAR_LEVELS_DATA -> ByteBuffer.wrap(TestCharLevels.bytes)
                    else -> load(it)
                }
            }, { throw it }, null)
            // the fixture's levels: 是 一级, 式 二级
            assertEquals(listOf(CharLevels.Level.L1, CharLevels.Level.L2), listOf("是", "式").map { TestCharLevels.levels.of(it.codePointAt(0)) })
            assertEquals(listOf("是", "式"), levels.voiceAlike("势"))
        },
        "nothing else reads so" to { assertEquals(emptyList<String>(), assets.voiceAlike("徐静")) },
        "nothing for nothing" to { assertEquals(emptyList<String>(), assets.voiceAlike("")) },
    )

    private companion object {
        // a learned word takes part once typed more than LEARNED_MIN times
        const val LEARNED_TAKES = VoiceHomophones.LEARNED_MIN + 1
    }
}

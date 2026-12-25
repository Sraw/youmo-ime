/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/07-shuangpin.md, uat/10-tables.md: 中英混输 in 双拼 as in full pinyin, every scheme and keyboard; none in the tables. */
class ShuangpinLatinUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private val schemes = EngineSettings.SCHEMES.keys.toList()

    // null: the full keyboard; 乱序17's own 17 keys have no a e i o u k p r v, so its rows are a hardware keyboard's.
    // 微软 has no 14 keys, 乱序17 none of the grouped ones
    private val boards = schemes.flatMap { scheme ->
        listOf(null, NineKeyLetters.G18, NineKeyLetters.G14, NineKeyLetters.NINE_SP)
            .filter { it != NineKeyLetters.G14 || scheme != EngineSettings.MS }
            .filter { it == null || scheme != EngineSettings.LUAN17 }
            .map { scheme to it }
    }

    // 首道's sh on E, ao on D, ei on M: 我的's keys on the 18 keys also read 是的, 说的, which take the sentences a Latin
    // word follows, and on the nine keys 先生, 做到, 卫生, which take them with none; 我们的's keys read it first on both
    private fun phrase(scheme: String, keys: NineKeyLetters?) =
        if (scheme == EngineSettings.SHOUDAO && (keys == NineKeyLetters.G18 || keys == NineKeyLetters.NINE_SP)) "我们的" to listOf("wo", "men", "de")
        else "我的" to listOf("wo", "de")

    private fun name(scheme: String, keys: NineKeyLetters?) =
        "$scheme ${keys?.tag() ?: if (scheme == EngineSettings.LUAN17) "hardware keys" else "26 keys"}"

    private fun code(scheme: String, vararg pinyin: String) =
        pinyin.joinToString("") { ShuangpinKeys.of(EngineSettings.SCHEMES.getValue(scheme), it) }

    private fun replay(scheme: String, latin: Boolean = true, keysShown: Boolean = false) =
        EngineReplay(settings(EngineSettings(shuangpin = scheme, latinWords = latin, shuangpinKeysShown = keysShown)), im = InputMethodCatalog.SHUANGPIN)

    private fun EngineReplay.typeOnBoard(keys: NineKeyLetters?, letters: String) {
        if (keys == null) type(letters) else typeOn(keys, letters)
    }

    @Test
    @Uat("SP-70", "SP-71")
    fun chineseAndEnglishMixedInEverySchemeOnEveryKeyboard() = assertRows(boards, { (s, k) -> name(s, k) }) { (scheme, keys) ->
        val (chinese, pinyin) = phrase(scheme, keys)
        with(replay(scheme)) {
            typeOnBoard(keys, code(scheme, *pinyin.toTypedArray()) + "iphone")
            // the grouped keys read other Chinese too (小鹤 nine keys: 现代iPhone first); the word is the one asked for
            if (keys == null) assertEquals("${chinese}iPhone", candidates.first()) else assertTrue(candidates.first(), candidates.first().endsWith("iPhone"))
            assertTrue(preedit, preedit.endsWith(" iphone"))
            pick("${chinese}iPhone")
            expectText("${chinese}iPhone")
        }
        // Enter: the word's letters, the rest as 编码行显示双拼按键 says (the full keyboard: the keys typed)
        for (shown in listOf(false, true)) {
            with(replay(scheme, keysShown = shown)) {
                val nihao = code(scheme, "ni", "hao")
                typeOnBoard(keys, nihao + "iphone")
                if (keys == null) assertEquals(if (shown) "${nihao.take(2)} ${nihao.drop(2)} iphone" else "ni hao iphone", preedit)
                assertTrue(preedit, preedit.endsWith(" iphone"))
                val shownCode = preedit.replace(" ", "")
                enter()
                expectText(if (keys == null) nihao + "iphone" else shownCode)
            }
        }
    }

    // a sentence with no Latin word: the first as with 中英混输 off, which offers no Latin word
    @Test
    @Uat("SP-72")
    fun offReadsNoneAndOnLeavesChineseAlone() = assertRows(boards, { (s, k) -> name(s, k) }) { (scheme, keys) ->
        with(replay(scheme, latin = false)) {
            typeOnBoard(keys, "iphone")
            expectNotAmong("iPhone")
        }
        val sentence = code(scheme, "wo", "men", "jin", "tian", "qu", "chi", "fan")
        val off = with(replay(scheme, latin = false)) { typeOnBoard(keys, sentence); candidates.first() }
        with(replay(scheme)) {
            typeOnBoard(keys, sentence)
            assertEquals(off, candidates.first())
        }
    }

    @Test
    @Uat("SP-73")
    fun theNineKeysOfferLatinWordsWhileTheSwitchIsOn() = assertRows(schemes - EngineSettings.LUAN17, { it }) { scheme ->
        val (chinese, pinyin) = phrase(scheme, NineKeyLetters.NINE_SP)
        val typed = code(scheme, *pinyin.toTypedArray()) + "iphone"
        with(replay(scheme)) {
            typeOnBoard(NineKeyLetters.NINE_SP, typed)
            expectAmong("${chinese}iPhone")
        }
        with(replay(scheme, latin = false)) {
            typeOnBoard(NineKeyLetters.NINE_SP, typed)
            expectNotAmong("${chinese}iPhone", "iPhone")
        }
    }

    // the switch is pinyin's and 双拼's only: a table's codes and its pinyin lookup read no Latin word
    @Test
    @Uat("TBL-62")
    fun tablesOfferNoLatinWords() = assertRows(InputMethodCatalog.TABLES.keys.toList(), { it }) { im ->
        for (word in listOf("iphone", "hello")) {
            with(EngineReplay(settings(EngineSettings(latinWords = true)), im = im)) {
                type(word)
                expectNotAmong("iPhone", "Hello")
                assertFalse(text, text.contains("iPhone") || text.contains("Hello"))
            }
        }
        if (im == InputMethodCatalog.WUBI) {
            with(EngineReplay(settings(EngineSettings(latinWords = true)), im = im)) {
                type("ziphone")
                expectNotAmong("iPhone")
            }
        }
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates

/** The 笔画 keyboard's keys tapped. */
internal fun HostReplay.strokes(keys: String) {
    for (k in keys) {
        val c = when (k) {
            StrokeKeys.WILDCARD -> StrokeKeys.ANY
            StrokeKeys.SEPARATOR -> StrokeKeys.SPLIT
            else -> StrokeKeys.CHARS[StrokeKeys.STROKES.indexOf(k)]
        }
        key(EngineReplay.symOf(Keyboard.strokeInputKey(c)), HostKeyStates.VIRTUAL)
    }
    pause()
}

/** uat/10-tables.md's 笔画 cases: the 笔画 keyboard's keys (h s p n z, `*` 通配, `'` 分词) through the host on the app's data. */
class StrokeInputUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("TBL-63")
    fun aCharacterByItsStrokesAndTheTwoKeysIdleTypeThemselves() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szhs")
        expectFirst("中")
        space()
        expectText("中")
        strokes("'*")
        expectText("中、*")
        // 重输 clears what is typed
        strokes("hs")
        assertTrue(candidates.isNotEmpty())
        key(EngineReplay.symOf(Keyboard.strokeInputKey(StrokeKeys.CLEAR)), HostKeyStates.VIRTUAL)
        pause()
        expectPreedit("")
        expectText("中、*")
        // 0 idle is 0; typing, each character's first candidate goes in before it, as with ，
        zero()
        expectText("中、*0")
        val before = text
        // no word in the app's data has a first character of 丨乛一丨… and a second of ?丿乛丨…, and a part led by 通配 composes none: each part's first goes in
        strokes("szhs'*pzs")
        assertEquals(candidates.take(6).toString(), 1, candidates.first().length)
        zero()
        expectPreedit("")
        assertTrue(text, text.startsWith(before + "中") && text.endsWith("0") && text.length == before.length + 3)
    }

    private fun HostReplay.zero() {
        key(EngineReplay.symOf(Keyboard.STROKE_ZERO), HostKeyStates.VIRTUAL)
        pause()
    }

    @Test
    @Uat("TBL-64", "TBL-90")
    fun aWordByTheFirstStrokesOfEachCharacter() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szh'szh")
        expectFirst("中国")
        space()
        expectText("中国")
        // the word buckets are let go while another input method types and made again on the way back
        ime(InputMethodCatalog.PINYIN)
        type("nihao")
        space()
        ime(InputMethodCatalog.STROKE)
        strokes("szh'szh")
        expectFirst("中国")
    }

    @Test
    @Uat("TBL-65")
    fun aStrokeNotKnownIsAWildcard() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("s*hs")
        assertTrue(candidates.take(SHOWN).toString(), "中" in candidates.take(SHOWN))
        pick("中")
        expectText("中")
    }

    @Test
    @Uat("TBL-66")
    fun aWordTypedSplitTwiceIsTheUsersAndPinyinTypesIt() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szhh'hhsh")
        assertEquals(candidates.toString(), "日王", candidates[1])
        pick("日王")
        expectText("日王")
        assertFalse("once", "日王" in engines.userWords().map { it.text })
        focus("")
        strokes("szhh'hhsh")
        assertEquals("put in once: $candidates", "日王", candidates[0])
        pick("日王")
        assertTrue("twice", "日王" in engines.userWords().map { it.text })
        focus("")
        ime(InputMethodCatalog.PINYIN)
        type("riwang")
        assertTrue(candidates.take(SHOWN).toString(), "日王" in candidates.take(SHOWN))
        ime(InputMethodCatalog.WUBI)
        focus("")
        type("jjgg")
        assertTrue("$candidates $text", "日王" in candidates || text == "日王")
    }

    @Test
    @Uat("TBL-107")
    fun aWordWithACharacterOfTwoUnitsIsRecalledBySplit() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        for ((keys, c) in listOf("hzsppnhszh" to "𬌗", "hhsh" to "王")) {
            strokes(keys)
            pick(c)
        }
        expectText("𬌗王")
        strokes("hzsp'hh")
        assertEquals(candidates.toString(), RECALLED, candidates.indexOf("𬌗王"))
    }

    @Test
    @Uat("TBL-106")
    fun charactersTypedOneAtATimeAreRecalledBySplitAndAreNoWordOfTheUsers() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        fun recalled(): List<String> {
            strokes("ph'h")
            return candidates.take(SHOWN).also { key(EngineReplay.symOf(Keyboard.strokeInputKey(StrokeKeys.CLEAR)), HostKeyStates.VIRTUAL) }
        }
        val before = recalled()
        assertTrue(before.toString(), "甜王" !in before)
        for ((keys, c) in listOf("phsszhhsshh" to "甜", "hhsh" to "王", "hnphspn" to "来", "zs" to "了")) {
            strokes(keys)
            pick(c)
        }
        expectText("甜王来了")
        // nothing typed between: the very 分词 after it has it
        val after = recalled()
        // 第一's and 第二's medals stand among them
        val words = after.filter { word -> word.all { Character.isIdeographic(it.code) } }
        assertEquals(after.toString(), RECALLED, words.indexOf("甜王"))
        ime(InputMethodCatalog.PINYIN)
        type("tianwang")
        assertTrue(candidates.toString(), "甜王" !in candidates.take(FIRST_PAGE))
    }

    @Test
    @Uat("TBL-71")
    fun aWordTheDictionaryHasNotWholeIsComposedAndTheFirstCharacterFollowsTheWords() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        // 能 by four strokes, 不 by its first alone, 能 again: no such word in the dictionary, made of 能 and 不能
        strokes("znsz'h'znsz")
        val at = candidates.indexOf("能不能")
        // after the dictionary's two (熊本熊, 观云台)
        assertEquals(candidates.take(SHOWN).toString(), 2, at)
        // 能 alone after the words: picked, the rest still typed
        pick("能")
        expectText("")
        expectPreedit("能一'乛丶丨乛")
        assertTrue(candidates.take(SHOWN).toString(), "不能" in candidates.take(FIRST_PAGE))
        pick("不能")
        expectText("能不能")
        expectPreedit("")
    }

    @Test
    @Uat("TBL-71")
    fun aWordTheModelMostlySplitsStillLeadsItsStrokes() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        strokes("szh'h'szh")
        expectFirst("是不是")
    }

    @Test
    @Uat("TBL-121")
    fun theFirstCharactersWordsAreListedAndTheRestStaysTyped() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        // 晚上回家吃饭 by the first two strokes of each: 家 begins 丶丶
        strokes("sz'sh'sz'nn'sz'pz")
        val page = candidates.take(FIRST_PAGE)
        assertEquals(page.toString(), "晚上", page.first())
        assertTrue(page.toString(), page.any { it.length == 1 })
        pick("晚上")
        expectText("")
        expectPreedit("晚上丨乛'丶丶'丨乛'丿乛")
        assertTrue(candidates.toString(), "回家" in candidates.take(FIRST_PAGE))
        pick("回家")
        pick("吃饭")
        expectText("晚上回家吃饭")
        expectPreedit("")
        ime(InputMethodCatalog.PINYIN)
        type("wshjcf")
        assertTrue(candidates.toString(), "晚上回家吃饭" in candidates.take(FIRST_PAGE))
    }

    @Test
    @Uat("TBL-122")
    fun aSentenceOfThreeStrokesACharacterGoesFirst() {
        // whole, 分词 just pressed after it, a stroke not known; each with nothing learned
        for (keys in listOf("szh'shh'szs'nnz'szh'pzz", "szh'shh'szs'nnz'szh'pzz'", "szh's*h'szs'nnz'szh'pzz")) {
            with(HostReplay(im = InputMethodCatalog.STROKE)) {
                strokes(keys)
                expectFirst("晚上回家吃饭")
                assertEquals("$keys: $candidates", "晚上", candidates[1])
                space()
                expectText("晚上回家吃饭")
                expectPreedit("")
            }
        }
    }

    @Test
    @Uat("TBL-123")
    fun aSentencePutInWholeIsNoWordOfTheUsersOnePickedInPiecesIs() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        val two = "sz'sh'sz'nn'sz'pz"
        strokes("szh'shh'szs'nnz'szh'pzz")
        space()
        expectText("晚上回家吃饭")
        // it would lead here as the user's word
        strokes(two)
        expectFirst("晚上")
        listOf("晚上", "回家", "吃饭").forEach { pick(it) }
        strokes(two)
        expectFirst("晚上回家吃饭")
    }

    @Test
    @Uat("TBL-124")
    fun aKeyAfterTheFirstCharactersWordsPutsInTheWholeSentence() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        // two strokes of each: 晚上 is first, a sentence of all six further down
        strokes("sz'sh'sz'nn'sz'pz")
        assertEquals(candidates.toString(), "晚上", candidates.first())
        val whole = candidates.first { it.length == 6 }
        type(",")
        expectText("$whole，")
        expectPreedit("")
    }

    @Test
    @Uat("TBL-127")
    fun emojiAndDatesFollowTheCompleteCharacters() {
        with(HostReplay(im = InputMethodCatalog.STROKE)) {
            strokes("nznn")
            expectFirst("心")
            assertTrue(candidates.toString(), "❤️" in candidates.take(FIRST_PAGE))
            pick("❤️")
            expectText("❤️")
            strokes("nznn")
            expectFirst("心")
            focus("")
            strokes("szhh'hsshhhpnpzhh")
            expectFirst("日期")
            assertTrue(candidates.toString(), candidates.take(FIRST_PAGE).any { it.endsWith("日") })
        }
        with(HostReplay(settings(EngineSettings(emoji = false)), im = InputMethodCatalog.STROKE)) {
            strokes("nznn")
            assertFalse(candidates.toString(), "❤️" in candidates)
        }
    }

    @Test
    @Uat("TBL-95")
    fun aCharacterIsTypedByTheMainlandsOrderAloneNotTaiwans() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        // the mainland's order, then rime-stroke's Taiwan one (出 丨乛丨乛丨, 必 丶乛丶丶丿, 花 丨一一丨…)
        for ((c, mainland, taiwan) in listOf(Triple("出", "zsszs", "szszs"), Triple("必", "nznpn", "nznnp"), Triple("花", "hsspspz", "shhspshz"))) {
            strokes(mainland)
            assertTrue("$c by $mainland: ${candidates.take(SHOWN)}", c in candidates.take(FIRST_PAGE))
            clear()
            strokes(taiwan)
            assertTrue("$c by $taiwan: ${candidates.take(SHOWN)}", c !in candidates)
            clear()
        }
    }

    @Test
    @Uat("TBL-96")
    fun aCharacterOfTheTablePastTheBmpIsTyped() = with(HostReplay(im = InputMethodCatalog.STROKE)) {
        // 𬌗 (牙 合), one of the 通用规范汉字表's 196 past the BMP
        strokes("hzsppnhszh")
        assertTrue(candidates.take(SHOWN).toString(), "𬌗" in candidates.take(FIRST_PAGE))
        pick("𬌗")
        expectText("𬌗")
        expectPreedit("")
    }

    private fun HostReplay.clear() {
        key(EngineReplay.symOf(Keyboard.strokeInputKey(StrokeKeys.CLEAR)), HostKeyStates.VIRTUAL)
        pause()
    }

    private companion object {
        const val FIRST_PAGE = 5
        const val SHOWN = 10
        // a word typed a character at a time, never picked: after the dictionary's first five
        const val RECALLED = 5
    }
}

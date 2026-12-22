/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** uat/03-t9.md, uat/06-pinyin.md: 中英混输 on 全拼's nine, 14 and 18 keys, a word's letters typed as their keys. */
class LatinOnKeysUatTest {

    private val keyboards = listOf<Pair<String, (String) -> String>>(
        "nine keys" to { w -> EngineReplay.nineKeys(w.map(NineKeyLetters.STANDARD::key).joinToString("")) },
        "14 keys" to { w -> w.map(NineKeyLetters.G14::key).joinToString("") },
        "18 keys" to { w -> w.map { String(Character.toChars(Keyboard.pinyin18Key(NineKeyLetters.G18.key(it)))) }.joinToString("") },
    )

    @Test
    @Uat("T9-70", "PY-158", "PY-159")
    fun chineseAndEnglishMixedOnEveryKeyboard() = assertRows(keyboards, { it.first }) { (_, keys) ->
        with(EngineReplay()) {
            type(keys("wodeiphone"))
            assertEquals("我的iPhone", candidates.first())
            pick("我的iPhone")
            expectText("我的iPhone")
            focus("")
            type(keys("iphone"))
            expectPreedit("iphone")
            enter()
            expectText("iphone")
        }
        // a sentence with no Latin word: the first as with 中英混输 off, which offers no Latin word
        val sentence = "womenjintianquchifan"
        val off = { settings(EngineSettings(latinWords = false)) }
        with(EngineReplay(off())) {
            type(keys("iphone"))
            expectNotAmong("iPhone")
        }
        val first = with(EngineReplay(off())) { type(keys(sentence)); candidates.first() }
        with(EngineReplay()) {
            type(keys(sentence))
            assertEquals("我们今天去吃饭", candidates.first())
            assertEquals(first, candidates.first())
        }
    }

    // an everyday word in lower case first, a name as it is written, whatever the pages' headings do; the other spelling after it
    @Test
    @Uat("PY-364")
    fun everydayWordsComeInLowerCaseAndNamesAsWritten() {
        val words = listOf("hello" to "Hello", "world" to "World", "store" to "Store", "home" to "Home", "music" to "Music",
            "internet" to "Internet", "my" to "My")
        val names = listOf("google" to "Google", "apple" to "Apple", "iphone" to "iPhone", "word" to "Word", "nike" to "Nike",
            "tokyo" to "Tokyo", "wodeiphone" to "我的iPhone")
        // 小鹤 types the letters as they are
        val boards = listOf<Triple<String, String, (String) -> String>>(
            Triple("full keyboard", InputMethodCatalog.PINYIN) { it },
            Triple("nine keys", InputMethodCatalog.PINYIN, keyboards.first().second),
            Triple("小鹤", InputMethodCatalog.SHUANGPIN) { it },
        )
        assertRows(boards, { it.first }) { (_, im, keys) ->
            for ((letters, first) in words.map { it.first to it.first } + names) with(EngineReplay(im = im)) {
                type(keys(letters))
                val spelt = candidates.filter { it.equals(first, ignoreCase = true) }
                assertEquals(letters, first, spelt.first())
                words.find { it.first == letters }?.let { (_, capital) -> assertEquals(letters, capital, spelt.first { it != first && it.first().isUpperCase() }) }
            }
        }
        with(EngineReplay()) {
            type("women" + "de" + "store")
            assertEquals("我们的store", candidates.first())
            focus("")
            // picks move no word of letters (HabitRanker): a pin puts the capital first
            type("store")
            assertTrue(engines.learning(im, LearningOp.Pin(candidates.indexOf("Store"), "Store")) is LearningResult.Done)
            focus("")
            type("store")
            assertEquals("Store", candidates.first())
        }
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.english.EnglishUser
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnState
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** [LatinSync]: English's learned words listed in 全拼's and 双拼's 中英混输, made again as they change. */
class LatinSyncTest : EnginesFixture() {

    private val log = LearnLog(null)
    private val englishUser = EnglishUser { log }
    private val lexicon = UserLexicon(null, {}, { null }, EngineAssets(::load, {}, null), dropSessions = {})
    private val latin = LatinSync { false }

    private fun sync() = latin.sync(true, englishUser, { log.state }, lexicon)

    // the window moving with no English typed lists the words anew
    @Test
    fun aWordOutOfEnglishsWindowIsNoMoreListedOnTheDayItLeaves() {
        englishUser.commit(null, "github")
        sync()
        assertEquals(setOf("github"), latin.words.words)
        // the record's typing day moved on, nothing else of it (no English typed, the same state)
        log.state.day += LearnState.WINDOW
        sync()
        assertEquals(emptySet<String>(), latin.words.words)
    }

    // synced at a key of 双拼's as of 全拼's: one who types only 双拼 gets them, on every keyboard of its (自然码's 14 keys too)
    @Test
    fun aWordEnglishLearnedIsTypedInShuangpinWithNoKeyOfFullPinyins() = assertRows(
        listOf(null, NineKeyLetters.G18, NineKeyLetters.G14, NineKeyLetters.NINE_SP),
        { it?.tag() ?: "26 keys" },
    ) { keys ->
        val engines = ready(InputMethodCatalog.SHUANGPIN, MemoryFiles())
        assertTrue(engines.addEnglishWord("YouMo"))
        // the 14 keys send 双拼's own codes (Keyboard.shuangpin14Key), the others their letters
        fun code(c: Char) = keys?.key(c)?.let { if (keys == NineKeyLetters.G14) Keyboard.shuangpin14Key(it) else it.code } ?: c.code
        val shown = "youmo".map { engines.onEvent(InputMethodCatalog.SHUANGPIN, EngineEvent.CHAR, code(it)) }.last()
        assertTrue(shown.candidates.toString(), "YouMo" in shown.candidates)
        engines.close()
    }
}

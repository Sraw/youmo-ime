/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.FileNotFoundException
import java.nio.ByteBuffer

/** A learned word deleted ranks as before it was learned, however often its pieces were picked to make it. */
class EnginesDeletedWordTest {

    // as the app's dictionary has them: 膜厚 a word, 莫 and 猴 likelier alone than 膜 and 猴 is than 厚
    private val pinyin = PinyinDataBuilder()
        .unigram("<unk>", -7f, 0f)
        .unigram("莫", -4.3f, 0f)
        .unigram("末", -4.4f, 0f)
        .unigram("膜", -4.72f, 0f)
        .unigram("后", -2.87f, 0f)
        .unigram("厚", -4.44f, 0f)
        .unigram("猴", -4.92f, 0f)
        .unigram("膜厚", -5.78f, 0f)
        .entry("莫", syl("mo"))
        .entry("末", syl("mo"))
        .entry("膜", syl("mo"))
        .entry("后", syl("hou"))
        .entry("厚", syl("hou"))
        .entry("猴", syl("hou"))
        .entry("膜厚", syl("mo", "hou"))
        .build()
        .toByteArray()

    private fun load(path: String): ByteBuffer =
        if (path == InputMethodCatalog.PINYIN_DATA) ByteBuffer.wrap(pinyin) else throw FileNotFoundException(path)

    private fun Engines.mohou() = type(InputMethodCatalog.PINYIN, "mohou").candidates

    private fun Engines.pick(text: String) =
        onEvent(InputMethodCatalog.PINYIN, EngineEvent.PICK, candidates(InputMethodCatalog.PINYIN, 0, 20).indexOfFirst { it.text == text })

    // 莫 then 猴 picked apart each round make 猴 the first after 莫 and pair them: left after a delete, the next round
    // counts the pieces apart and the deleted 莫猴 comes first again
    @Test
    fun aWordLearnedAndDeletedRoundAfterRoundNoLongerComesFirst() {
        Engines(::load, MemoryFiles()).use { engines ->
            val before = engines.mohou().first()
            engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.RESET, 0)
            for (round in 1..5) {
                engines.mohou()
                engines.pick("莫")
                engines.pick("猴")
                engines.mohou()
                engines.pick("莫猴")
                engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.RESET, 0)
                val learned = engines.userWords(UserWord.Kind.LEARNED).filter { it.text == "莫猴" }
                assertEquals("round $round", 1, learned.size)
                engines.removeWords(learned)
                assertEquals("round $round", before, engines.mohou().first())
                engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.RESET, 0)
            }
        }
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.voice.funasr.Fix
import org.junit.Assert.assertEquals
import org.junit.Test

class FunBlockingTest {

    // the likeliest is the text with 再见; no boundaries: a blocked word anywhere in the text stands
    private val language = object : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>) = emptyMap<String, IntArray>()
        override suspend fun logProbs(texts: List<String>) = FloatArray(texts.size) { if ("再见" in texts[it]) 0f else -9f }
        override suspend fun pick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String? = null
        override suspend fun stretches(texts: List<String>) = Unit
    }

    private val alike = mapOf("坏词" to listOf("怀瓷"), "龘" to listOf("达", "大"), "兼" to listOf("见"))

    private fun blocking(blocked: List<String>, held: Set<String> = emptySet(), alike: Map<String, List<String>> = this.alike) =
        FunBlocking(blocked, held, language) { alike[it].orEmpty() }

    @Test
    fun aBlockedWordIsWrittenAnotherWayThatSoundsTheSameElseRecognizedAgain() {
        assertEquals("今天天气不错", (blocking(listOf("坏词")).fix("今天天气不错") as Fix.Clean).text)
        // an empty entry blocks nothing; the recognizer's spaces stay where they were
        assertEquals("这是怀瓷啊", (blocking(listOf("坏词", "")).fix("这是坏词啊") as Fix.Clean).text)
        assertEquals("怀 瓷", (blocking(listOf("坏词")).fix("坏 词") as Fix.Clean).text)
        assertEquals(listOf("别的"), (blocking(listOf("别的")).fix("别的呢") as Fix.Redecode).phrases)
    }

    @Test
    fun heldCharactersAreWrittenFirstThenTheBlockedWordsInWhatTheyMade() {
        // 兼 held: 再兼 is written 再见, the likeliest; 再见 blocked then, with nothing alike, asks for it again
        assertEquals("你好龘", (blocking(emptyList(), held = setOf("赞")).fix("你好龘") as Fix.Clean).text)
        assertEquals("你好达", (blocking(emptyList(), held = setOf("龘")).fix("你好龘") as Fix.Clean).text)
        assertEquals("再见", (blocking(emptyList(), held = setOf("兼")).fix("再兼") as Fix.Clean).text)
        assertEquals(listOf("再见"), (blocking(listOf("再见"), held = setOf("兼")).fix("再兼") as Fix.Redecode).phrases)
    }
}

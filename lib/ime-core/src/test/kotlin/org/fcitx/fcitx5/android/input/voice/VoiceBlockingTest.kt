/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.voice.funasr.Fix
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import kotlin.coroutines.Continuation
import kotlin.coroutines.EmptyCoroutineContext
import kotlin.coroutines.startCoroutine

class VoiceBlockingTest {

    private val blocked = listOf("开饭")

    @Test
    fun onlyThoseWithTheWordAreSplit() {
        assertEquals(listOf("开饭了"), VoiceBlocking.suspects(listOf("开放了", "开饭了", "开饭了"), blocked))
        assertEquals(emptyList<String>(), VoiceBlocking.suspects(listOf("开放了"), blocked))
    }

    @Test
    fun theWordStandingAloneIsBlocked() {
        val nbest = listOf("开饭了", "开放了")
        val split = mapOf("开饭了" to intArrayOf(0, 2, 3))
        assertEquals(1, VoiceBlocking.pick(nbest, blocked, split))
    }

    @Test
    fun withinALongerWordOrAcrossTwoItIsNot() {
        // 开 饭店 (as TextWords splits a word of three again); 打开 饭盒 two, the blocked word across them
        assertEquals(0, VoiceBlocking.pick(listOf("开饭店"), blocked, mapOf("开饭店" to intArrayOf(0, 1, 3))))
        assertEquals(0, VoiceBlocking.pick(listOf("打开饭盒"), blocked, mapOf("打开饭盒" to intArrayOf(0, 2, 4))))
    }

    @Test
    fun belowTheFirstOnlyOneWithoutTheWordAtAll() {
        // 打开饭盒 below the first: 开饭 across two words, still shown, so not taken
        val split = mapOf("开饭了" to intArrayOf(0, 2, 3), "打开饭盒" to intArrayOf(0, 2, 4))
        assertNull(VoiceBlocking.pick(listOf("开饭了", "打开饭盒"), blocked, split))
        assertEquals(2, VoiceBlocking.pick(listOf("开饭了", "打开饭盒", "开放了"), blocked, split))
    }

    @Test
    fun inTheLastSearchOneBelowWithoutItStandingIsTaken() {
        val split = mapOf("开饭啦" to intArrayOf(0, 2, 3), "打开饭盒" to intArrayOf(0, 2, 4))
        assertEquals(1, VoiceBlocking.pick(listOf("开饭啦", "打开饭盒"), blocked, split, last = true))
        assertNull(VoiceBlocking.pick(listOf("开饭啦", "开饭了"), blocked, split + ("开饭了" to intArrayOf(0, 2, 3)), last = true))
    }

    @Test
    fun aWordOfCharsOfTheirOwnStandsToo() {
        // a blocked word the model lacks splits into its chars: still where words start and end
        assertEquals(1, VoiceBlocking.pick(listOf("快开饭", "快开放"), blocked, mapOf("快开饭" to intArrayOf(0, 1, 2, 3))))
    }

    @Test
    fun anyOccurrenceStandingCounts() {
        val text = "开饭店开饭"
        assertNull(VoiceBlocking.pick(listOf(text), blocked, mapOf(text to intArrayOf(0, 3, 5))))
    }

    @Test
    fun eachHasItOrCannotBeSplit() {
        assertNull(VoiceBlocking.pick(listOf("开饭", "开饭。"), blocked, mapOf("开饭" to intArrayOf(0, 2), "开饭。" to intArrayOf(0, 2, 3))))
        assertNull(VoiceBlocking.pick(listOf("开饭了"), blocked, emptyMap()))
        assertEquals(0, VoiceBlocking.pick(listOf("好的"), blocked, emptyMap()))
    }

    @Test
    fun asTypedWithoutTheRecognizersSpaces() {
        // X-ASR spaces Chinese as it does English, and 开 饭 is typed 开饭
        assertEquals("开饭了", VoiceText.clean("开 饭了"))
        assertEquals(listOf("开饭了"), VoiceBlocking.suspects(listOf("开 饭了", "开饭 了"), blocked))
        assertEquals(1, VoiceBlocking.pick(listOf("开 饭了", "开放了"), blocked, mapOf("开饭了" to intArrayOf(0, 2, 3))))
    }

    @Test
    fun theBlockedWordsAsWritten() {
        assertEquals(listOf("开饭", "内卷"), VoiceHotwords.Words("", "开 饭/内 卷").blockedWords)
        assertEquals(emptyList<String>(), VoiceHotwords.Words.NONE.blockedWords)
    }

    // the pinyin engine as the tests need it: words split as given, the likelier of what [likely] scores higher
    private class Language(private val words: Map<String, IntArray> = emptyMap(), private val likely: (String) -> Float = { 0f }) : VoiceChoice.Language {
        override suspend fun boundaries(texts: List<String>) = words.filterKeys { it in texts }
        override suspend fun logProbs(texts: List<String>) = FloatArray(texts.size) { likely(texts[it]) }
    }

    private fun Fix.text() = (this as Fix.Clean).text

    private fun Fix.phrases() = (this as Fix.Redecode).phrases

    @Test
    fun funsOneResultIsWrittenAnotherWaySoundingTheSame() {
        val split = mapOf("开饭了" to intArrayOf(0, 2, 3), "开饭店" to intArrayOf(0, 1, 3))
        val ways = mapOf("开饭" to listOf("开贩", "凯饭", "开饭"))
        val language = Language(split) { if ("凯饭" in it) 1f else 0f }
        assertRows(
            "the likeliest other writing" to { assertEquals("凯饭了", now { VoiceBlocking.fix("开饭了", blocked, language) { ways[it].orEmpty() } }.text()) },
            "English keeps its spaces, written or not" to {
                assertEquals("I love you", now { VoiceBlocking.fix("I love you", blocked, language) { ways[it].orEmpty() } }.text())
                assertEquals("I 凯饭 you", now { VoiceBlocking.fix("I 开饭 you", blocked, language) { ways[it].orEmpty() } }.text())
            },
            "an empty entry blocks nothing" to { assertEquals("凯饭了", now { VoiceBlocking.fix("开饭了", blocked + "", language) { ways[it].orEmpty() } }.text()) },
            "within a longer word it stands not: as heard" to { assertEquals("开饭店", now { VoiceBlocking.fix("开饭店", blocked, language) { ways[it].orEmpty() } }.text()) },
            "no other writing: heard again with it banned" to {
                assertEquals(listOf("开饭"), now { VoiceBlocking.fix("开饭了", blocked, language) { emptyList() } }.phrases())
            },
            "a writing that is itself blocked is none" to {
                assertEquals(listOf("开饭"), now { VoiceBlocking.fix("开饭了", listOf("开饭", "凯饭", "开贩"), language) { ways[it].orEmpty() } }.phrases())
            },
        )
        // a new writing that makes a blocked word with its neighbour: heard again
        val made = Language(mapOf("放开饭" to intArrayOf(0, 1, 3), "放开放" to intArrayOf(0, 2, 3)))
        assertEquals(listOf("开饭"), now { VoiceBlocking.fix("放开饭", listOf("开饭", "放开"), made) { if (it == "开饭") listOf("开放") else emptyList() } }.phrases())
    }

    @Test
    fun theLastResortTakesTheWordOutAndTheMarkItWouldDouble() = assertRows(
        "inside a sentence" to { assertEquals("我们了", VoiceBlocking.deleted("我们开饭了", blocked)) },
        "between two marks one stays, the later" to { assertEquals("我想。了", VoiceBlocking.deleted("我想，开饭。了", blocked)) },
        "at the start no mark leads" to { assertEquals("好吗", VoiceBlocking.deleted("开饭，好吗", blocked)) },
        "every one, the longest first" to { assertEquals("和", VoiceBlocking.deleted("开饭店和开饭", listOf("开饭", "开饭店"))) },
        "the gap leaves one space" to { assertEquals("oh it", VoiceBlocking.deleted("oh damn it", listOf("damn"))) },
        "the recognizer's spaces inside, as fix finds it" to { assertEquals("这是吗", VoiceBlocking.deleted("这是开 饭吗", blocked)) },
        "nothing to take: as it is" to { assertEquals("你好", VoiceBlocking.deleted("你好", blocked)) },
    )

    @Test
    fun aHeldCharacterIsWrittenAsACommonOneSoundingTheSameOrStays() {
        val language = Language { if ("比美" in it) 1f else 0f }
        val alike = mapOf("媲" to listOf("屁", "比"), "犇" to listOf("奔"))
        assertEquals("可以比美", now { VoiceBlocking.unheld("可以媲美", setOf("媲"), language) { alike[it].orEmpty() } })
        assertEquals("奔奔", now { VoiceBlocking.unheld("犇犇", setOf("犇"), language) { alike[it].orEmpty() } })
        // none common sounds the same: kept, as a stretch whose every hypothesis has one
        assertEquals("龘", now { VoiceBlocking.unheld("龘", setOf("龘"), language) { emptyList() } })
        assertEquals("你好", now { VoiceBlocking.unheld("你好", setOf("媲"), language) { error("not asked") } })
    }

    // the fakes never suspend: it runs to its end at once
    private fun <T> now(block: suspend () -> T): T {
        var outcome: Result<T>? = null
        block.startCoroutine(Continuation(EmptyCoroutineContext) { outcome = it })
        return checkNotNull(outcome).getOrThrow()
    }
}

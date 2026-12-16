/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class EmojiCandidatesTest {

    private val emoji = mapOf("哈哈" to listOf("😃", "😄", "😆"), "好" to listOf("👌"))

    private fun place(vararg candidates: String, whole: (String) -> Boolean = { true }) =
        EmojiCandidates.place(candidates.toList(), { emoji[it].orEmpty() }, { it }, whole) { it }

    @Test
    fun theFirstFiveNamesGiveTheirEmojiByRankAfterTheSecondAtMostTwo() {
        val cat = mapOf("猫" to listOf("🐈"), "猫咪" to listOf("🐈", "😺"))
        assertRows(
            "the first's: after the second" to { assertEquals(listOf("哈哈", "蛤蛤", "😃", "😄", "哈"), place("哈哈", "蛤蛤", "哈")) },
            "a lone one: after it" to { assertEquals(listOf("哈哈", "😃", "😄"), place("哈哈")) },
            "nothing: nothing" to { assertEquals(emptyList<String>(), place()) },
            "the second's: after the second too" to { assertEquals(listOf("蛤蛤", "哈哈", "😃", "😄", "哈"), place("蛤蛤", "哈哈", "哈")) },
            "the fifth's: still third" to { assertEquals(listOf("一", "二", "😃", "😄", "三", "四", "哈哈"), place("一", "二", "三", "四", "哈哈")) },
            "the sixth's: none" to { assertEquals(listOf("一", "二", "三", "四", "五", "哈哈"), place("一", "二", "三", "四", "五", "哈哈")) },
            "two names: by rank, two in all" to {
                assertEquals(listOf("好", "哈哈", "👌", "😃"), place("好", "哈哈"))
                assertEquals(listOf("哈哈", "好", "😃", "😄"), place("哈哈", "好"))
            },
            "an emoji of two names: once" to {
                assertEquals(listOf("毛", "猫", "🐈", "😺", "猫咪"), EmojiCandidates.place(listOf("毛", "猫", "猫咪"), { cat[it].orEmpty() }, { it }) { it })
            },
            "a name from part of the input: none, the others' still" to { assertEquals(listOf("哈哈", "好", "👌"), place("哈哈", "好") { it != "哈哈" }) },
        )
    }

    @Test
    fun theBuiltInPhrasesStayTheFirstsAlone() {
        val dates = { w: String -> if (w == "日期") listOf("12月15日") else emptyList() }
        fun picked(vararg shown: String, whole: (String) -> Boolean = { true }) =
            EmojiCandidates.placed(shown.toList(), shown.toList(), { emoji[it].orEmpty() }, { it }, whole, dates) { it }.second
        assertEquals(listOf("12月15日"), picked("日期", "日"))
        assertEquals(emptyList<String>(), picked("日", "日期"))
        assertEquals(listOf("👌"), picked("日期", "好") { it != "日期" })
    }

    @Test
    fun anEmojiListedAlreadyIsNotTwice() {
        assertEquals(listOf("哈哈", "😃", "😄", "😆"), place("哈哈", "😃"))
    }

    @Test
    fun theEmojiAddedAreToldAndThoseOfTheOneShownFirst() {
        val (listed, added) = EmojiCandidates.placed(listOf("蛤蛤", "哈哈"), listOf("哈哈", "蛤蛤"), { emoji[it].orEmpty() }, { it }, { true }) { it }
        assertEquals(listOf("蛤蛤", "哈哈", "😃", "😄"), listed)
        assertEquals(listOf("😃", "😄"), added)
        assertEquals(listOf("😄", "😆"), EmojiCandidates.pick(listOf("哈哈"), { emoji[it].orEmpty() }) { it == "😃" })
    }

    @Test
    fun noneAddedTheCandidatesAreReturnedThemselves() {
        // PinyinSession.place reuses what it worked out for the list by this identity
        val read = listOf("号", "好")
        assertSame(read, EmojiCandidates.placed(read, read, { emoji[it].orEmpty() }, { it }, { it == "号" }) { it }.first)
        assertSame(read, EmojiCandidates.placed(read, read, { emoji[it].orEmpty() }, { it }, { false }) { it }.first)
        assertSame(read, AsideCandidates.place(read, "hao", { emoji[it].orEmpty() }, null, { it }, { it == "号" }, { it }).candidates)
    }

    @Test
    fun aWordLiftedToTheirPlaceKeepsItTheEmojiAfterIt() {
        val bird = mapOf("凤凰" to listOf("🐦"))
        fun placed(vararg candidates: String, on: Boolean = true, lifted: String? = "奉化") =
            EmojiCandidates.placed(candidates.toList(), candidates.toList(), { if (on) bird[it].orEmpty() else emptyList() }, { it }, { true }, lifted = { it == lifted }) { it }.first
        assertRows(
            "lifted to third, emoji on: the word keeps third" to {
                assertEquals(listOf("凤凰", "丰厚", "奉化", "🐦", "峰会"), placed("凤凰", "丰厚", "奉化", "峰会"))
            },
            "no lifted word: the emoji third" to {
                assertEquals(listOf("凤凰", "丰厚", "🐦", "峰会"), placed("凤凰", "丰厚", "峰会", lifted = null))
            },
            "lifted word, the emoji the second's: after the lifted word" to {
                assertEquals(listOf("丰厚", "凤凰", "奉化", "🐦"), placed("丰厚", "凤凰", "奉化"))
            },
            "emoji off: the lifted word third, nothing added" to {
                assertEquals(listOf("凤凰", "丰厚", "奉化", "峰会"), placed("凤凰", "丰厚", "奉化", "峰会", on = false))
            },
            "a pin first: the lifted word fourth (docs/pinyin.md), the emoji after it" to {
                assertEquals(listOf("凤", "凤凰", "丰厚", "奉化", "🐦"), EmojiCandidates.placed(listOf("凤", "凤凰", "丰厚", "奉化"), listOf("凤", "凤凰", "丰厚", "奉化"), { bird[it].orEmpty() }, { it }, { true }, lifted = { it == "奉化" }) { it }.first)
            },
            // the lifted word fourth though no pin; with none lifted the emoji would be third
            "floored words ahead: the lifted word fourth, the emoji fifth" to {
                assertEquals(listOf("凤凰", "丰厚", "峰会", "奉化", "🐦", "风华"), placed("凤凰", "丰厚", "峰会", "奉化", "风华"))
            },
            "three used twice (third to fifth): the emoji after all of them, not inside the run" to {
                assertEquals(listOf("凤凰", "丰厚", "奉化", "风华", "峰会", "🐦", "锋"),
                    EmojiCandidates.placed(listOf("凤凰", "丰厚", "奉化", "风华", "峰会", "锋"), listOf("凤凰"), { bird[it].orEmpty() }, { it }, { true }, lifted = { it in setOf("奉化", "风华", "峰会") }) { it }.first)
            },
            "a pin and two lifted (fourth, fifth): the emoji sixth" to {
                assertEquals(listOf("凤", "凤凰", "丰厚", "奉化", "风华", "🐦"),
                    EmojiCandidates.placed(listOf("凤", "凤凰", "丰厚", "奉化", "风华"), listOf("凤", "凤凰"), { bird[it].orEmpty() }, { it }, { true }, lifted = { it in setOf("奉化", "风华") }) { it }.first)
            },
            "a lifted word further down is not passed" to {
                assertEquals(listOf("凤凰", "丰厚", "🐦", "峰会", "风华", "奉化"), placed("凤凰", "丰厚", "峰会", "风华", "奉化"))
            },
        )
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.SpellingIndex
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 拆字's table on grouped keys: every way a spelling is keyed, looked up by the codes typed. */
class KeyedPartsTest {

    private fun chaizi(vararg rows: Pair<String, List<String>>) = Chaizi.read(Chaizi.format(rows.toMap()))

    private val nine = NineKeyLetters.STANDARD

    private fun keys(letters: NineKeyLetters, spelling: String) = letters.typings(spelling).first()

    // 双拼's taught keys of [syllables] on [letters]
    private fun sp(scheme: ShuangpinScheme, letters: NineKeyLetters, vararg syllables: String) =
        keys(letters, syllables.joinToString("") { checkNotNull(scheme.encode(Syllables.id(it))) })

    @Test
    fun fullPinyinOnTheNineKeysFindsEachSpellingByItsDigits() {
        val parts = KeyedParts.of(chaizi("niuniuniu" to listOf("犇"), "shuishuishui" to listOf("淼"), "jinjinjin" to listOf("鑫")), nine, null)
        assertEquals(listOf("犇"), parts.of(keys(nine, "niuniuniu")))
        assertEquals(listOf("淼"), parts.of(keys(nine, "shuishuishui")))
        assertEquals(listOf("鑫"), parts.of(keys(nine, "jinjinjin")))
        assertEquals(emptyList<String>(), parts.of(keys(nine, "niuniu")))
    }

    @Test
    fun sameKeysOfferEachCharacterOnceByItsPlaceInItsSpelling() {
        // 64 64 is mi mi and ni ni both: each spelling's first before either's second, 拟 once
        val parts = KeyedParts.of(chaizi("mimi" to listOf("甲", "拟"), "nini" to listOf("乙", "拟")), nine, null)
        assertEquals(listOf("甲", "乙", "拟"), parts.of(keys(nine, "mimi")))
    }

    // 双拼's ways of typing a spelling are kept to sixteen: the spellings with more counted, so the eval can say how many
    @Test
    fun spellingsWithMoreShuangpinWaysThanKeptAreCounted() {
        // 自然码's ai is three codes: 27 ways for three of it
        val parts = KeyedParts.of(chaizi("aiaiai" to listOf("甲"), "niuniu" to listOf("乙")), NineKeyLetters.G18, ShuangpinScheme.ZIRANMA)
        assertEquals(1, parts.truncated)
        assertEquals(listOf("甲"), parts.of(sp(ShuangpinScheme.ZIRANMA, NineKeyLetters.G18, "ai", "ai", "ai")))
        assertTrue(parts.bytes > 0)
    }

    @Test
    fun theWeightOrdersCharactersOtherwiseAlike() {
        val table = chaizi("mimi" to listOf("甲"), "nini" to listOf("乙"))
        assertEquals(listOf("乙", "甲"), KeyedParts.of(table, nine, null) { if (it == "乙") 1f else 0f }.of(keys(nine, "mimi")))
    }

    @Test
    fun aLetterTypedAsItselfKeepsOnlySpellingsWithItThere() {
        val parts = KeyedParts.of(chaizi("mumu" to listOf("甲"), "nunu" to listOf("乙")), nine, null)
        val typed = keys(nine, "nunu")
        assertEquals(setOf("甲", "乙"), parts.of(typed).toSet())
        assertEquals(listOf("乙"), parts.of("N" + typed.substring(1)))
        assertEquals(listOf("甲"), parts.of(typed.substring(0, 2) + "M" + typed.substring(3)))
    }

    @Test
    fun aSyllableTakenOffTheBarKeepsOnlySpellingsWithItThere() {
        val parts = KeyedParts.of(chaizi("niuniu" to listOf("甲"), "miuniu" to listOf("乙")), nine, null)
        val typed = keys(nine, "niuniu")
        assertEquals(setOf("甲", "乙"), parts.of(typed).toSet())
        assertEquals(listOf("乙"), parts.of("miu'" + typed.substring(3)))
        assertEquals(listOf("甲"), parts.of("niu'" + typed.substring(3)))
        // and later in the input
        assertEquals(setOf("甲", "乙"), parts.of(typed.substring(0, 3) + "niu'").toSet())
        assertEquals(emptyList<String>(), parts.of(typed.substring(0, 3) + "miu'"))
    }

    @Test
    fun shuangpinReadsEveryCutAndZeroInitialWayFirstThenFullPinyin() {
        val scheme = ShuangpinScheme.ZIRANMA
        val g18 = NineKeyLetters.G18
        val parts = KeyedParts.of(chaizi("xianxian" to listOf("甲"), "anan" to listOf("乙")), g18, scheme)
        // xian alone and xi an both
        assertEquals(listOf("甲"), parts.of(sp(scheme, g18, "xian", "xian")))
        assertEquals(listOf("甲"), parts.of(sp(scheme, g18, "xi", "an", "xian")))
        // each of an's zero-initial codes
        val (init, fin) = checkNotNull(SpellingIndex.split("an"))
        val codes = scheme.codes(init, fin) + checkNotNull(scheme.encode(Syllables.id("an")))
        assertTrue(codes.toString(), codes.size > 2)
        for (a in codes) for (b in codes) assertEquals("$a$b", listOf("乙"), parts.of(keys(g18, a + b)))
        // and the full pinyin
        assertEquals(listOf("甲"), parts.of(keys(g18, "xianxian")))
    }

    @Test
    fun aShuangpinReadingComesBeforeAFullPinyinOneOfTheSameKeys() {
        val scheme = ShuangpinScheme.ZIRANMA
        val g18 = NineKeyLetters.G18
        // 自然码's hk hk (hao hao) is full pinyin's hkhk too: no spelling, so a made-up one keyed the same
        val spKeys = sp(scheme, g18, "hao", "hao")
        val full = g18.typings("hkhk").first()
        assertEquals(spKeys, full)
        val parts = KeyedParts.of(chaizi("haohao" to listOf("甲"), "hkhk" to listOf("乙")), g18, scheme)
        assertEquals(listOf("甲"), parts.of(spKeys).take(1))
    }

    @Test
    fun aSpellingsSyllablesShowWhereEachEndsInTheInput() {
        val parts = KeyedParts.of(chaizi("niuniuniu" to listOf("犇")), nine, null)
        assertEquals(listOf("niu" to 3, "niu" to 6, "niu" to 9), parts.spelling(keys(nine, "niuniuniu"), "犇"))
        assertEquals(listOf("niu" to 4, "niu" to 7, "niu" to 10), parts.spelling("niu'" + keys(nine, "niuniu"), "犇"))
        assertEquals(null, parts.spelling(keys(nine, "niuniuniu"), "鑫"))
        val scheme = ShuangpinScheme.ZIRANMA
        val sp = KeyedParts.of(chaizi("niuniuniu" to listOf("犇")), NineKeyLetters.G18, scheme)
        assertEquals(listOf("niu" to 2, "niu" to 4, "niu" to 6), sp.spelling(sp(scheme, NineKeyLetters.G18, "niu", "niu", "niu"), "犇"))
    }

    @Test
    fun inputLongerThanAnySpellingOrOfNoKeyFindsNothing() {
        val parts = KeyedParts.of(chaizi("niuniu" to listOf("甲")), nine, null)
        assertEquals(emptyList<String>(), parts.of("6".repeat(1000)))
        assertEquals(emptyList<String>(), parts.of("64#"))
        assertEquals(emptyList<String>(), parts.of(""))
    }

    @Test
    fun aCustomGroupingIsKeyedByItsOwnGroups() {
        val own = NineKeyLetters.custom(listOf("abcd", "efgh", "ijkl", "mnop", "qrst", "uvwx", "yz"))
        val parts = KeyedParts.of(chaizi("niuniu" to listOf("甲"), "aiai" to listOf("乙")), own, null)
        assertEquals(listOf("甲"), parts.of(keys(own, "niuniu")))
        assertEquals(listOf("乙"), parts.of(keys(own, "aiai")))
    }

    @Test
    fun cutsAreWholeSyllablesTwoToFour() {
        assertEquals(listOf(listOf("xian", "xian"), listOf("xian", "xi", "an"), listOf("xi", "an", "xian"), listOf("xi", "an", "xi", "an")), KeyedParts.cuts("xianxian"))
        assertEquals(emptyList<List<String>>(), KeyedParts.cuts("niu"))
        assertEquals(emptyList<List<String>>(), KeyedParts.cuts("niuniuniuniuniu"))
    }
}

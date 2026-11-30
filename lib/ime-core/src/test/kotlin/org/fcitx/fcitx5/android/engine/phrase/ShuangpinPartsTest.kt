/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.junit.Assert.assertEquals
import org.junit.Test

/** 双拼's parts read in the scheme's keys and as full pinyin, the scheme's first. */
class ShuangpinPartsTest {

    // the table's keys are full pinyin; the colliding ones as the real table has them
    private val table = mapOf(
        "niuniuniu" to "犇", "shuishuishui" to "淼", "dingding" to "玎",
        "yiee" to "艹", "yie" to "十", "yuee" to "用", "yue" to "鳄", "yieeyi" to "卝",
        "ejue" to "𠜱", "shane" to "𢁒",
    )
    private val base = PartsLookup { letters -> listOfNotNull(table[letters]?.let { it to letters }) }

    private fun parts(scheme: ShuangpinScheme) = ShuangpinParts(scheme, base)

    // each syllable in [scheme]'s keys
    private fun keys(scheme: ShuangpinScheme, vararg syllables: String) = syllables.joinToString("") { checkNotNull(scheme.encode(Syllables.id(it))) }

    @Uat("SP-84")
    @Test
    fun everyFullKeyboardSchemeReadsItsOwnKeysAndFullPinyin() {
        for (scheme in listOf(ShuangpinScheme.ZIRANMA, ShuangpinScheme.XIAOHE, ShuangpinScheme.MICROSOFT, ShuangpinScheme.SHOUDAO)) {
            val p = parts(scheme)
            assertEquals(scheme.toString(), listOf("犇"), p.of(keys(scheme, "niu", "niu", "niu")).map { it.first })
            assertEquals(scheme.toString(), listOf("淼"), p.of(keys(scheme, "shui", "shui", "shui")).map { it.first })
            assertEquals(scheme.toString(), listOf("淼"), p.of("shuishuishui").map { it.first })
        }
        assertEquals("nqnqnq", keys(ShuangpinScheme.ZIRANMA, "niu", "niu", "niu"))
        // 微软's ing is ;
        assertEquals(listOf("玎"), parts(ShuangpinScheme.MICROSOFT).of("d;d;").map { it.first })
    }

    @Uat("SP-83")
    @Test
    fun aCodeReadBothWaysPutsTheSchemesReadingFirst() {
        for (scheme in listOf(ShuangpinScheme.ZIRANMA, ShuangpinScheme.XIAOHE)) {
            val p = parts(scheme)
            assertEquals(scheme.toString(), listOf("十", "艹"), p.of("yiee").map { it.first })
            assertEquals(scheme.toString(), listOf("鳄", "用"), p.of("yuee").map { it.first })
            // yi e yi spells nothing: full pinyin's alone
            assertEquals(scheme.toString(), listOf("卝"), p.of("yieeyi").map { it.first })
        }
        // 首道's sh is e, its e alone ue
        assertEquals(listOf("𢁒", "𠜱"), parts(ShuangpinScheme.SHOUDAO).of("ejue").map { it.first })
        // the hint is the character's own
        assertEquals(listOf("十" to "yie", "艹" to "yiee"), parts(ShuangpinScheme.ZIRANMA).of("yiee"))
    }

    @Test
    fun onlyExactReadingsAndAtMostSixteenCuts() {
        val p = parts(ShuangpinScheme.ZIRANMA)
        // 小鹤's jv is ju mistyped: no reading here
        assertEquals(emptyList<String>(), parts(ShuangpinScheme.XIAOHE).readings("jv"))
        assertEquals(listOf("niuniuniu"), p.readings("nqnqnq"))
        // a key alone at the end is no syllable
        assertEquals(emptyList<String>(), p.readings("nqn"))
        assertEquals(emptyList<String>(), p.readings(""))
        // lo is luo and lo
        assertEquals(16, p.readings("lo".repeat(8)).size)
    }

    // each lo reads two ways: walking all 2^30 that end nowhere would take ages
    @Test(timeout = 2000)
    fun aLongInputWhoseLastKeyReadsNothingIsNoWork() {
        val p = parts(ShuangpinScheme.ZIRANMA)
        assertEquals(emptyList<String>(), p.readings("lo".repeat(30) + "n"))
        assertEquals(emptyList<Pair<String, String>>(), p.of("lo".repeat(30) + "n"))
        assertEquals(16, p.readings("lo".repeat(30)).size)
    }

    // xian is xian or xi an: spelling out parts found as typed, 2^25 cuts that end in no syllable would take ages
    @Test(timeout = 2000)
    fun aSpellingThatEndsInNoSyllableIsNoWork() {
        val long = "xian".repeat(25) + "q"
        val found = ShuangpinParts(ShuangpinScheme.ZIRANMA) { letters -> if (letters == long) listOf("口" to letters) else emptyList() }
        assertEquals(null, found.spelling(long))
    }

    @Test
    fun onlyPartsFullPinyinAloneReadsAreSpeltOut() {
        val p = parts(ShuangpinScheme.ZIRANMA)
        assertEquals(listOf("niu", "niu", "niu"), p.spelling("niuniuniu"))
        assertEquals(listOf("ding", "ding"), p.spelling("dingding"))
        // the scheme's keys read them, or read parts too: shown as the scheme reads
        assertEquals(null, p.spelling("nqnqnq"))
        assertEquals(null, p.spelling("yiee"))
        assertEquals(null, p.spelling("nihao"))
        assertEquals(null, p.spelling(""))
        assertEquals(null, base.spelling("niuniuniu"))
    }

    // 乱序17's H is h and p both: haha and papa are one key string, each spelling's commonest first
    @Uat("SP-89")
    @Test
    fun luan17sTwoInitialKeysOfferEachSpellingsCommonestBeforeAnyRarer() {
        val scheme = ShuangpinScheme.LUAN17
        assertEquals(keys(scheme, "ha", "ha"), keys(scheme, "pa", "pa"))
        val two = mapOf("haha" to listOf("甲", "乙"), "papa" to listOf("丙", "丁"))
        val p = ShuangpinParts(scheme, PartsLookup { letters -> two[letters].orEmpty().map { it to letters } })
        val got = p.of(keys(scheme, "ha", "ha")).map { it.first }
        assertEquals(setOf("甲", "丙"), got.take(2).toSet())
        assertEquals(setOf("乙", "丁"), got.drop(2).toSet())
    }
}

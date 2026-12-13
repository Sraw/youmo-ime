/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.data.PinyinData
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.syl
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.nio.ByteBuffer

class StrokeIndexTest {
    private val strokes = strokeTable()
    private val index = StrokeIndex(strokes, ::mainland)

    @Test
    fun `a prefix finds every character it starts, likeliest first, each once`() {
        assertEquals(listOf("一", "大", "天", "三", "十", "王", "二"), index.chars("h").toList())
        assertEquals(listOf("中", "国", "口", "日"), index.chars("sz").toList())
        assertEquals(emptyList<String>(), index.chars("x").toList())
        assertEquals(emptyList<String>(), index.chars("").toList())
    }

    @Test
    fun `a wildcard stands for one stroke anywhere, the first too`() {
        assertEquals(listOf("中", "国", "心", "口", "日", "必"), index.chars("*z").toList())
        assertEquals(listOf("天", "王"), index.chars("h*").filter { it in setOf("天", "王") }.toList())
        assertEquals(listOf("人", "大"), index.chars("**").filter { it in setOf("人", "大") }.toList())
        // past the spelt-out wildcards the ranked table is walked: the same answer
        assertEquals(listOf("国"), index.chars("****s").toList())
        assertEquals(14, index.chars("*").count())
    }

    @Test
    fun `a character matched by another order alone goes after likelier ones`() {
        // 必's Taiwan order starts pn as 人 does; the mainland's is nz
        assertEquals(listOf("人", "必"), index.chars("pn").toList())
        assertEquals(listOf("心", "必"), index.chars("nz").toList())
    }

    @Test
    fun `whole finds characters of just the strokes typed, the mainland order where known`() {
        assertEquals(listOf("人"), index.whole("pn", 3))
        assertEquals(listOf("二"), index.whole("hh", 3))
        assertEquals(listOf("口"), index.whole("s*h", 3))
        assertEquals(listOf("必"), index.whole("nznpn", 3))
        assertEquals(emptyList<String>(), index.whole("pnznn", 3))
        assertEquals(emptyList<String>(), index.whole("", 3))
    }

    @Test
    fun `matches reads any order and the wildcard`() {
        assertTrue(strokes.matches('必', "pnz", StrokeKeys.WILDCARD))
        assertTrue(strokes.matches('必', "n*n", StrokeKeys.WILDCARD))
        assertTrue(strokes.matches('人', "pn", StrokeKeys.WILDCARD, whole = true))
        assertTrue(!strokes.matches('人', "p", StrokeKeys.WILDCARD, whole = true))
        assertTrue(strokes.matches('人', "", StrokeKeys.WILDCARD))
        assertTrue(!strokes.matches('猫', "", StrokeKeys.WILDCARD))
    }

    @Test
    fun `words go by each character's first strokes, likeliest first`() {
        val words = strokeWords(strokes)
        assertEquals(listOf("中国"), words.find(listOf("sz", "sz")).toList())
        assertEquals(listOf("人口", "人心"), words.find(listOf("p", "")).toList())
        assertEquals(listOf("人心"), words.find(listOf("p", "nz")).toList())
        // 必's Taiwan order puts it under p as well: no word of it here
        assertEquals(listOf("人口", "人心"), words.find(listOf("*", "")).filter { it.startsWith("人") }.toList())
        assertEquals(emptyList<String>(), words.find(listOf("h")).toList())
        assertEquals(emptyList<String>(), words.find(listOf("x", "")).toList())
        assertTrue(words.build() > 0)
        assertTrue(words.matches("人心", listOf("pn", "n")))
        assertTrue(!words.matches("人心", listOf("pn")))
    }

    @Test
    @Uat("TBL-71")
    fun `words go by the score given, each asked once as the buckets are made`() {
        val data = strokeData
        val asked = HashMap<Int, Int>()
        // 人心 above 人口 by the score given, not the model's
        val words = StrokeWords(strokes, data.vocabulary.size, data.vocabulary::word, StrokeWords.Score { id ->
            asked.merge(id, 1, Int::plus)
            if (data.vocabulary.word(id) == "人心") 0f else data.model.score(id)
        })
        assertEquals(listOf("人心", "人口"), words.find(listOf("p", "")).toList())
        assertEquals(listOf("人心", "人口"), words.find(listOf("pn", "")).toList())
        assertEquals(setOf(1), asked.values.toSet())
    }

    @Test
    fun `a first part few characters start walks their words, as the buckets find them`() {
        val words = strokeWords()
        assertEquals(listOf("中国"), words.find(listOf("szhs", "")).toList())
        // a wildcard inside: the buckets
        assertEquals(listOf("中国"), words.find(listOf("szh*", "")).toList())
        assertEquals(listOf("人口", "人心"), words.find(listOf("pn", "")).toList())
        assertEquals(words.find(listOf("pn", "")).toList(), words.find(listOf("p*", "")).toList())
        assertEquals(listOf("人心"), words.find(listOf("pn", "nz")).toList())
    }

    @Test
    @Uat("TBL-92")
    fun `words past four characters are one list walked likeliest first, up to twelve`() {
        val twelve = "一二三十王大天人口日中国"
        val data = PinyinDataBuilder().apply {
            unigram("<unk>", -7f, 0f)
            val chars = twelve + "心"
            chars.forEach { unigram(it.toString(), -3f, 0f) }
            listOf("中国人口心" to -5f, "中国人心口" to -4f, twelve to -6f, twelve + "心" to -6f).forEach { (w, p) -> unigram(w, p, 0f) }
            chars.forEach { entry(it.toString(), syl("a")) }
            listOf("中国人口心", "中国人心口", twelve, twelve + "心").forEach { w -> entry(w, syl(*Array(w.length) { "a" })) }
        }.build().let { PinyinData.load(ByteBuffer.wrap(it.toByteArray())) }
        val words = StrokeWords.of(strokeTable(data = data), data)
        assertEquals(listOf("中国人心口", "中国人口心"), words.find(listOf("s", "s", "p", "", "")).toList())
        assertEquals(listOf("中国人口心"), words.find(listOf("sz", "s", "pn", "sz", "nz")).toList())
        assertEquals(listOf("中国人心口"), words.find(listOf("s", "s", "p", "n", "s")).toList())
        assertEquals(listOf(twelve), words.find(twelve.map { "" }).toList())
        assertEquals(emptyList<String>(), words.find((twelve + "心").map { "" }).toList())
        assertEquals(listOf("中国人心口"), words.find(listOf("s", "s", "p", "", ""), most = 1).toList())
    }

    // 人心 rare whole but likely split (心 after 人); 人口 likelier whole; 二二 past the model's words, rarer split than `<unk>`
    private val splitData: PinyinData by lazy {
        PinyinDataBuilder().apply {
            unigram("<unk>", -7f, 0f)
            listOf("人" to -2.2f, "口" to -3.1f, "心" to -3.0f, "二" to -4.0f, "人口" to -3.8f, "人心" to -6.0f).forEach { (w, p) -> unigram(w, p, 0f) }
            bigram("人", "心", -0.5f, 0f)
            mapOf("人" to arrayOf("ren"), "口" to arrayOf("kou"), "心" to arrayOf("xin"), "二" to arrayOf("er"), "人口" to arrayOf("ren", "kou"),
                "人心" to arrayOf("ren", "xin"), "二二" to arrayOf("er", "er")).forEach { (w, r) -> entry(w, syl(*r)) }
        }.build().let { PinyinData.load(ByteBuffer.wrap(it.toByteArray())) }
    }

    @Test
    @Uat("TBL-71")
    fun `a word scores as split where likelier, else whole, one past the model's as unknown`() {
        val data = splitData
        val score = StrokeWords.splitScore(data)
        fun id(w: String) = (0 until data.vocabulary.size).first { data.vocabulary.word(it) == w }
        val split = TextWords(data.model, data.wordIndex).logProb("人心", NO_WORD, NO_WORD)
        assertTrue("$split", split > data.model.score(id("人口")))
        assertEquals(split, score(id("人心")), 0f)
        assertEquals(data.model.score(id("人口")), score(id("人口")), 0f)
        assertEquals(data.model.unknownScore, score(id("二二")), 0f)
        // as 笔画 lists them: 人心 by its split ahead of 人口, whole likelier than 人心's whole
        val strokes = strokeTable(data = data)
        assertEquals(listOf("人心", "人口"), StrokeWords.of(strokes, data).find(listOf("p", "")).toList())
        assertEquals(listOf("二二"), StrokeWords.of(strokes, data).find(listOf("hh", "hh")).toList())
    }

    @Test
    fun `words dropped while their buckets are made stop and make none again`() {
        val many = List(DROPPED_WORDS) { "人口" }
        var asked = 0
        lateinit var words: StrokeWords
        words = StrokeWords(strokes, many.size, many::get, StrokeWords.Score {
            // 笔画 left as the making is under way
            if (++asked == 1) words.drop()
            -3f
        })
        assertEquals(0, words.build())
        assertTrue("$asked asked", asked <= StrokeWords.DROP_CHECKED + 1)
        assertFalse(words.built)
        assertFalse(words.making)
        // a lookup starts no making aside
        assertFalse(words.ready())
        assertFalse(words.making)
        assertEquals(0, words.build())
    }

    @Test
    fun `a making dropped among words in no bucket stops too, and one of few words before its sorts`() {
        // one word in a bucket, then single characters: nothing is scored after the first
        val many = listOf("人口") + List(DROPPED_WORDS) { "人" }
        var looked = 0
        lateinit var words: StrokeWords
        words = StrokeWords(strokes, many.size, many::get, StrokeWords.Score { words.drop(); -3f }, length = StrokeWords.Length { looked++; many[it].length })
        assertEquals(0, words.build())
        // the counting pass looks at each word once; the placing pass stops at the next check
        assertTrue("$looked looked", looked <= many.size + StrokeWords.DROP_CHECKED + 1)
        assertFalse(words.built)
        val two = listOf("人口", "人口")
        lateinit var few: StrokeWords
        few = StrokeWords(strokes, two.size, two::get, StrokeWords.Score { few.drop(); -3f })
        assertEquals(0, few.build())
        assertFalse(few.built)
    }

    private companion object {
        // past a making's check whether it was dropped
        const val DROPPED_WORDS = 2 * (StrokeWords.DROP_CHECKED + 1)
    }
}

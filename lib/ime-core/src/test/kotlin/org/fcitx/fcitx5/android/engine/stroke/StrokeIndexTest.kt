/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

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
}

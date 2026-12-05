/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.data.pinyinDataOf
import org.fcitx.fcitx5.android.engine.pinyin.Fuzzy
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme.Companion.XIAOHE
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.pinyin.TouchBoxes
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.junit.Assert.assertEquals
import org.junit.Test

/** The preedit tells which syllables were read other than as typed: a slip, a misspelling; not a fuzzy sound. */
class PinyinSessionPreeditMarksTest {

    private val data = pinyinDataOf(
        Triple("你好", "ni hao", -3f),
        Triple("你", "ni", -2.5f),
        Triple("好", "hao", -2.5f),
        Triple("谢谢", "xie xie", -3f),
        Triple("句", "ju", -3f),
        Triple("中国", "zhong guo", -3f),
        Triple("那", "na", -3f),
    )

    private fun session(segmenter: Segmenter, spell: Boolean = false) = PinyinSession(data, segmenter, spell = spell, prediction = false)

    private val qwerty = { keys: String -> keys.map { if (it in 'a'..'z') TouchBoxes.tap(TouchBoxes.QWERTY, it) else null } }

    private fun Session.tap(keys: String, touches: List<Touch?> = qwerty(keys)): Snapshot = keys.indices.map { apply(Key(keys[it], touch = touches[it])) }.last()

    private fun Snapshot.marked() = preeditMarks.map { preedit.substring(it.first, it.last + 1) }

    @Test
    @Uat("PY-183")
    fun aSlipInFullPinyinIsMarked() {
        val s = session(PinyinSegmenter(neighbours = true))
        val shown = s.tap("nihso", qwerty("nihso").toMutableList().also { it[3] = TouchBoxes.tap(TouchBoxes.QWERTY, 's', dx = -0.45f) })
        assertEquals("ni hao", shown.preedit)
        assertEquals(listOf("hao"), shown.marked())
        // a part taken: the mark moves on past it
        val taken = s.apply(Action.Pick(s.candidates(0, 20).indexOfFirst { it.text == "你" }))
        assertEquals("你hao", taken.preedit)
        assertEquals(listOf("hao"), taken.marked())
    }

    @Test
    @Uat("PY-183")
    fun aMisspellingIsMarkedAsTyped() {
        val s = session(PinyinSegmenter())
        val shown = s.tap("zhonguo", List(7) { null })
        assertEquals(listOf("zhon"), shown.marked())
    }

    @Test
    @Uat("SP-92", "PY-183")
    fun shuangpinsSlipAndUsTypoAreMarked() {
        val unpaired = session(ShuangpinSegmenter(XIAOHE, neighbours = true, initialsAlone = false, unpairedSlips = true), spell = true)
        val shown = unpaired.tap("xoxp")
        assertEquals("谢谢", shown.candidates[0])
        assertEquals("xie xie", shown.preedit)
        assertEquals(listOf(0..2), shown.preeditMarks)
        val ju = session(ShuangpinSegmenter(XIAOHE), spell = true).tap("jv", List(2) { null })
        assertEquals("句", ju.candidates[0])
        assertEquals(listOf(ju.preedit), ju.marked())
    }

    @Test
    fun typedAsMeantOrByAFuzzySoundIsNotMarked() {
        assertEquals(emptyList<IntRange>(), session(PinyinSegmenter(neighbours = true)).tap("nihao").preeditMarks)
        val fuzzy = session(PinyinSegmenter(setOf(Fuzzy.L_N))).tap("la", List(2) { null })
        assertEquals("那", fuzzy.candidates[0])
        assertEquals(emptyList<IntRange>(), fuzzy.preeditMarks)
    }
}

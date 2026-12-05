/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.glide.GlideLayout
import org.fcitx.fcitx5.android.engine.glide.GlideReading
import org.fcitx.fcitx5.android.engine.glide.GlideSession
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnTo
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.Segmenter
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinSegmenter
import org.fcitx.fcitx5.android.engine.pinyin.SyllableGraph
import org.fcitx.fcitx5.android.engine.pinyin.T9Segmenter
import org.fcitx.fcitx5.android.engine.session.Action.Demote
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Pin
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.fcitx.fcitx5.android.engine.session.Action.Unpin
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A glide ranks by what was learned under the full pinyin its letters spell, as tapping that pinyin does: picks, pins, 往后排. */
class PinyinSessionGlideHabitTest {
    private val data = sessionTestData()
    private val learner = Learner(data)

    private fun session(segmenter: Segmenter = PinyinSegmenter(), kind: String = Kinds.FULL, learning: Boolean = true) = PinyinSession(
        data, segmenter, spell = segmenter !is PinyinSegmenter, pageSize = PinyinSession.DEFAULT_PAGE_SIZE, prediction = false, user = learner.model,
        learnTo = if (learning) learner.learnTo(kind) else LearnTo(),
    )

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.last()

    private fun Session.glide(keys: String): Snapshot = keys.map { apply(Key(it, glided = true)) }.last()

    private fun Session.pick(text: String, shown: Snapshot) {
        apply(Select(shown.candidates.indexOf(text).also { check(it >= 0) { "$text in ${shown.candidates}" } }))
        apply(Reset)
    }

    private val ni = Code(Kinds.FULL, "ni")

    @Test
    @Uat("PY-182")
    fun aGlideRanksByWhatTappingFullPinyinLearned() {
        val s = session()
        val fresh = s.glide("xian").candidates
        assertEquals("先", fresh.first())
        // nothing learned: as the list was with no learning at all
        assertEquals(session(learning = false).glide("xian").candidates, fresh)
        s.apply(Reset)
        repeat(2) { s.pick("西安", s.type("xian")) }
        val glided = s.glide("xian")
        assertEquals("西安", glided.candidates.first())
        assertEquals(Code(Kinds.FULL, "xian"), s.why(0)?.code)
    }

    @Test
    fun picksByGlideRankTappingAndGlidingAlike() {
        val s = session()
        repeat(2) { s.pick("西安", s.glide("xian")) }
        assertEquals("西安", s.glide("xian").candidates.first())
        s.apply(Reset)
        assertEquals("西安", s.type("xian").candidates.first())
    }

    @Test
    fun aPinMadeOnAGlideIsFullPinyinsAndShownThere() {
        val s = session()
        val shown = s.glide("ni")
        assertEquals("拟", s.apply(Pin(shown.candidates.indexOf("拟"))).candidates.first())
        assertEquals(Words.of("拟", "ni"), learner.log.state.pins[ni])
        s.apply(Reset)
        assertEquals("拟", s.type("ni").candidates.first())
        s.apply(Reset)
        s.glide("ni")
        assertTrue(Offer.UNPIN in s.offers(0))
        assertEquals("你", s.apply(Unpin(0)).candidates.first())
    }

    @Test
    @Uat("PY-182")
    fun aGlidedWordIsDemotedTillPicked() {
        val s = session()
        val fresh = s.glide("ni").candidates
        assertTrue(Offer.DEMOTE in s.offers(0))
        val moved = s.apply(Demote(0)).candidates
        assertTrue("$moved", moved.indexOf("你") > moved.indexOf("拟"))
        assertEquals(mapOf(ni to setOf(Words.of("你", "ni"))), learner.log.state.demoted)
        assertTrue(Offer.UNDEMOTE in s.offers(moved.indexOf("你")))
        s.apply(Reset)
        // tapped full pinyin too; then a pick on a glide lifts it
        assertEquals(moved, s.type("ni").candidates)
        s.apply(Reset)
        s.pick("你", s.glide("ni"))
        assertEquals(fresh, s.glide("ni").candidates)
        assertTrue(learner.log.state.demoted.isEmpty())
    }

    // 双拼's and the nine keys' glides type other letters, yet spell the same full pinyin
    @Test
    fun shuangpinAndNineKeyGlidesRankAsFullPinyin() {
        val full = session()
        full.type("ni")
        full.apply(Pin(full.candidates(0, 10).indexOfFirst { it.text == "拟" }))
        val sp = session(ShuangpinSegmenter(ShuangpinScheme.ZIRANMA), Kinds.shuangpin("Ziranma"))
        assertEquals("拟", sp.glide("ni").candidates.first())
        sp.apply(Reset)
        // tapped 双拼 keys are its own
        assertEquals("你", sp.type("ni").candidates.first())
        val nine = session(T9Segmenter(abbreviations = false), Kinds.nineKeys(NineKeyLetters.STANDARD.tag()))
        for (c in "ni") nine.apply(Action.Letter(c, glided = true))
        assertEquals("拟", nine.candidates(0, 1).single().text)
    }

    // the other readings a glide puts after the first are no keys' words: no 往后排 on them; the session's own after them have it
    @Test
    fun aGlidesOtherReadingsAreNotDemoted() {
        val pinyin = session()
        val readings = listOf(GlideReading("ni", "你", 0f, "ni"), GlideReading("xian", "先", -1f, "xian"))
        val glide = GlideSession(pinyin, Key(SyllableGraph.SEPARATOR)) { _, _ -> readings }
        val shown = glide.apply(glide.read(Glide(floatArrayOf(0f, 0f), GlideLayout.QWERTY))).candidates
        assertEquals(listOf("你", "先", "拟"), shown.take(3))
        assertFalse(Offer.DEMOTE in glide.offers(1))
        assertTrue(Offer.DEMOTE in glide.offers(2))
        glide.apply(Demote(2))
        assertEquals(mapOf(ni to setOf(Words.of("拟", "ni"))), learner.log.state.demoted)
    }
}

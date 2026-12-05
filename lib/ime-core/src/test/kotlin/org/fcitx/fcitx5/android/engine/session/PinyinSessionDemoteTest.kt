/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.pinyin.PinyinSegmenter
import org.fcitx.fcitx5.android.engine.session.Action.Demote
import org.fcitx.fcitx5.android.engine.session.Action.Key
import org.fcitx.fcitx5.android.engine.session.Action.Pin
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 往后排 in pinyin: the word goes past the first page under the keys typed, till it is picked there. */
class PinyinSessionDemoteTest {
    private val data = sessionTestData()
    private val learner = Learner(data)

    private fun session(pageSize: Int = PinyinSession.DEFAULT_PAGE_SIZE) =
        PinyinSession(data, PinyinSegmenter(), pageSize = pageSize, prediction = false, user = learner.model, learnTo = learner.learnTo())

    private fun Session.type(keys: String): Snapshot = keys.map { apply(Key(it)) }.last()

    private val ni = Code(Kinds.FULL, "ni")

    @Test
    @Uat("PY-180")
    fun aDemotedWordGoesPastTheFirstPageTillPicked() {
        val s = session()
        val fresh = s.type("ni").candidates
        assertEquals("你", fresh.first())
        assertTrue(Offer.DEMOTE in s.offers(0))
        val moved = s.apply(Demote(0)).candidates
        assertEquals(fresh.size, moved.size)
        assertTrue("$moved", moved.indexOf("你") > moved.indexOf("拟"))
        assertEquals(mapOf(ni to setOf(Words.of("你", "ni"))), learner.log.state.demoted)
        val at = moved.indexOf("你")
        assertTrue(Offer.UNDEMOTE in s.offers(at))
        assertFalse(Offer.DEMOTE in s.offers(at))
        assertTrue(s.why(at)!!.demoted)
        s.apply(Reset)
        // typed again: still past it; picked there, back
        val again = s.type("ni").candidates
        assertEquals(moved, again)
        assertEquals("你", s.apply(Select(again.indexOf("你"))).commit)
        s.apply(Reset)
        assertEquals("你", s.type("ni").candidates.first())
        assertTrue(learner.log.state.demoted.isEmpty())
    }

    @Test
    fun undemotedItComesBack() {
        val s = session()
        val fresh = s.type("ni").candidates
        val moved = s.apply(Demote(0)).candidates
        assertEquals(fresh, s.apply(Demote(moved.indexOf("你"), on = false)).candidates)
        assertTrue(learner.log.state.demoted.isEmpty())
    }

    // a page of one: only the first is offered it; the second is past the first page already
    @Test
    @Uat("PY-180")
    fun onlyTheFirstPageIsOfferedIt() {
        val s = session(pageSize = 1)
        val shown = s.type("ni").candidates
        assertTrue(Offer.DEMOTE in s.offers(0))
        assertFalse(Offer.DEMOTE in s.offers(shown.indexOf("拟")))
        assertEquals("拟", s.apply(Demote(0)).candidates.first())
    }

    @Test
    fun aPinnedWordIsNotDemotedAndAPinLiftsADemotion() {
        val s = session()
        s.type("ni")
        s.apply(Pin(0))
        assertFalse(Offer.DEMOTE in s.offers(0))
        assertEquals("你", s.apply(Demote(0)).candidates.first())
        assertTrue(learner.log.state.demoted.isEmpty())
        s.apply(Reset)
        val shown = s.type("ni").candidates
        val at = shown.indexOf("拟")
        s.apply(Demote(at))
        assertEquals(setOf(Words.of("拟", "ni")), learner.log.state.demoted[ni])
    }

    // pinned and demoted at once, as an undone pick that had ended the demotion leaves it: the pin wins, and why says so
    @Test
    fun pinnedAndDemotedThePinWins() {
        val pinning = session()
        pinning.type("ni")
        pinning.apply(Pin(0))
        learner.log.demote(ni, "你", "ni", on = true)
        assertEquals(setOf(Words.of("你", "ni")), learner.log.state.demoted[ni])
        val s = session()
        assertEquals("你", s.type("ni").candidates.first())
        assertFalse(Offer.UNDEMOTE in s.offers(0))
        assertTrue(Offer.UNPIN in s.offers(0))
        assertEquals(HabitRanker.Tier.PINNED, s.why(0)?.tier)
        assertEquals(false, s.why(0)?.demoted)
    }

    // the sentence's first (Enter and the space) is not the demoted word where another is there
    @Test
    fun theFirstIsAnotherWord() {
        val s = session()
        s.type("ni")
        val first = s.apply(Demote(0)).candidates.first()
        s.apply(Reset)
        s.type("ni")
        assertEquals(first, s.apply(Select(0)).commit)
    }
}

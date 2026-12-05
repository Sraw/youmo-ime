/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 往后排 in strokes: the first page's word goes past it, the next pick of it takes it back. */
class StrokeDemoteTest {
    private val learner = Learner(strokeData)
    private val s = strokeSession(learner, StrokeSession.Options(pageSize = 2))

    private fun all() = s.candidates(0, 1000).map { it.text }

    // as the screen's keys send them
    private fun type(keys: String) = keys.map { s.apply(Action.Key(StrokeKeys.CHARS[Strokes.KEYS.indexOf(it)])) }.last()

    @Test
    @Uat("TBL-87")
    fun aDemotedWordGoesPastTheFirstPageTillPicked() {
        type("sz")
        val shown = all()
        assertTrue("$shown", shown.size > 3)
        val first = shown[0]
        assertTrue(Offer.DEMOTE in s.offers(0))
        assertFalse(Offer.DEMOTE in s.offers(2))
        s.apply(Action.Demote(0))
        val moved = all()
        assertEquals(listOf(shown[1], shown[2], first) + shown.drop(3), moved)
        assertTrue(Offer.UNDEMOTE in s.offers(2))
        assertTrue(s.why(2)!!.demoted)
        s.apply(Action.Reset)
        type("sz")
        assertEquals(moved, all())
        assertEquals(first, s.apply(Action.Pick(2)).commit)
        s.apply(Action.Reset)
        type("sz")
        assertEquals(first, all()[0])
    }

    /** A traditional form shown (臺 for 台; here 天 for a made-up 夭) is demoted by its simplified text: its pin ends that too. */
    @Test
    fun aConvertedWordDemotedThenPinnedIsDemotedNoMore() {
        val t = strokeSession(Learner(strokeData), StrokeSession.Options(pageSize = 2), simplify = { it.replace('天', '夭') })
        "hhpn".forEach { t.apply(Action.Key(StrokeKeys.CHARS[Strokes.KEYS.indexOf(it)])) }
        val at = t.candidates(0, 2).indexOfFirst { it.text == "天" }
        assertTrue(at >= 0)
        t.apply(Action.Demote(at))
        val now = t.candidates(0, 1000).indexOfFirst { it.text == "天" }
        assertTrue(t.why(now)!!.demoted)
        t.apply(Action.Pin(now))
        val pinned = t.candidates(0, 1000).indexOfFirst { it.text == "天" }
        assertEquals(0, pinned)
        assertFalse(Offer.UNDEMOTE in t.offers(pinned))
        assertFalse(t.why(pinned)?.demoted == true)
    }
}

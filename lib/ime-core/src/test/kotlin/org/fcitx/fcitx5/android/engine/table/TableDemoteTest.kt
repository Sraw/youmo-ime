/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.table

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.handwriting.handwritingData
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Learner
import org.fcitx.fcitx5.android.engine.learn.Words
import org.fcitx.fcitx5.android.engine.session.Action.Demote
import org.fcitx.fcitx5.android.engine.session.Action.Pin
import org.fcitx.fcitx5.android.engine.session.Action.Reset
import org.fcitx.fcitx5.android.engine.session.Action.Select
import org.fcitx.fcitx5.android.engine.session.Offer
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 往后排 in a table: past the first page under the code typed, till picked there; a pin wins. */
class TableDemoteTest {
    private val wubi = dictionary("a 工", "a 戈", "a 匚", "aa 式", "kkkk 叫", "kkkk 员", "g 高")
    private val learner = Learner(handwritingData)
    private val kind = Kinds.table("wubi")

    private fun session(pageSize: Int = 5) =
        TableSession(wubi, TableOptions.WUBI.copy(autoSelect = false, pageSize = pageSize), language = learning(learner))

    @Test
    @Uat("TBL-86")
    fun aDemotedWordGoesPastTheFirstPageTillPicked() {
        val t = session()
        assertEquals(listOf("叫", "员"), t.type("kkkk").second.candidates)
        assertTrue(Offer.DEMOTE in t.offers(0))
        assertEquals(listOf("员", "叫"), t.apply(Demote(0)).candidates)
        assertEquals(mapOf(Code(kind, "kkkk") to setOf(Words.of("叫", ""))), learner.log.state.demoted)
        assertTrue(Offer.UNDEMOTE in t.offers(1))
        assertTrue(t.why(1)!!.demoted)
        t.apply(Reset)
        assertEquals(listOf("员", "叫"), t.type("kkkk").second.candidates)
        assertEquals("叫", t.apply(Select(1)).commit)
        t.apply(Reset)
        assertEquals(listOf("叫", "员"), t.type("kkkk").second.candidates)
    }

    @Test
    fun onlyTheFirstPageIsOfferedItAndItGoesToTheSecond() {
        val t = session(pageSize = 1)
        t.type("a")
        val shown = t.candidates(0, 100).map { it.text }
        assertEquals("工", shown.first())
        assertFalse(Offer.DEMOTE in t.offers(1))
        t.apply(Demote(0))
        val moved = t.candidates(0, 100).map { it.text }
        assertEquals(listOf(shown[1], "工") + shown.drop(2), moved)
        t.apply(Demote(1, on = false))
        assertEquals(shown, t.candidates(0, 100).map { it.text })
    }

    @Test
    fun aPinnedWordIsNotDemoted() {
        val t = session()
        t.type("kkkk")
        t.apply(Pin(1))
        assertFalse(Offer.DEMOTE in t.offers(0))
        assertEquals(listOf("员", "叫"), t.apply(Demote(0)).candidates)
        assertTrue(learner.log.state.demoted.isEmpty())
    }
}

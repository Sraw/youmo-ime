/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.learn.HabitRanker.Tier
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Learn
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Line
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Phrase
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Report
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Said
import org.fcitx.fcitx5.android.input.learning.CandidateMenu.Words
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/** 國家 is shown at 3, the engine's word is 国家. */
class CandidateMenuTest {

    private fun menu(vararg items: MenuItem, kind: WordKind = WordKind.DICTIONARY, why: Why? = null, scope: BlockScope = BlockScope.EVERYWHERE) =
        LearningResult.Menu("国家", kind, items.toList(), why, scope)

    private fun lines(menu: LearningResult, paged: Boolean = false) = CandidateMenu.lines(menu, 3, "國家", paged)

    private fun reason(why: Why?) = lines(menu(MenuItem.WHY, why = why))!!.single().then!!.first().label

    @Test
    fun everyItemActsOnTheEnginesWordAndSaysTheShownOne() {
        val acts = mapOf(
            MenuItem.DELETE to Triple(Words.LEARNING_FORGET, LearningOp.Delete(3, "国家"), Words.LEARNING_DONE_FORGET),
            MenuItem.PIN to Triple(Words.LEARNING_PIN, LearningOp.Pin(3, "国家"), Words.LEARNING_DONE_PIN),
            MenuItem.UNPIN to Triple(Words.LEARNING_UNPIN, LearningOp.Unpin(3, "国家"), Words.LEARNING_DONE_UNPIN),
            MenuItem.DEMOTE to Triple(Words.LEARNING_DEMOTE, LearningOp.Demote(3, "国家"), Words.LEARNING_DONE_DEMOTE),
            MenuItem.UNDEMOTE to Triple(Words.LEARNING_UNDEMOTE, LearningOp.Demote(3, "国家", on = false), Words.LEARNING_DONE_UNDEMOTE),
            MenuItem.DELETE_PHRASE to Triple(Words.LEARNING_DELETE_PHRASE, LearningOp.Unpin(3, "国家"), Words.LEARNING_DONE_DELETE_PHRASE),
            MenuItem.DELETE_COMMON_WORD to
                Triple(Words.LEARNING_DELETE_COMMON_WORD, LearningOp.Unpin(3, "国家"), Words.LEARNING_DONE_DELETE_COMMON_WORD),
            MenuItem.NO_PREDICT to Triple(Words.LEARNING_NO_PREDICT, LearningOp.NoPredict(3, "国家"), Words.LEARNING_DONE_NO_PREDICT),
        )
        assertEquals(
            acts.values.map { (label, op, done) -> Line(Said(label), Learn(op, Said(done, "國家"))) },
            lines(menu(*acts.keys.toTypedArray())),
        )
        val delete = LearningOp.Delete(3, "国家")
        assertEquals(
            listOf(Line(Said(Words.LEARNING_DELETE), Learn(LearningOp.OnPage(delete), Said(Words.LEARNING_DONE_DELETE, "國家")))),
            lines(menu(MenuItem.DELETE, kind = WordKind.ADDED), paged = true),
        )
    }

    @Test
    fun aBlockAsksFirstWithCancelUnderTheFinger() {
        val scopes = mapOf(BlockScope.EVERYWHERE to Words.LEARNING_BLOCK_EVERYWHERE, BlockScope.UNDER_CODE to Words.LEARNING_BLOCK_UNDER_CODE)
        for ((scope, says) in scopes) {
            val line = lines(menu(MenuItem.BLOCK, scope = scope))!!.single()
            assertNull(line.act)
            val block = Learn(LearningOp.Block(3, "国家"), Said(Words.LEARNING_DONE_BLOCK, "國家"))
            assertEquals(
                listOf(Line(Said(says, "國家"), enabled = false), Line(Said(Words.CANCEL)), Line(Said(Words.LEARNING_BLOCK_CONFIRM), block)),
                line.then,
            )
        }
    }

    @Test
    fun whySaysTheReasonAndOffersTheReport() {
        val report = lines(menu(MenuItem.WHY))!!.single().then!![1]
        assertEquals(Line(Said(Words.LEARNING_COPY_REPORT), Report(LearningOp.Report(3, "國家"), Said(Words.LEARNING_REPORT_COPIED))), report)
        val plain = mapOf(
            Tier.PINNED to Words.LEARNING_WHY_PINNED,
            Tier.FIRST_HERE to Words.LEARNING_WHY_FIRST_HERE,
            Tier.ACROSS to Words.LEARNING_WHY_ACROSS,
            Tier.ALONE to Words.LEARNING_WHY_ALONE,
            Tier.FLOORED to Words.LEARNING_WHY_FLOORED,
            Tier.LIFTED to Words.LEARNING_WHY_LIFTED,
            Tier.MINE to Words.LEARNING_WHY_MINE,
            Tier.IMPORTED to Words.LEARNING_WHY_IMPORTED,
            Tier.DICTIONARY to Words.LEARNING_WHY_DICTIONARY,
        )
        for ((tier, words) in plain) assertEquals(Said(words), reason(Why(tier, uses = 4)))
        assertEquals(Said(Words.LEARNING_WHY_USED, count = 4), reason(Why(Tier.USED, uses = 4)))
        assertEquals(Said(Words.LEARNING_WHY_PHRASE, count = 4), reason(Why(null, uses = 4, whole = "国家大事")))
        assertEquals(Words.LEARNING_WHY_REMEMBERED to 4, reason(Why(Tier.USED, uses = 4, remembered = true)).let { it.words to it.count })
        assertEquals(Said(Words.LEARNING_WHY_LONG), reason(Why(Tier.MINE, long = true)))
        assertEquals(Said(Words.LEARNING_WHY_DEMOTED), reason(Why(Tier.PINNED, demoted = true)))
        assertEquals(Said(Words.LEARNING_WHY_UNKNOWN), reason(null))
    }

    @Test
    fun noMenuHasNoLinesAndForgetsNothing() {
        for (none in listOf(LearningResult.Unavailable, LearningResult.Failed)) {
            assertNull(lines(none))
            assertNull(CandidateMenu.forget(none, 3, "國家", false))
        }
        assertNull(lines(menu()))
        assertNull(CandidateMenu.forget(menu(MenuItem.PIN), 3, "國家", false))
        assertEquals(
            Learn(LearningOp.Delete(3, "国家"), Said(Words.LEARNING_DONE_FORGET, "國家")),
            CandidateMenu.forget(menu(MenuItem.PIN, MenuItem.DELETE), 3, "國家", false),
        )
    }

    @Test
    fun onlyTheUsersOwnPhraseIsEditedOrDeleted() {
        assertEquals(listOf(Phrase.COMMIT, Phrase.COPY), CandidateMenu.phraseLines(mine = false).map { it.act })
        val mine = CandidateMenu.phraseLines(mine = true)
        assertEquals(listOf(Phrase.COMMIT, Phrase.COPY, Phrase.EDIT, Phrase.DELETE), mine.map { it.act })
        assertEquals(listOf(null, Phrase.RESTORE), mine.last().then!!.map { it.act })
    }
}

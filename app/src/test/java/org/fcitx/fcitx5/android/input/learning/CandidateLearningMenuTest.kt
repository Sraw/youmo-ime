/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import kotlinx.coroutines.test.runTest
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostConnection
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.Tier
import org.fcitx.fcitx5.android.engine.learn.control.BlockScope
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.fcitx.fcitx5.android.ui.main.settings.placeholder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

@RunWith(RobolectricTestRunner::class)
class CandidateLearningMenuTest {
    // the app's strings are not in a unit test's resources: each answered by its id
    private val context = PlaceholderStrings(RuntimeEnvironment.getApplication())

    private fun menu(kind: WordKind, why: Why = Why(Tier.USED, 3)) = LearningResult.Menu(
        "指导", kind, listOf(MenuItem.DELETE, MenuItem.BLOCK, MenuItem.PIN, MenuItem.WHY), why, BlockScope.EVERYWHERE
    )

    @Test
    fun theEnginesMenuIsWordedHere() = runTest {
        val connection = FakeHostConnection(this)
        // the ops themselves, not their text: a field renamed is not a behaviour changed
        val ops = mutableListOf<LearningOp>()
        connection.api.learned = { ops += it; if (it is LearningOp.Menu) menu(WordKind.DICTIONARY) else LearningResult.Done(1) }
        val menu = CandidateLearningMenu(context, connection, this) { _, _ -> error("no act yet") }
        val lines = menu.lines(2, "指导", paged = false)!!
        assertEquals(
            listOf(R.string.learning_forget, R.string.learning_block, R.string.learning_pin, R.string.learning_why).map(::placeholder),
            lines.map { it.label.toString() },
        )
        val confirm = lines[1].pick()!!
        assertFalse(confirm[0].enabled)
        assertEquals(placeholder(R.string.learning_block_everywhere), confirm[0].label)
        // never under the finger that picked the row: a cancel there
        assertEquals(placeholder(android.R.string.cancel), confirm[1].label)
        assertEquals(placeholder(R.string.learning_block_confirm), confirm[2].label)
        // a slow double tap is no block
        assertNull(confirm[1].pick())
        testScheduler.advanceUntilIdle()
        val why = lines[3].pick()!!
        assertEquals(placeholder(R.plurals.learning_why_used), why[0].label)
        assertEquals(placeholder(R.string.learning_copy_report), why[1].label)
        assertEquals(listOf<LearningOp>(LearningOp.Menu(2, "指导")), ops)
    }

    @Test
    fun aTablesRememberedWordSaysSo() = runTest {
        val connection = FakeHostConnection(this)
        val why = Why(Tier.USED, 2, Code(Kinds.table(InputMethodCatalog.WUBI), "iije"), remembered = true)
        connection.api.learned = { menu(WordKind.DICTIONARY, why) }
        val lines = CandidateLearningMenu(context, connection, this) { _, _ -> error("not shown") }.lines(1, "汪小明", paged = false)!!
        assertEquals(placeholder(R.plurals.learning_why_remembered), lines.last().pick()!![0].label)
    }

    @Test
    fun theUsersOwnWordIsDeleted() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { menu(WordKind.MINE) }
        val lines = CandidateLearningMenu(context, connection, this) { _, _ -> error("not shown") }.lines(0, "指导", paged = true)!!
        assertEquals(placeholder(R.string.learning_delete), lines.first().label)
        assertEquals("learning(OnPage(op=Menu(index=0, text=指导)))", connection.api.calls.single())
    }

    @Test
    fun noMenuWhereTheEngineHasNone() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { LearningResult.Unavailable }
        val menu = CandidateLearningMenu(context, connection, this) { _, _ -> error("not shown") }
        assertNull(menu.lines(0, "a", paged = false))
        assertFalse(menu.forget(0, "a", paged = false))
        connection.api.learned = { LearningResult.Menu("a", WordKind.DICTIONARY, emptyList(), null, BlockScope.EVERYWHERE) }
        assertNull(menu.lines(0, "a", paged = false))
    }

    @Test
    fun anActIsSaidWithTheTokenThatTakesItBack() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { if (it is LearningOp.Menu) menu(WordKind.DICTIONARY) else LearningResult.Done(7) }
        val said = mutableListOf<Pair<String, Long>>()
        val lines = CandidateLearningMenu(context, connection, this) { message, token -> said += message to token }.lines(2, "指導", paged = false)!!
        assertNull(lines[1].pick()!![2].pick())
        testScheduler.advanceUntilIdle()
        assertEquals(placeholder(R.string.learning_done_block) to 7L, said.single())
        // shown converted (指導), the engine's text (指导) named: the engine finds the word it has
        assertEquals("learning(Menu(index=2, text=指導))", connection.api.calls.first())
        assertEquals("learning(Block(index=2, text=指导))", connection.api.calls.last())
    }

    @Test
    @Uat("PY-181")
    fun aDemotionIsWordedDoneWithItsUndoAndSaidInWhy() = runTest {
        val connection = FakeHostConnection(this)
        val demoted = Why(Tier.DICTIONARY, demoted = true)
        val items = listOf(MenuItem.BLOCK, MenuItem.PIN, MenuItem.DEMOTE, MenuItem.UNDEMOTE, MenuItem.WHY)
        connection.api.learned = { if (it is LearningOp.Menu) LearningResult.Menu("是", WordKind.DICTIONARY, items, demoted, BlockScope.EVERYWHERE) else LearningResult.Done(9) }
        val said = mutableListOf<Pair<String, Long>>()
        val lines = CandidateLearningMenu(context, connection, this) { m, t -> said += m to t }.lines(0, "是", paged = false)!!
        assertEquals(
            listOf(R.string.learning_block, R.string.learning_pin, R.string.learning_demote, R.string.learning_undemote, R.string.learning_why).map(::placeholder),
            lines.map { it.label.toString() },
        )
        // done at once, no confirmation
        assertNull(lines[2].pick())
        assertNull(lines[3].pick())
        testScheduler.advanceUntilIdle()
        assertEquals(listOf(placeholder(R.string.learning_done_demote) to 9L, placeholder(R.string.learning_done_undemote) to 9L), said)
        assertEquals("learning(Demote(index=0, text=是, on=true))", connection.api.calls[1])
        assertEquals("learning(Demote(index=0, text=是, on=false))", connection.api.calls[2])
        assertEquals(placeholder(R.string.learning_why_demoted), lines[4].pick()!![0].label)
    }

    @Test
    fun nothingDoneIsSaidWithNothingToUndo() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { if (it is LearningOp.Menu) menu(WordKind.DICTIONARY) else LearningResult.Unavailable }
        val said = mutableListOf<Pair<String, Long>>()
        val menu = CandidateLearningMenu(context, connection, this) { m, t -> said += m to t }
        menu.lines(2, "指导", paged = false)!![2].pick()
        testScheduler.advanceUntilIdle()
        // on the bar, not a toast: an input method's is dropped without the notification permission
        assertEquals(listOf(placeholder(R.string.learning_not_done) to LearningResult.NO_UNDO), said)
    }

    @Test
    fun shiftDeleteForgetsAsTheLongPressWould() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { if ((it as LearningOp.OnPage).op is LearningOp.Menu) menu(WordKind.MINE) else LearningResult.Done(LearningResult.NO_UNDO) }
        val said = mutableListOf<Long>()
        val menu = CandidateLearningMenu(context, connection, this) { _, token -> said += token }
        assertTrue(menu.forget(0, "指導", paged = true))
        testScheduler.advanceUntilIdle()
        assertEquals(listOf(LearningResult.NO_UNDO), said)
        // shown converted, the engine's text named
        assertEquals("learning(OnPage(op=Delete(index=0, text=指导)))", connection.api.calls.last())
    }

    @Test
    fun aReportNotGivenIsSaidNotSilent() = runTest {
        val connection = FakeHostConnection(this)
        connection.api.learned = { if (it is LearningOp.Menu) menu(WordKind.DICTIONARY) else LearningResult.Unavailable }
        val said = mutableListOf<Pair<String, Long>>()
        CandidateLearningMenu(context, connection, this) { m, t -> said += m to t }.lines(2, "指导", paged = false)!![3].pick()!!.last().pick()
        testScheduler.advanceUntilIdle()
        assertEquals(listOf(placeholder(R.string.learning_not_done) to LearningResult.NO_UNDO), said)
    }
}

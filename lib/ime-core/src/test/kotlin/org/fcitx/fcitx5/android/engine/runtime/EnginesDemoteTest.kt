/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.ListedItem
import org.fcitx.fcitx5.android.engine.learn.control.MenuItem
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 往后排 through [Engines.learning]: the menu, the act and its undo, the lexicon page's list. */
class EnginesDemoteTest : EnginesFixture() {
    private val root = MemoryFiles()

    private fun engines() = Engines(::load, root, warmUps = inPlace)

    private fun Engines.texts() = candidates(InputMethodCatalog.PINYIN, 0, 10).map { it.text }

    private fun Engines.op(op: LearningOp) = learning(InputMethodCatalog.PINYIN, op)

    private fun log() = LearnLog.replay(root.file(LearnLog.FILE).read())

    @Test
    @Uat("PY-181", "WD-70")
    fun aDemotionIsMadeFromTheMenuListedAndTakenOff() {
        val engines = engines()
        engines.type(InputMethodCatalog.PINYIN, "ni")
        assertTrue(MenuItem.DEMOTE in (engines.op(LearningOp.Menu(0, "你")) as LearningResult.Menu).items)
        val done = engines.op(LearningOp.Demote(0, "你")) as LearningResult.Done
        assertTrue(engines.texts().indexOf("你") > engines.texts().indexOf("拟"))
        val at = engines.texts().indexOf("你")
        val menu = engines.op(LearningOp.Menu(at, "你")) as LearningResult.Menu
        assertTrue(MenuItem.UNDEMOTE in menu.items && MenuItem.DEMOTE !in menu.items)
        assertTrue(menu.why!!.demoted)
        val listed = (engines.op(LearningOp.ListItems(LearningOp.Listed.DEMOTED)) as LearningResult.Listed).items
        assertEquals(listOf(ListedItem(Code(Kinds.FULL, "ni"), "", "你", "ni", demoted = true)), listed)
        assertEquals(1, (engines.op(LearningOp.Overview) as LearningResult.Overview).demoted)
        // the chip takes it back; done again, the list takes it off
        assertEquals(LearningResult.Done(), engines.op(LearningOp.Undo(done.undo)))
        assertTrue(log().demoted.isEmpty())
        engines.onEvent(InputMethodCatalog.PINYIN, EngineEvent.CHAR, Keyboard.AGAIN)
        assertEquals("你", engines.texts().first())
        engines.op(LearningOp.Demote(0, "你"))
        engines.op(LearningOp.RemoveItems(listed))
        assertTrue(log().demoted.isEmpty())
        engines.close()
    }
}

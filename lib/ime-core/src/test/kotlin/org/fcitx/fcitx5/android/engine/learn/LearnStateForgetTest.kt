/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Forget
import org.fcitx.fcitx5.android.engine.learn.LearnState.Companion.FORGOTTEN
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A [Forget] of a word takes its pieces' habits of following each other in it, and leaves each piece's own. */
class LearnStateForgetTest {
    private val hou = Code(Kinds.FULL, "hou")
    private val monkey = Words.of("猴", "hou")

    @Test
    fun aForgottenWordTakesItsPiecesFollowingEachOther() {
        val s = LearnState()
        for ((p, n) in listOf("莫" to "猴", "我" to "莫", "莫" to "后", "猴" to "子")) {
            s.pairs[LearnState.PairKey(p, n, "")] = LearnState.Counted(3, 1)
        }
        fun after(prev: String) = LearnState.FirstKey(hou, prev)
        s.firsts[after("莫")] = First(monkey, listOf(Words.of("厚", "hou")), 1, 5)
        s.firsts[after("末")] = First(monkey, emptyList(), 1, 5)
        s.firsts[after("")] = First(null, listOf(monkey), 1, 5)
        s.apply(Forget(2, 1, "莫猴"))
        assertEquals(setOf("我" to "莫", "莫" to "后", "猴" to "子"), s.pairs.keys.map { it.prev to it.next }.toSet())
        val f = s.firsts.getValue(after("莫"))
        assertEquals(Triple(null, listOf(Words.of("厚", "hou")), FORGOTTEN), Triple(f.first, f.set, f.lastBy))
        assertEquals(monkey, s.firsts.getValue(after("末")).first)
        assertEquals(listOf(monkey), s.firsts.getValue(after("")).set)
    }

    // a pair of a stretch of the deleted word goes wherever it was learned, a longer word of the user's that holds it stays
    @Test
    fun aStretchLearnedElsewhereGoesAndALongerWordStays() {
        val s = LearnState()
        for ((p, n) in listOf("我" to "爱", "爱" to "猫", "莫" to "猴", "猴" to "子")) {
            s.pairs[LearnState.PairKey(p, n, "")] = LearnState.Counted(3, 1)
        }
        s.apply(LearnRecord.MineRow("莫猴子", Mine("mo'hou'zi", Mine.TAKEN_IN, 0, 1, 1, 1, 0)))
        s.wordUses.getOrPut("莫猴子") { HashMap() }.getOrPut("mo'hou'zi") { DayCounts() }.add(1, 2)
        s.apply(Forget(2, 1, "我爱猫"))
        s.apply(Forget(3, 1, "莫猴"))
        assertEquals(listOf("猴子"), s.pairs.keys.map { it.prev + it.next })
        assertTrue("莫猴子" in s.mine && "莫猴子" in s.wordUses)
    }

    @Test
    fun withinIsTwoPiecesOneAfterTheOther() {
        assertTrue(LearnState.within("莫猴子", "猴", "子"))
        assertTrue(LearnState.within("莫猴", "莫", "猴"))
        assertFalse(LearnState.within("莫猴", "猴", "莫"))
        assertFalse(LearnState.within("莫猴", "", "莫猴"))
        assertFalse(LearnState.within("猴", "猴", ""))
        // a character alone holds no two pieces
        assertFalse(LearnState.within("莫", "莫", "莫"))
        assertTrue(LearnState.within("哈哈", "哈", "哈"))
        assertTrue(LearnState.within("𠜎好", "𠜎", "好"))
        assertFalse(LearnState.within("𠜎好", "好", "𠜎"))
    }
}

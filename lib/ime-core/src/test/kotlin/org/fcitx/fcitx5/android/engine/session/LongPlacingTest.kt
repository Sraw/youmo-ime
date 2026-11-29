/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.lattice.Candidate
import org.fcitx.fcitx5.android.engine.learn.HabitRanker.Tier
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.user.LongCompletions.Completion
import org.fcitx.fcitx5.android.engine.user.UserModel.Entry
import org.junit.Assert.assertEquals
import org.junit.Test

/** The user's sentences among the words read: second, or first where pinned or picked first under the keys. */
class LongPlacingTest {

    private fun read(vararg texts: String) = texts.map { Candidate(it, REST, 0f, intArrayOf(0), intArrayOf(REST)) }

    private fun long(vararg texts: String) = texts.mapIndexed { id, text -> Completion(id, Entry(text, IntArray(5) { Syllables.id("ni") }), mine = true, count = 1f) }

    private fun placed(list: List<Candidate>, pinFirst: Boolean, pinned: String? = null, firstHere: String? = null, long: List<Completion> = long("你你你你你", "呢呢呢呢呢")) =
        LongPlacing.place(list, pinFirst, long, REST, pinned, firstHere)

    private fun texts(list: List<Candidate>) = list.map { it.text }

    @Test
    fun aSentenceGoesSecondOrFirstAsAHabitWouldPutAWord() = assertRows(
        "none pinned: after the first read" to {
            assertEquals(listOf("你", "你你你你你", "呢呢呢呢呢", "尼"), texts(placed(read("你", "尼"), pinFirst = false).first))
        },
        "the first read pinned: still after it" to {
            assertEquals(listOf("你", "你你你你你", "呢呢呢呢呢", "尼"), texts(placed(read("你", "尼"), pinFirst = true).first))
        },
        "a pinned sentence goes first" to {
            val (list, shown) = placed(read("你", "尼"), pinFirst = false, pinned = "呢呢呢呢呢")
            assertEquals(listOf("呢呢呢呢呢", "你", "你你你你你", "尼"), texts(list))
            assertEquals(Tier.PINNED, shown.getValue(list[0]).tier)
            assertEquals(null, shown.getValue(list[2]).tier)
        },
        "picked first under these keys: first, after a pinned word" to {
            val (list, shown) = placed(read("你", "尼"), pinFirst = true, firstHere = "呢呢呢呢呢")
            assertEquals(listOf("你", "呢呢呢呢呢", "你你你你你", "尼"), texts(list))
            assertEquals(Tier.FIRST_HERE, shown.getValue(list[1]).tier)
        },
        "a sentence already read is not offered twice" to {
            val (list, shown) = placed(read("你", "你你你你你"), pinFirst = false)
            assertEquals(listOf("你", "呢呢呢呢呢", "你你你你你"), texts(list))
            assertEquals(listOf("呢呢呢呢呢"), shown.keys.map { it.text })
        },
        "nothing read, a pin said: the sentences alone" to {
            assertEquals(listOf("呢呢呢呢呢", "你你你你你"), texts(placed(emptyList(), pinFirst = true, pinned = "呢呢呢呢呢").first))
        },
        "no sentence: the list as read" to {
            val list = read("你", "尼")
            assertEquals(list, placed(list, pinFirst = true, long = emptyList()).first)
        },
    )

    private companion object {
        const val REST = 10
    }
}

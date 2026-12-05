/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.fcitx.fcitx5.android.engine.assertRows
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

/** [Demotions.place]: the first page's demoted words go to the page's end, nothing handed out moves. */
class DemotionsTest {
    private val list = "abcdefghij".map { it.toString() }

    private fun place(demoted: String, frozen: Int = 0, page: Int = 7, anchored: String = "", of: List<String> = list) =
        Demotions.place(of, frozen, page, { it in demoted }, { it in anchored }).joinToString("")

    private class Row(val why: String, val placed: String, val demoted: String, val frozen: Int = 0, val anchored: String = "", val of: List<String>? = null)

    @Test
    fun theFirstPagesDemotedGoPastItTheRestMovingUp() {
        val rows = listOf(
            Row("the first page's demoted go past it", "bcdefghaij", "a"),
            Row("several go past it in their order", "acdfghibej", "eb"),
            Row("one already past the first page stays", "abcdefghij", "i"),
            Row("one past it stays, one on it goes", "bcdefghaij", "ai"),
            Row("what was handed out stays", "abcdefghij", "a", frozen = 7),
            Row("the rest of the page: past it, never before what is handed out", "abcefghdij", "ad", frozen = 3),
            Row("one after what was handed out goes past the page", "abcdeghfij", "f", frozen = 5),
            Row("one handed out past the page stays", "abcdefghij", "h", frozen = 9),
            Row("c at its order 3: the others go round it", "bdcefghaij", "a", anchored = "c"),
            Row("h at its order 8, where a would go: a after it", "bcdefgihaj", "a", anchored = "h"),
            Row("a phrase demoted stays where its order put it", "abcdefghij", "c", anchored = "c"),
            Row("a short list puts it last", "bcda", "a", of = list.take(4)),
            Row("a short list puts them last in their order", "bdac", "ac", of = list.take(4)),
        )
        assertRows(rows, Row::why) { assertEquals(it.placed, place(it.demoted, it.frozen, anchored = it.anchored, of = it.of ?: list)) }
    }

    @Test
    fun nothingDemotedIsTheListItself() {
        assertSame(list, Demotions.place(list, 0, 7, { false }))
        assertSame(list, Demotions.place(list, 7, 7, { true }))
    }
}

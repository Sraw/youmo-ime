/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.rare

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.data.TestCharLevels
import org.fcitx.fcitx5.android.engine.user.GridChar
import org.fcitx.fcitx5.android.engine.user.rareGridOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** 生僻字屏蔽's page logic: the grid, its rows, the drag. Its edits are Rust's (engine-binding's RareEditsTest). */
class RarePageTest {

    private val ext = TestCharLevels.EXT
    private val out = TestCharLevels.OUT

    private val grid = rareGridOf(
        listOf(
            GridChar(out, CharLevel.OUT, "da" to 2, "ta" to 4),
            GridChar(ext, CharLevel.EXT, "da" to 1),
            GridChar(0x20000, CharLevel.EXT, "he" to 1),
            GridChar(TestCharLevels.AT_8104, CharLevel.L3, "ben" to 1),
            GridChar(TestCharLevels.AT_6501, CharLevel.L3, "zhou" to 4),
            GridChar(TestCharLevels.TRAD, CharLevel.TRAD, "fa" to 4),
            GridChar(0x9F97, CharLevel.OUT, "da" to 1),
        ),
        unread = mapOf(CharLevel.EXT to 1),
    )
    private val sorted = grid.sorted()
    private fun at(cp: Int) = grid.indexOf(cp)

    @Test
    fun theGridIsTheGroupsCharactersWithReadingsSorted() = assertRows(
        "一级 has no cell" to { assertEquals(-1, at('的'.code)) },
        "each group's in order of first reading, tone, code point" to {
            assertEquals(listOf(0x9F97, out), sorted.getValue(CharLevel.OUT).map { grid.chars[it] })
            assertEquals(listOf(ext, 0x20000), sorted.getValue(CharLevel.EXT).map { grid.chars[it] })
        },
        "a polyphone's readings, the first first" to { assertEquals(listOf("da", "ta"), grid.readings(at(out)).map { it.spelling }) },
        "found by any reading, toneless, across groups" to {
            assertEquals(listOf(at(0x9F97), at(out), at(ext)), grid.find("da", sorted))
            assertEquals(listOf(at(out)), grid.find("TA", sorted))
        },
    )

    // a group with held characters goes to the top (扩展区 first); the grid and file keep GRID's order
    @Test
    fun thePageListsTheGroupsHeldByDefaultFirstTheRestInTheirOrder() = assertRows(
        "扩展区 first, then 三级字, 繁体字, 其它表外字" to { assertEquals(listOf(CharLevel.EXT, CharLevel.L3, CharLevel.TRAD, CharLevel.OUT), RareLayout.ORDER) },
        "the default's groups ahead of every other" to {
            val held = RareLayout.ORDER.takeWhile { it in CharLevel.HELD_AT_FIRST }
            assertEquals(CharLevel.HELD_AT_FIRST, held.toSet())
            assertEquals(CharLevel.GRID.filter { it !in CharLevel.HELD_AT_FIRST }, RareLayout.ORDER.drop(held.size))
        },
        "the grid's groups unchanged" to { assertEquals(listOf(CharLevel.L3, CharLevel.TRAD, CharLevel.OUT, CharLevel.EXT), CharLevel.GRID) },
    )

    @Test
    fun theRowsAreFoundByBinarySearch() {
        val layout = RareLayout(
            listOf(
                RareLayout.Group(CharLevel.L3, sorted.getValue(CharLevel.L3), { grid.spelling(it)[0] }, open = true),
                RareLayout.Group(CharLevel.OUT, sorted.getValue(CharLevel.OUT), { grid.spelling(it)[0] }, open = true),
                RareLayout.Group(CharLevel.EXT, sorted.getValue(CharLevel.EXT), { grid.spelling(it)[0] }, open = false),
            ),
        )
        // L3: head, b, 犇, z, 㑇; OUT: head, d, its two; EXT: head
        assertRows(
            "the rows: heads, letters, cells" to {
                assertEquals(
                    listOf("HEAD", "LETTER", "CELL", "LETTER", "CELL", "HEAD", "LETTER", "CELL", "CELL", "HEAD"),
                    (0 until layout.size).map { layout.kind(it).name },
                )
            },
            "a cell's character" to { assertEquals(TestCharLevels.AT_8104, grid.chars[layout.cell(2)]) },
            "a head takes a row, a cell a column" to {
                assertEquals(3, layout.spanSize(0, 3))
                assertEquals(1, layout.spanSize(2, 3))
            },
            "the second cell of a row of two is column 1" to { assertEquals(1, layout.spanIndex(8, 3)) },
            "the screen rows: one each but cells, the columns' worth a row" to {
                assertEquals(listOf(0, 1, 2, 3, 4, 5, 6, 7, 7, 8), (0 until layout.size).map { layout.spanGroupIndex(it, 3) })
                assertEquals(8, layout.spanGroupIndex(8, 1))
            },
            "the fast scroller: the letters of the open groups" to { assertEquals(listOf('b', 'd', 'z'), layout.letters) },
            "a letter goes to its row in the group at the top: z in 三级字" to { assertEquals(3, layout.positionOf('z', 0)) },
            "a letter the group has not goes to the one before it there: d, 三级字's b, not 其它表外字's d" to {
                assertEquals(1, layout.positionOf('d', 0))
            },
            "其它表外字 at the top: z stays in it, its d, not back to 三级字's z" to { assertEquals(6, layout.positionOf('z', 7)) },
            "its head at the top is in it too: before its first letter, its first" to { assertEquals(6, layout.positionOf('b', 5)) },
            "a shut group's head at the top, none open after: the first open group's" to { assertEquals(1, layout.positionOf('d', 9)) },
            "before the first, the first" to { assertEquals(1, layout.positionOf('a')) },
            "a row past the end refused" to { assertThrows(IllegalArgumentException::class.java) { layout.kind(10) } },
        )
    }

    // a group opened from its card, alone, no head
    @Test
    fun aGroupAloneWithoutItsHeadStartsAtItsFirstLetter() {
        val layout = RareLayout(listOf(RareLayout.Group(CharLevel.L3, sorted.getValue(CharLevel.L3), { grid.spelling(it)[0] }, open = true, head = false)))
        // b, 犇, z, 㑇
        assertRows(
            "letters and cells, no head" to { assertEquals(listOf("LETTER", "CELL", "LETTER", "CELL"), (0 until layout.size).map { layout.kind(it).name }) },
            // the kinds above show no head row; the page's cell() each cell row's character
            "the cells' rows and characters" to {
                assertEquals(TestCharLevels.AT_8104, grid.chars[layout.cell(1)])
                assertEquals(TestCharLevels.AT_6501, grid.chars[layout.cell(3)])
            },
            "a letter a row, a cell a column, the first row 0" to {
                assertEquals(listOf(4, 1, 4, 1), (0 until layout.size).map { layout.spanSize(it, 4) })
                assertEquals(listOf(0, 1, 2, 3), (0 until layout.size).map { layout.spanGroupIndex(it, 4) })
                assertEquals(0, layout.spanIndex(1, 4))
            },
            "the fast scroller's letters and where they go" to {
                assertEquals(listOf('b', 'z'), layout.letters)
                assertEquals(2, layout.positionOf('z', 0))
                assertEquals(0, layout.positionOf('d', 3))
            },
            "the group's level at each row" to { assertEquals(setOf(CharLevel.L3), (0 until layout.size).map { layout.level(it) }.toSet()) },
            "a group with no cells: no rows" to {
                val none = RareLayout(listOf(RareLayout.Group(CharLevel.L3, IntArray(0), { 'a' }, open = true, head = false)))
                assertEquals(0, none.size)
                assertEquals(-1, none.positionOf('a'))
            },
        )
    }

    @Test
    @Uat("WD-52")
    fun aDragSetsTheRangeToTheStartsOppositeAndLeavesTheRestAsTheyWere() {
        // rows 0..9, row 4 a head; held: 1 and 6
        val held = setOf(1, 6)
        val cell = { p: Int -> p != 4 }
        assertRows(
            "forward: the range takes the start's opposite" to {
                val d = DragRange(2, held::contains, cell)
                assertTrue(d.target)
                assertEquals(listOf(3), d.moveTo(3))
                assertEquals(listOf(2, 3), d.changes())
            },
            "backward: as forward" to {
                val d = DragRange(2, held::contains, cell)
                d.moveTo(0)
                assertEquals(listOf(0, 2), d.changes())
                assertTrue(d.shown(0))
            },
            "dragged back, the cells left show as they were" to {
                val d = DragRange(2, held::contains, cell)
                d.moveTo(7)
                assertEquals(listOf(5, 7), d.moveTo(3).sorted())
                assertFalse(d.shown(5))
                assertTrue(d.shown(6))
            },
            "across a group's head: the head passed over, the next group's cells on" to {
                val d = DragRange(3, held::contains, cell)
                d.moveTo(5)
                assertEquals(listOf(3, 5), d.changes())
            },
            "from a held cell: let through" to {
                val d = DragRange(6, held::contains, cell)
                assertFalse(d.target)
                d.moveTo(8)
                assertEquals(listOf(6), d.changes())
            },
        )
    }
}

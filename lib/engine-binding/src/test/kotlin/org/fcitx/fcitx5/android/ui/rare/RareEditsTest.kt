/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.rare

import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.data.TestCharLevels
import org.fcitx.fcitx5.android.engine.data.levels
import org.fcitx.fcitx5.android.engine.user.GridChar
import org.fcitx.fcitx5.android.engine.user.RareCells
import org.fcitx.fcitx5.android.engine.user.RareCells.Found
import org.fcitx.fcitx5.android.engine.user.RareChoice
import org.fcitx.fcitx5.android.engine.user.RareChoice.Change
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.engine.user.rareGridOf
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

/** 生僻字屏蔽's page logic: the cells' order, the search and the edits. */
class RareEditsTest {

    private val levels = TestCharLevels.levels
    private val ext = TestCharLevels.EXT
    private val out = TestCharLevels.OUT
    private val noReading = 0x20001 // 扩展 B's, the dictionary's, no reading known

    private fun s(cp: Int) = String(Character.toChars(cp))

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
    private val cells = RareCells(grid, levels)
    private fun at(cp: Int) = grid.chars.indexOf(cp)

    @Test
    fun theCellsAreSortedByGroupAndFirstReading() = assertRows(
        "each group's in order of first reading, tone, code point" to {
            assertEquals(listOf(0x9F97, out), cells.sorted.getValue(CharLevel.OUT).map { grid.chars[it] })
            assertEquals(listOf(ext, 0x20000), cells.sorted.getValue(CharLevel.EXT).map { grid.chars[it] })
        },
        "every group, as GRID has them" to { assertEquals(CharLevel.GRID, cells.sorted.keys.toList()) },
        "a polyphone's readings, the first first" to { assertEquals(listOf("da", "ta"), grid.readings(at(out)).map { it.spelling }) },
        "a grid of none: no cell" to { assertEquals(0, RareCells(RareGrid.EMPTY, levels).sorted.values.sumOf { it.size }) },
    )

    @Test
    fun thePagesEditsAreLaidOverTheChoiceAsMade() {
        val read = RareChoice.parse("# youmo-rare-chars 1\non\t1\ngroups\tEXT\n")
        // each row its own page: one shared hung a row's numbers on the rows before
        fun edits() = RareEdits(cells, levels, read)
        assertRows(
            "as read: 扩展 B all held, the others none" to {
                val edits = edits()
                assertEquals(RareEdits.Box.ALL, edits.box(CharLevel.EXT))
                assertEquals(RareEdits.Box.NONE, edits.box(CharLevel.OUT))
                assertEquals(2, edits.heldCount())
            },
            "a cell toggled: its group partly held" to {
                val edits = edits()
                edits.toggle(at(ext))
                assertEquals(RareEdits.Box.SOME, edits.box(CharLevel.EXT))
                assertEquals(listOf<Change>(Change.One(ext, false)), edits.changes)
            },
            "a group held whole: undone, as it was, the change made before it kept" to {
                val edits = edits()
                edits.toggle(at(ext))
                val undo = edits.setGroup(CharLevel.OUT, true)
                assertEquals(3, edits.heldCount())
                edits.undo(undo)
                assertEquals(RareEdits.Box.NONE, edits.box(CharLevel.OUT))
                assertEquals(1, edits.changes.size)
            },
            "a drag's cells one undo" to {
                val edits = edits()
                val undo = edits.set(listOf(at(out), at(0x9F97)), true)
                assertEquals(2, edits.heldIn(CharLevel.OUT))
                edits.undo(undo)
                assertEquals(0, edits.heldIn(CharLevel.OUT))
            },
            "恢复默认: 扩展 B alone" to {
                val edits = edits()
                edits.toggle(at(ext))
                edits.setGroup(CharLevel.OUT, true)
                edits.reset()
                assertEquals(RareEdits.Box.ALL, edits.box(CharLevel.EXT))
                assertEquals(RareEdits.Box.NONE, edits.box(CharLevel.OUT))
            },
            "off: none counted" to {
                val edits = edits()
                edits.setOn(false)
                assertEquals(0, edits.heldCount())
            },
            "saved: the changes made since kept to save, a step before it no more to take back" to {
                val edits = edits()
                val before = edits.toggle(at(out))
                val sent = edits.changes.size
                val later = edits.toggle(at(0x9F97))
                // the file as another writer left it: 龘 let through again (as saved), 𤝰 held
                edits.saved(RareChoice.parse("# youmo-rare-chars 1\non\t1\ngroups\tEXT\nblock\t${s(out)}\n"), sent)
                assertEquals(listOf<Change>(Change.One(0x9F97, true)), edits.changes)
                assertEquals(2, edits.heldIn(CharLevel.OUT))
                assertFalse(edits.undo(before))
                assertFalse(edits.undo(later))
                val after = edits.toggle(at(0x9F97))
                assertEquals(1, edits.heldIn(CharLevel.OUT))
                assertTrue(edits.undo(after))
                assertEquals(2, edits.heldIn(CharLevel.OUT))
            },
            "a save that throws (the file now a later version's): the page's changes kept as they were, still to save" to {
                val edits = edits()
                edits.toggle(at(out))
                val sent = edits.changes.size
                edits.toggle(at(0x9F97))
                assertThrows(IllegalStateException::class.java) { edits.saved(RareChoice.parse("# youmo-rare-chars 2\non\t1\n"), sent) }
                assertEquals(listOf<Change>(Change.One(out, true), Change.One(0x9F97, true)), edits.changes)
                assertEquals(2, edits.heldIn(CharLevel.OUT))
            },
            "a later version's file: nothing changes" to {
                val newer = RareEdits(cells, levels, RareChoice.parse("# youmo-rare-chars 2\non\t1\n"))
                assertTrue(newer.readOnly)
                assertThrows(IllegalStateException::class.java) { newer.toggle(at(ext)) }
            },
        )
    }

    @Test
    fun aSearchFindsASpellingOrThePastedCharacter() = assertRows(
        "a spelling: its cells" to { assertEquals(Found.Cells(listOf(at(TestCharLevels.AT_8104))), search("ben")) },
        "the character pasted: its cell" to { assertEquals(Found.Cells(listOf(at(ext))), search(s(ext))) },
        "一级: common, no cell" to { assertEquals(Found.Common('的'.code), search("的")) },
        "not ours" to { assertEquals(Found.NotOurs('〇'.code), search("〇")) },
        "its group's, no reading" to { assertEquals(Found.NoCell(noReading, CharLevel.EXT), search(s(noReading))) },
        "nothing typed: nothing" to { assertEquals(Found.Cells(emptyList()), search(" ")) },
        "any reading, toneless, across the groups" to { assertEquals(Found.Cells(listOf(at(0x9F97), at(out), at(ext))), search("da")) },
        "in capitals, its second reading" to { assertEquals(Found.Cells(listOf(at(out))), search("TA")) },
    )

    private fun search(q: String) = cells.search(q)
}

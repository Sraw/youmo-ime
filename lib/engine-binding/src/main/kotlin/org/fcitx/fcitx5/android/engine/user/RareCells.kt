/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.CharLevel
import org.fcitx.fcitx5.android.engine.data.CharLevels
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGridReading
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareCells
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareFound
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRareGrid

/** [grid]'s cells, sorted, searched and counted by the engine's rules; made off the main thread. */
class RareCells(val grid: RareGrid, levels: CharLevels) {

    private val rust = dictionaryCall { levels.read { RsRareCells(grid.told(), it) } }

    /** Each group's cells by first reading's spelling, tone, then code point. */
    val sorted: Map<CharLevel, IntArray> = CharLevel.GRID.zip(dictionaryCall { rust.sorted() }) { level, cells -> level to cells.toIntArray() }.toMap()

    /** By [CharLevel]'s place, whether [choice] is on or not. */
    fun held(choice: RareChoice): IntArray = dictionaryCall { choice.read { rust.held(it) } }.toIntArray()

    /** Its cells for a spelling (toneless, `ü` as `v`), or the character pasted; off the main thread. */
    fun search(query: String): Found = when (val found = dictionaryCall { rust.search(query) }) {
        is RsRareFound.Cells -> Found.Cells(found.cells)
        is RsRareFound.Common -> Found.Common(found.codePoint)
        is RsRareFound.NotOurs -> Found.NotOurs(found.codePoint)
        is RsRareFound.NoCell -> Found.NoCell(found.codePoint, CharLevel.entries[found.level])
    }

    sealed class Found {
        /** None: nothing read so. */
        data class Cells(val cells: List<Int>) : Found()

        /** 一级 or 二级: 「常用字，不能屏蔽」. */
        data class Common(val codePoint: Int) : Found()

        /** 「不是这里管的字」. */
        data class NotOurs(val codePoint: Int) : Found()

        /** Its group's, but no reading known: no cell, held with its group. */
        data class NoCell(val codePoint: Int, val level: CharLevel) : Found()
    }
}

private fun RareGrid.told() = RsRareGrid(
    chars.asList(), levels, readingStart.map(Int::toUInt), reading.map(Int::toUInt),
    known.map { RsGridReading(it.spelling, it.tone, it.pinyin) }, unread.asList(),
)

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.CharLevel

/**
 * The characters 生僻字屏蔽's grid shows, with readings, as the engine copied them, so the page holds no mapped table the
 * engine may drop. [readingStart]: where each cell's readings start in [reading], places in [known]; [unread]: per group,
 * characters with no known reading (no cell).
 */
class RareGrid(
    val chars: IntArray,
    private val levels: ByteArray,
    private val readingStart: IntArray,
    private val reading: IntArray,
    private val known: List<Reading>,
    val unread: IntArray,
) {
    /** [spelling] toneless, `ü` as `v`; [tone] 1–5; [pinyin] as shown: háng. */
    class Reading(val spelling: String, val tone: Int, val pinyin: String)

    val size: Int get() = chars.size

    fun level(i: Int): CharLevel = CharLevel.entries[levels[i].toInt()]

    fun readings(i: Int): List<Reading> = (readingStart[i] until readingStart[i + 1]).map { known[reading[it]] }

    private fun first(i: Int): Reading = known[reading[readingStart[i]]]

    fun spelling(i: Int): String = first(i).spelling

    fun count(level: CharLevel): Int = levels.count { it.toInt() == level.ordinal }

    /** Each group's indexes by first reading's spelling, tone, then code point; run off the fcitx thread. */
    fun sorted(): Map<CharLevel, IntArray> {
        val order = (0 until size).sortedWith(compareBy({ first(it).spelling }, { first(it).tone }, { chars[it] }))
        return CharLevel.GRID.associateWith { level -> order.filter { levels[it].toInt() == level.ordinal }.toIntArray() }
    }

    /** The cells read [spelling] in any reading (toneless, `ü` as `v`). */
    fun find(spelling: String, sorted: Map<CharLevel, IntArray>): List<Int> {
        val wanted = spelling.lowercase().replace('ü', 'v')
        return CharLevel.GRID.flatMap { level -> (sorted[level] ?: IntArray(0)).filter { i -> readings(i).any { it.spelling == wanted } } }
    }

    fun indexOf(codePoint: Int): Int = chars.indexOf(codePoint)

    companion object {
        val EMPTY = RareGrid(IntArray(0), ByteArray(0), IntArray(1), IntArray(0), emptyList(), IntArray(CharLevel.GRID.size))
    }
}

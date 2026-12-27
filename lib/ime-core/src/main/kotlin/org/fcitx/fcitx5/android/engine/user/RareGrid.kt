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
    val levels: ByteArray,
    val readingStart: IntArray,
    val reading: IntArray,
    val known: List<Reading>,
    val unread: IntArray,
) {
    /** [spelling] toneless, `ü` as `v`; [tone] 1–5; [pinyin] as shown: háng. */
    class Reading(val spelling: String, val tone: Int, val pinyin: String)

    val size: Int get() = chars.size

    fun level(i: Int): CharLevel = CharLevel.entries[levels[i].toInt()]

    fun readings(i: Int): List<Reading> = (readingStart[i] until readingStart[i + 1]).map { known[reading[it]] }

    /** Its first reading's. */
    fun spelling(i: Int): String = known[reading[readingStart[i]]].spelling

    companion object {
        val EMPTY = RareGrid(IntArray(0), ByteArray(0), IntArray(1), IntArray(0), emptyList(), IntArray(CharLevel.GRID.size))
    }
}

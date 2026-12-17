/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryException
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCharLevels
import java.io.IOException
import java.util.Arrays

/** Which group of 生僻字屏蔽 a character is of, as the engine's table has them. */
class CharLevels private constructor(private val table: RsCharLevels) {
    private val chars = table.chars().toIntArray()
    private val levels = table.levels()
    private val ranges = table.ranges().map { it.first..it.last to CharLevel.valueOf(it.level) }

    /** Null for non-Han (〇, radicals, strokes, variation selectors, private use). */
    fun of(codePoint: Int): CharLevel? {
        val i = Arrays.binarySearch(chars, codePoint)
        if (i >= 0) return CharLevel.entries[levels[i].toInt()]
        return ranges.firstOrNull { codePoint in it.first }?.second
    }

    internal fun <T> read(block: (RsCharLevels) -> T): T = block(table)

    companion object {
        /** @throws IOException if [file] cannot be read as the table */
        fun load(file: Opened): CharLevels = try {
            CharLevels(RsCharLevels.open(file))
        } catch (e: DictionaryException) {
            throw IOException(e.message, e)
        }
    }
}

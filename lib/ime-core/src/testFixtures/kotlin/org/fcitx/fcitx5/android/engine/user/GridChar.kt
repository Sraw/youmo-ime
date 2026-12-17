/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.CharLevel
import java.text.Normalizer

/** A character of [rareGridOf], read as each [readings] (toneless) in its tone. */
class GridChar(val codePoint: Int, val level: CharLevel, vararg val readings: Pair<String, Int>)

/** [chars] as the engine's grid has them, by code point; [unread] characters of a group without a reading. */
fun rareGridOf(chars: List<GridChar>, unread: Map<CharLevel, Int> = emptyMap()): RareGrid {
    val sorted = chars.sortedBy { it.codePoint }
    val readings = sorted.flatMap { it.readings.toList() }
    return RareGrid(
        sorted.map { it.codePoint }.toIntArray(),
        sorted.map { it.level.ordinal.toByte() }.toByteArray(),
        sorted.runningFold(0) { at, c -> at + c.readings.size }.toIntArray(),
        readings.indices.toList().toIntArray(),
        readings.map { (spelling, tone) -> RareGrid.Reading(spelling, tone, toned(spelling, tone)) },
        CharLevel.GRID.map { unread[it] ?: 0 }.toIntArray(),
    )
}

private fun toned(spelling: String, tone: Int): String {
    val at = "aeoiu".firstNotNullOf { c -> spelling.indexOf(c).takeIf { it >= 0 } }
    val marked = spelling.substring(0, at + 1) + MARKS[tone - 1] + spelling.substring(at + 1)
    return Normalizer.normalize(marked, Normalizer.Form.NFC)
}

private val MARKS = listOf("̄", "́", "̌", "̀", "")

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.scene.keys.KeyId

/** Where each row of a [KeyShortcutPages.Page] stands on its board, so 按键字符和快捷键's cards and tab pictures stand in the keyboard's columns. */
object PageRowPlaces {

    // parts of a board's width: two keys this close are side by side
    private const val SLACK = 1e-4f

    /** [rows]: each row's keys as parts of the board's width (0 the page's leftmost key, 1 its rightmost); [span], that width in the board's units. */
    class Placed(val rows: List<List<ClosedFloatingPointRange<Float>>?>, val span: Double)

    /** A placed row's piece left to right: the row's key [key] (its index), or a gap where it is null, [weight] parts of the board wide. */
    data class Slot(val key: Int?, val weight: Float)

    /**
     * Each row placed by [places] (a key's name to its place in the board's units); a row null where a key of it is not on
     * the board (a key the layout hides) or it is not left to right, every row where none is.
     */
    fun of(page: KeyShortcutPages.Page, places: Map<String, ClosedFloatingPointRange<Double>>): Placed {
        val known = page.rows.flatten().mapNotNull { places[KeyId.of(it.name).name] }
        val from = known.minOfOrNull { it.start } ?: 0.0
        val span = (known.maxOfOrNull { it.endInclusive } ?: 0.0) - from
        if (span <= 0) return Placed(page.rows.map { null }, 0.0)
        return Placed(page.rows.map row@{ r ->
            val parts = r.map { k ->
                val p = places[KeyId.of(k.name).name] ?: return@row null
                ((p.start - from) / span).toFloat()..((p.endInclusive - from) / span).toFloat()
            }
            parts.takeIf { it.zipWithNext().all { (a, b) -> b.start >= a.endInclusive - SLACK } }
        }, span)
    }

    /** A row placed at [at] as its pieces, adding up to the board's width: a column the row lacks is a gap. */
    fun slots(at: List<ClosedFloatingPointRange<Float>>): List<Slot> = buildList {
        var end = 0f
        at.forEachIndexed { i, place ->
            if (place.start > end + SLACK) add(Slot(null, place.start - end))
            end = place.endInclusive
            add(Slot(i, place.endInclusive - place.start))
        }
        if (end < 1f - SLACK) add(Slot(null, 1f - end))
    }
}

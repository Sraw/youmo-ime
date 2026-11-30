/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.view.View
import android.widget.LinearLayout
import android.widget.Space
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.scene.keys.KeyId
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams

/** Each key's place on its board, so 按键字符和快捷键's cards and tab pictures stand in the keyboard's columns. */
internal class BoardPlaces {

    // each is a whole board laid out, and nothing set on the page moves a key: made once per view, not per card at every rebuild
    private val made = HashMap<Pair<String, String>, Map<String, ClosedFloatingPointRange<Double>>>()

    /** How many boards were laid out, for the tests. */
    internal var laidOut = 0
        private set

    fun of(ctx: Context, layout: String, shortcut: String) = made.getOrPut(layout to shortcut) {
        laidOut++
        KeyCaps.places(ctx, layout, shortcut)
    }

    fun clear() = made.clear()

    /** [rows]: each row's keys as parts of the board's width (0 the page's leftmost key, 1 its rightmost); [span], that width in the board's units. */
    class Placed(val rows: List<List<ClosedFloatingPointRange<Float>>?>, val span: Double)

    companion object {
        // parts of a board's width: two keys this close are side by side
        private const val PLACE_SLACK = 1e-4f

        /**
         * Each row placed on the board, so a card and its picture stand in the keyboard's columns; a row null where a
         * key of it is not on the board (a key the layout hides) or it is not left to right, every row where none is.
         */
        fun placedRows(page: KeyShortcutPages.Page, places: Map<String, ClosedFloatingPointRange<Double>>): Placed {
            val known = page.rows.flatten().mapNotNull { places[KeyId.of(it.name).name] }
            val from = known.minOfOrNull { it.start } ?: 0.0
            val span = (known.maxOfOrNull { it.endInclusive } ?: 0.0) - from
            if (span <= 0) return Placed(page.rows.map { null }, 0.0)
            return Placed(page.rows.map row@{ r ->
                val parts = r.map { k ->
                    val p = places[KeyId.of(k.name).name] ?: return@row null
                    ((p.start - from) / span).toFloat()..((p.endInclusive - from) / span).toFloat()
                }
                parts.takeIf { it.zipWithNext().all { (a, b) -> b.start >= a.endInclusive - PLACE_SLACK } }
            }, span)
        }

        /** [at] in parts of the board's width: a column the row lacks is a gap. */
        fun LinearLayout.placedRow(
            ctx: Context, row: List<KeyShortcutPages.Key>, at: List<ClosedFloatingPointRange<Float>>, slot: (KeyShortcutPages.Key) -> View,
        ) {
            var end = 0f
            row.forEachIndexed { i, key ->
                val place = at[i]
                if (place.start > end + PLACE_SLACK) add(Space(ctx), slotParams(ctx, place.start - end))
                end = place.endInclusive
                add(slot(key), slotParams(ctx, place.endInclusive - place.start))
            }
            if (end < 1f - PLACE_SLACK) add(Space(ctx), slotParams(ctx, 1f - end))
            weightSum = 1f
        }

        /** In the board's units over [sum], so a centred row is no wider than the placed ones. */
        fun LinearLayout.centredRow(
            ctx: Context, row: List<KeyShortcutPages.Key>, sum: Float, width: (String) -> Float, slot: (KeyShortcutPages.Key) -> View,
        ) {
            row.forEach { add(slot(it), slotParams(ctx, width(it.name))) }
            weightSum = sum
        }

        private fun LinearLayout.slotParams(ctx: Context, weight: Float) = lParams(0, ctx.dp(PopupOverridesFragment.KeyHeight)) { this.weight = weight }
    }
}

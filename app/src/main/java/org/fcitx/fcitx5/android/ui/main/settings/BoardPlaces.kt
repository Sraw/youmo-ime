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
import org.fcitx.fcitx5.android.input.shortcut.PageRowPlaces
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.wrapContent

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

    companion object {
        /** [at] in parts of the board's width: a column the row lacks is a gap. */
        fun LinearLayout.placedRow(
            ctx: Context, row: List<KeyShortcutPages.Key>, at: List<ClosedFloatingPointRange<Float>>, slot: (KeyShortcutPages.Key) -> View,
        ) {
            PageRowPlaces.slots(at).forEach { (i, weight) -> add(if (i == null) Space(ctx) else slot(row[i]), slotParams(weight)) }
            weightSum = 1f
        }

        /** In the board's units over [sum], so a centred row is no wider than the placed ones. */
        fun LinearLayout.centredRow(
            row: List<KeyShortcutPages.Key>, sum: Float, width: (String) -> Float, slot: (KeyShortcutPages.Key) -> View,
        ) {
            row.forEach { add(slot(it), slotParams(width(it.name))) }
            weightSum = sum
        }

        private fun LinearLayout.slotParams(weight: Float) = lParams(0, wrapContent) { this.weight = weight }
    }
}

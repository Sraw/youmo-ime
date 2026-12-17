/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.input.editing.NumberKind
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults

/**
 * The number keyboard: [FULL] from the 123 key and for every number field, a phone's and a date's too, as what a
 * field declares often is not what it takes (an amount declared decimal that takes a minus) and a field drops what it
 * refuses. [list]: the scroll list its column shows, the signs beside the digits.
 */
enum class NumberPad(val list: String) {
    FULL(ScrollDefaults.NUMBER),
    ;

    val layout: String get() = FULL_LAYOUT

    /** As number.xml's `pad=` and a layout's `pads=` name it. */
    val id: String get() = name.lowercase().replace('_', '-')

    companion object {
        /** Every 123 key names it. */
        const val FULL_LAYOUT = "Number"

        /** Null for the letters. */
        fun of(kind: NumberKind?): NumberPad? = kind?.let { FULL }

        val layouts: Set<String> = entries.mapTo(LinkedHashSet()) { it.layout }

        /** A user layout drawn there too; null for none of them. */
        fun shownBy(name: String): NumberPad? = KeyboardNames.base(name).let { base -> entries.firstOrNull { it.layout == base } }
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

import org.fcitx.fcitx5.android.host.KeyCodes

/**
 * The user's long-press characters: an override *replaces* one label's candidates (no merge, so the editor shows
 * what the popup shows); none switches it off; the first is the one under the finger. Stored one line per key,
 * whitespace-separated (full-width too); a later line wins. A keyboard's own code is never offered ([rejects]).
 */
class PopupOverrides private constructor(private val table: Map<String, List<String>>) {
    override fun equals(other: Any?): Boolean = other is PopupOverrides && other.table == table

    override fun hashCode(): Int = table.hashCode()

    override fun toString(): String = "PopupOverrides($table)"

    companion object {
        val Empty = PopupOverrides(emptyMap())

        // \p{Z} for the full-width and no-break spaces an IME's own users type by accident
        private val whitespace = Regex("[\\s\\p{Z}]+")

        /** As the stored format does. */
        fun tokens(text: String): List<String> = text.split(whitespace).filter { it.isNotEmpty() }

        /** A popup sends a single code point as a key, so a lone private use character would act as one: not kept by [with] nor offered; an older build's stays in the text. */
        fun rejects(item: String): Boolean =
            item.isNotEmpty() && item.codePointCount(0, item.length) == 1 && KeyCodes.isInternal(item.codePointAt(0))
    }
}

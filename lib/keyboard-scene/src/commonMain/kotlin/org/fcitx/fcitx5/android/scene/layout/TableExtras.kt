/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

/** `;` and `*` on a letters keyboard, without which it types no table. */
object TableExtras {
    /**
     * Whether a table's codes beside the letters, `;` and `*`, can be tapped on it: by a key shown for them (table-extra=)
     * or one always there that types it. Its file's swipes and long presses are no way to them.
     */
    fun on(layout: Layout, fragments: Map<String, Fragment>): Boolean {
        val rows = layout.parts.flatMap { part ->
            when (part) {
                is Row -> listOf(part)
                is Include -> fragments[part.src]?.rows.orEmpty()
            }
        }
        return TABLE_EXTRAS.all { (extra, sends) ->
            rows.any { row -> row.cells.filterIsInstance<Key>().any { types(row, it, extra, sends) } }
        }
    }

    private fun types(row: Row, key: Key, extra: String, sends: Set<String>): Boolean {
        val own = listOfNotNull(row.condition, key.condition)
        return (own + key.variants.map { it.condition }).any { on ->
            on.anyOf.any { group -> group.any { t -> t.name == "table-extra" && !t.negated && t.values?.contains(extra) != false } }
        } || own.isEmpty() && key.attrs.actions["send"] in sends
    }

    private val TABLE_EXTRAS = listOf("semicolon" to setOf(";", "shortcut:press_u003b"), "star" to setOf("*", "shortcut:press_u002a"))
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

/**
 * The user's shortcuts over [KeyShortcutPreset]'s. Keys are `full/a`, `t9/2`, `fn/space.up`...; stored a line per key:
 * name, tab, then a command's key, `text:` and the escaped text, or `none`. A key with no line has its preset, so a
 * changed preset reaches everyone and upgrades need no migration.
 */
class KeyShortcuts private constructor(private val table: Map<String, KeyShortcut>) {
    override fun equals(other: Any?): Boolean = other is KeyShortcuts && other.table == table

    override fun hashCode(): Int = table.hashCode()

    override fun toString(): String = "KeyShortcuts($table)"

    companion object {
        val Empty = KeyShortcuts(emptyMap())

        const val FUNCTION = "fn"

        fun charKey(form: String, key: String) = "$form/$key"

        fun functionKey(key: String, up: Boolean) = "$FUNCTION/$key.${if (up) "up" else "down"}"

        fun formOf(name: String): String = name.substringBefore('/')

        internal fun escape(text: String) = buildString {
            text.forEach {
                when (it) {
                    '\\' -> append("\\\\")
                    '\t' -> append("\\t")
                    '\n' -> append("\\n")
                    // a stored \r once ended the line it was in, the rest of the text lost
                    '\r' -> append("\\r")
                    else -> append(it)
                }
            }
        }

        // a backslash before anything else, or at the end, is kept as it is
        internal fun unescape(text: String) = buildString {
            var i = 0
            while (i < text.length) {
                val c = text[i]
                val next = text.getOrNull(i + 1)
                if (c == '\\' && next != null && next in "\\tnr") {
                    append(
                        when (next) {
                            't' -> '\t'
                            'n' -> '\n'
                            'r' -> '\r'
                            else -> '\\'
                        },
                    )
                    i += 2
                } else {
                    append(c)
                    i++
                }
            }
        }
    }
}

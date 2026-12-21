/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

/** The names shortcuts are stored under (`full/a`, `t9/2`, `fn/space.up`) and the escapes of their texts, a line each. */
object KeyShortcuts {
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

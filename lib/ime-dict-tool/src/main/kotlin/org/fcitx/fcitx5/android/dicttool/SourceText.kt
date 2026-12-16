/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.dicttool

/** Space, tab, stray CR. */
fun Char.isSeparator() = this == ' ' || this == '\t' || this == '\r'

fun String.trimSeparators() = trim { it.isSeparator() }

fun String.fields(): List<String> {
    val out = ArrayList<String>(4)
    var start = -1
    for (i in indices) {
        if (this[i].isSeparator()) {
            if (start >= 0) out += substring(start, i)
            start = -1
        } else if (start < 0) {
            start = i
        }
    }
    if (start >= 0) out += substring(start)
    return out
}

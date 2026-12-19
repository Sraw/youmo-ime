/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

/** The sum just written (`3+3`, `12*3.5=`) worked out, for the bar to offer while the cursor stays after it. */
object Calculation {

    /** [sum] as written, its `=` too where typed: 「6」 puts [result] in its place, 「3+3=6」 [appended] after it. */
    data class Worked(val result: String, val sum: String, val appended: String) {
        /** 「3+3=6」's text. */
        val written: String get() = sum + appended
    }

    /** A write that may end a sum, so the text before the cursor is worth reading: a digit, `)`, `%` or `=`. */
    fun mayEnd(written: CharSequence): Boolean = written.lastOrNull()?.let { it.isDigit() || it in ENDS } == true

    private const val ENDS = ")）%％=＝"
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import java.util.Calendar

/** Date and time variables (`$name` / `${name}` of [NAMES], fcitx5-chinese-addons's names and the lunar ones; `$$` a `$`), filled in alike for dynamic phrases, long-press items and swipe texts by Rust's `TextVariables`, whose `scan` [scan] is. */
object TextVariables {

    sealed interface Piece {
        /** Typed as it is. */
        data class Plain(val text: String) : Piece

        /** Filled in if [NAMES] has [name], else dropped. */
        data class Variable(val name: String, val written: String) : Piece

        /** A `$` starting no name (`$5`, at the end, an unclosed `${`): typed as written. */
        data class Kept(val written: String) : Piece
    }

    /** [dropped]: an unknown name; else typed as is. */
    data class Problem(val written: String, val dropped: Boolean)

    /** A template at a time, unknown names dropped, `$$` a `$`: Rust's `expand`, which this module does not reach. */
    fun interface Fill {
        fun at(template: String, now: Calendar): String
    }

    /** Unknown names (`$yaer`, `${lua:x}`), dropped, and `$`s starting none, typed as is. */
    fun problems(template: String): List<Problem> = scan(template).mapNotNull {
        when (it) {
            is Piece.Variable -> if (it.name in NAMES) null else Problem(it.written, dropped = true)
            is Piece.Kept -> Problem(it.written, dropped = false)
            is Piece.Plain -> null
        }
    }

    /** Whether variables change how [template] types (it names one, or has `$$`); else stored as plain text. */
    fun fillsIn(template: String): Boolean = "\$\$" in template || scan(template).any { it is Piece.Variable }

    /** Splits [text] as libime reads it: `$$` a `$`; `${…}` to its `}`; `$` plus letter or `_` a name; any other `$` kept. `${lua:...}` is unknown here (no Lua addon). */
    fun scan(text: String): List<Piece> {
        val pieces = ArrayList<Piece>()
        val plain = StringBuilder()
        fun flush() {
            if (plain.isNotEmpty()) pieces += Piece.Plain(plain.toString())
            plain.clear()
        }
        var i = 0
        while (i < text.length) {
            val c = text[i]
            if (c != '$') {
                plain.append(c)
                i++
                continue
            }
            val next = text.getOrNull(i + 1)
            when {
                next == null -> {
                    flush()
                    pieces += Piece.Kept("$")
                    i++
                }
                next == '$' -> {
                    plain.append('$')
                    i += 2
                }
                next == '{' -> {
                    val end = text.indexOf('}', i + 2)
                    flush()
                    // not closed: kept as written, with the rest
                    if (end < 0) {
                        pieces += Piece.Kept(text.substring(i))
                        return pieces
                    }
                    pieces += Piece.Variable(text.substring(i + 2, end), text.substring(i, end + 1))
                    i = end + 1
                }
                next.isAsciiLetter() || next == '_' -> {
                    var end = i + 2
                    while (end < text.length && text[end].isNameChar()) end++
                    flush()
                    pieces += Piece.Variable(text.substring(i + 1, end), text.substring(i, end))
                    i = end
                }
                else -> {
                    flush()
                    pieces += Piece.Kept(text.substring(i, i + 2))
                    i += 2
                }
            }
        }
        flush()
        return pieces
    }

    private fun Char.isAsciiLetter() = this in 'a'..'z' || this in 'A'..'Z'
    private fun Char.isNameChar() = isAsciiLetter() || this in '0'..'9' || this == '_'

    /** The editor's 插入变量 list, in the order docs/words.md has it and Rust's `VARIABLES`. */
    val NAMES: List<String> = listOf(
        "year", "year_yy", "month", "month_mm", "day", "day_dd", "weekday", "fullhour", "halfhour", "ampm", "ampm_cn", "minute", "second",
        "year_cn", "year_yy_cn", "month_cn", "day_cn", "weekday_cn", "fullhour_cn", "halfhour_cn", "minute_cn", "second_cn",
        "lunar_year_cn", "zodiac_cn", "lunar_month_cn", "lunar_day_cn",
    )
}

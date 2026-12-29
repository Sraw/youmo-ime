/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

/** Something wrong with a layout, a theme or what they make together; [line] 0 where no line is to blame. */
data class Problem(val line: Int, val message: String) {
    override fun toString(): String = if (line > 0) "line $line: $message" else message
}

/**
 * What reading or building gave: the value, or why there is none. Never thrown: a user's theme or
 * layout is data, and every problem is shown at once, with its line.
 */
sealed interface Parsed<out T> {
    /** [warnings]: what was read but is ignored (a name of a later version), each with its line. */
    data class Ok<out T>(val value: T, val warnings: List<Problem> = emptyList()) : Parsed<T>

    data class Failed(val problems: List<Problem>) : Parsed<Nothing> {
        constructor(line: Int, message: String) : this(listOf(Problem(line, message)))
    }

    /** The value, or null where it failed. */
    fun orNull(): T? = (this as? Ok)?.value

    /** The problems, none where it did not fail. */
    fun problems(): List<Problem> = (this as? Failed)?.problems.orEmpty()

    /** The warnings, none where it failed. */
    fun warnings(): List<Problem> = (this as? Ok)?.warnings.orEmpty()
}

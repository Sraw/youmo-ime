/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.junit.rules.ErrorCollector

/**
 * Golden files held to what the Kotlin code makes of them now, as a rule (`@get:Rule val golden = SameLines()`):
 * each file's first differing line is gathered and the test fails once after, listing every file, so a change made
 * on purpose shows all the files it parts in one run rather than one per run.
 */
class SameLines : ErrorCollector() {
    fun check(name: String, expected: List<String>, actual: List<String>) {
        val at = (0 until maxOf(expected.size, actual.size)).firstOrNull { expected.getOrNull(it) != actual.getOrNull(it) } ?: return
        addError(AssertionError("$name line ${at + 1}\n  expected: ${expected.getOrElse(at) { END }}\n  actual:   ${actual.getOrElse(at) { END }}"))
    }

    /** As [check], for a golden's script (its `#`/`@` lines) against the generator's now: as the dumps read a script, trimmed, blank lines dropped. */
    fun checkScript(name: String, committed: List<String>, made: List<String>) =
        check("$name script", committed.map(String::trim).filter(String::isNotEmpty), made.map(String::trim).filter(String::isNotEmpty))

    /** As [check], for a file held byte for byte (null: none made, none expected): its first differing offset and both sizes. */
    fun checkBytes(name: String, expected: ByteArray?, actual: ByteArray?) {
        if (expected contentEquals actual) return
        if (expected == null || actual == null) {
            addError(AssertionError("$name: ${if (expected == null) "none expected, made ${actual!!.size} bytes" else "${expected.size} bytes expected, none made"}"))
            return
        }
        val at = (0 until minOf(expected.size, actual.size)).firstOrNull { expected[it] != actual[it] } ?: minOf(expected.size, actual.size)
        addError(AssertionError("$name: first unlike at byte $at; ${expected.size} bytes expected, ${actual.size} made"))
    }

    private companion object {
        const val END = "<end>"
    }
}

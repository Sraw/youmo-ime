/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

import org.fcitx.fcitx5.android.engine.phrase.TextVariables.Problem
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class TextVariablesTest {
    @Test
    fun aNameNotKnownAndADollarThatNamesNothingAreProblems() {
        assertEquals(listOf(Problem("\$yaer", dropped = true)), TextVariables.problems("\$yaer年"))
        assertEquals(listOf(Problem("\$5", dropped = false)), TextVariables.problems("\$5"))
        assertEquals(listOf(Problem("\$", dropped = false)), TextVariables.problems("price \$"))
        assertEquals(listOf(Problem("\${lua:x}", dropped = true)), TextVariables.problems("\${lua:x}"))
        assertEquals(listOf(Problem("\${open", dropped = false)), TextVariables.problems("a\${open"))
        assertEquals(emptyList<Problem>(), TextVariables.problems("\$year年\$\$\${month}"))
    }

    @Test
    fun whetherATextFillsAnythingIn() {
        assertTrue(TextVariables.fillsIn("\$year"))
        assertTrue(TextVariables.fillsIn("\$yaer"))
        assertTrue(TextVariables.fillsIn("US\$\$5"))
        assertFalse(TextVariables.fillsIn("US\$5"))
        assertFalse(TextVariables.fillsIn("\$5 \$"))
        assertFalse(TextVariables.fillsIn("plain"))
    }

    // the help's table names each of them, in the editor's order
    // contract: docs/words.md's table of the variables (its 变量 column) against TextVariables.NAMES
    @Test
    fun theHelpTablesEveryVariable() {
        val lines = File("../../docs/words.md").readLines().dropWhile { !it.startsWith("| 变量 |") }.takeWhile { it.startsWith("|") }
        val named = lines.flatMap { line -> Regex("`\\$([a-z_]+)`").findAll(line.split("|")[1]).map { it.groupValues[1] } }
        assertEquals(TextVariables.NAMES, named)
    }
}

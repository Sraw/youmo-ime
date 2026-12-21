/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.util.Calendar
import java.util.GregorianCalendar

class RustTextVariablesTest {
    private val now: Calendar = GregorianCalendar(2026, Calendar.DECEMBER, 16, 23, 16, 6)

    // the editor lists them by TextVariables.NAMES, the descriptions matched by place
    @Test
    fun everyNameTheEditorListsIsFilledIn() {
        val want = listOf(
            "2026", "26", "12", "12", "16", "16", "3", "23", "11", "PM", "下午", "16", "06",
            "二〇二六", "二六", "十二", "十六", "三", "二十三", "十一", "十六", "零六", "丙午", "马", "冬月", "初八",
        )
        assertEquals(want, TextVariables.NAMES.map { RustTextVariables.at("\${$it}", now) })
    }

    // a settings page shows them as they are typed: thrown on, the page went down
    @Test
    fun aTemplateIsAsWrittenWhereTheLibraryDoesNotLoad() {
        for (e in listOf(UnsatisfiedLinkError("none"), NoClassDefFoundError("after the first"))) {
            assertEquals("\$year", RustTextVariables.orAsWritten("\$year") { throw e })
        }
        assertThrows(IllegalStateException::class.java) { RustTextVariables.orAsWritten("\$year") { error("not the library") } }
    }

    // contract: what the editor marks (TextVariables.scan) is what typing does (Rust's)
    @Test
    fun problemsAreWhatFillingInDoes() {
        for (t in listOf("\$yaer年", "\$5", "price \$", "\${lua:x}", "a\${open", "\$\$x", "\$year\$\$5 \${day")) {
            val filled = RustTextVariables.at(t, now)
            for (p in TextVariables.problems(t)) {
                // a dropped one is not in what is typed, one kept is, as written
                if (p.dropped) assertFalse("$t: ${p.written}", p.written in filled) else assertTrue("$t: ${p.written}", p.written in filled)
            }
        }
        assertEquals("\$5 \$9 ! \${open", RustTextVariables.at("\$\$5 \$9 \$unknown! \${open", now))
    }
}

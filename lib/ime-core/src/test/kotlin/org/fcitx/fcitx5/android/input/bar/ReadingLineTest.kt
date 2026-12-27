/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class ReadingLineTest {

    // contract: PLACED's rows, whose columns HarmonyOS's test says
    @Test
    fun everyPlatformPlacesTheseAlike() {
        val rows = File("../../harmony/entry/src/test/ReadingLine.test.ets").readLines().filter { it.startsWith("  '") && '|' in it }
        assertTrue("${rows.size}", rows.size > 10)
        for (row in rows) {
            val (advances, widths, gap, width, textLeft, lefts) = row.substringAfter('\'').substringBefore('\'').split('|')
                .map { f -> f.split(' ').map { it.toFloatOrNull() ?: Float.NaN }.toFloatArray() }
            val p = ReadingLine.place(advances, widths, gap[0])
            assertEquals(row, width[0], p.width, 1e-4f)
            assertEquals(row, textLeft[0], p.textLeft, 1e-4f)
            assertArrayEquals(row, lefts, p.readingLefts, 1e-4f)
        }
    }

    private operator fun <T> List<T>.component6() = this[5]
}

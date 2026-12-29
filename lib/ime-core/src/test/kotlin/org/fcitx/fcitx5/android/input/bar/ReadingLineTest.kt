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
            val f = row.substringAfter('\'').substringBefore('\'').split('|')
                .map { n -> n.split(' ').map { it.toFloatOrNull() ?: Float.NaN }.toFloatArray() }
            val p = ReadingLine.place(f[0], f[1], f[2][0])
            assertEquals(row, f[3][0], p.width, 1e-4f)
            assertEquals(row, f[4][0], p.textLeft, 1e-4f)
            assertArrayEquals(row, f[5], p.readingLefts, 1e-4f)
        }
    }
}

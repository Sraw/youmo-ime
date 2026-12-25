/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

class LayoutReaderSpacesTest {
    // no JVM test can tell: Android's `\s`, `\w` and `\d` have the full-width space, letters and digits, the JVM's have not.
    // Anywhere in the code: a pattern may be of several lines, or a constant's
    @Test
    fun aLayoutsPatternsWriteTheirClassesOut() {
        val short = listOf("LayoutReader.kt", "LayoutCheck.kt").flatMap { name ->
            val code = File("src/commonMain/kotlin/org/fcitx/fcitx5/android/scene/layout/$name").readText().replace(Regex("""(?s)/\*.*?\*/|//[^\n]*"""), "")
            Regex("""\\[sSdDwW].{0,20}""").findAll(code).map { "$name: ${it.value}" }
        }
        assertEquals(emptyList(), short)
    }
}

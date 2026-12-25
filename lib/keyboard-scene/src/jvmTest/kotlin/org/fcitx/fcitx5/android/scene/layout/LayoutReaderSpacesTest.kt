/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals

class LayoutReaderSpacesTest {
    // no JVM test can tell: Android's `\s` has the full-width space, the JVM's has not
    @Test
    fun theReadersPatternsWriteTheirSpacesOut() {
        val reader = File("src/commonMain/kotlin/org/fcitx/fcitx5/android/scene/layout/LayoutReader.kt")
        val short = reader.readLines().filter { "Regex(" in it && Regex("""\\\\[sS]""").containsMatchIn(it) }
        assertEquals(emptyList(), short)
    }
}

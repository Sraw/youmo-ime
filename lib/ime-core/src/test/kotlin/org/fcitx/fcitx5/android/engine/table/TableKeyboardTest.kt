/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.table

import org.fcitx.fcitx5.android.Uat
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class TableKeyboardTest {

    @Test
    @Uat("TBL-51")
    fun atCompactAllTheRootsAreShownAsTheirNames() {
        val roots = TableRoots(mapOf('g' to "王"), mapOf('g' to listOf("王", "五", "一")))
        fun keyboard(labels: KeyLabels) = TableKeyboard("engine-wubi", setOf(';'), true, labels, roots)
        val compact = keyboard(KeyLabels.ROOTS).atHeight(compact = true)
        assertEquals(keyboard(KeyLabels.NAMES), compact)
        assertEquals("王", compact.label('g'))
        assertNull(compact.rootsOf('g'))
        assertEquals(keyboard(KeyLabels.ROOTS), keyboard(KeyLabels.ROOTS).atHeight(compact = false))
        for (labels in listOf(KeyLabels.NONE, KeyLabels.NAMES)) {
            assertEquals(keyboard(labels), keyboard(labels).atHeight(compact = true))
            assertEquals(keyboard(labels), keyboard(labels).atHeight(compact = false))
        }
    }
}

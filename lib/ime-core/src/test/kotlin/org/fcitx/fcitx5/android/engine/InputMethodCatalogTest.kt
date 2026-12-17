/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InputMethodCatalogTest {

    @Test
    fun aTextPackHas98WithBothItsTablesOnly() {
        val v1 = listOf("engine/pinyin.data", "engine/table/wbx.data", "engine/table/wbpy.data")
        assertFalse(InputMethodCatalog.hasWubi98(v1))
        assertFalse(InputMethodCatalog.hasWubi98(v1 + "engine/table/wbx98.data"))
        assertTrue(InputMethodCatalog.hasWubi98(v1 + "engine/table/wbx98.data" + "engine/table/wbpy98.data"))
    }
}

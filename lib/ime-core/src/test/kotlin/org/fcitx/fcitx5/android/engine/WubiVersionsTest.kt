/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine

import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI98
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI_PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.WUBI_PINYIN98
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** 五笔's two versions behind one listed input method, and what the text pack must have for 98. */
class WubiVersionsTest {

    @Test
    fun ninetyEightIsWubisAndWubiPinyinsTableAloneAndNeverListed() {
        assertEquals(WUBI98, InputMethodCatalog.tableOf(WUBI, wubi98 = true))
        assertEquals(WUBI_PINYIN98, InputMethodCatalog.tableOf(WUBI_PINYIN, wubi98 = true))
        assertEquals(WUBI, InputMethodCatalog.tableOf(WUBI, wubi98 = false))
        assertEquals(InputMethodCatalog.CANGJIE, InputMethodCatalog.tableOf(InputMethodCatalog.CANGJIE, wubi98 = true))
        assertEquals(WUBI98, EngineSettings(wubi98 = true).tableOf(WUBI))
        for (id in listOf(WUBI98, WUBI_PINYIN98)) {
            assertNull(InputMethodCatalog.listed(id))
            assertFalse(id in InputMethodCatalog.TABLES)
        }
        // 98's settings are 86's group's; its own file
        assertEquals("Wubi", InputMethodCatalog.tableMethod(WUBI98)?.group)
        assertEquals("WubiPinyin", InputMethodCatalog.tableMethod(WUBI_PINYIN98)?.group)
        assertEquals("wbpy98.data", InputMethodCatalog.tableMethod(WUBI_PINYIN98)?.file)
        assertEquals("wbx.data", InputMethodCatalog.tableMethod(WUBI)?.file)
        assertNull(InputMethodCatalog.tableMethod("engine-none"))
        // 五笔拼音 98 mixes pinyin in as 86's does: no lookup key
        assertNull(InputMethodCatalog.tableMethod(WUBI_PINYIN98)?.options?.pinyinKey)
        assertEquals('z', InputMethodCatalog.tableMethod(WUBI98)?.options?.pinyinKey)
    }

    @Test
    fun aTextPackHas98WithBothItsTablesOnly() {
        val v1 = listOf("engine/pinyin.data", "engine/table/wbx.data", "engine/table/wbpy.data")
        assertFalse(InputMethodCatalog.hasWubi98(v1))
        assertFalse(InputMethodCatalog.hasWubi98(v1 + "engine/table/wbx98.data"))
        assertTrue(InputMethodCatalog.hasWubi98(v1 + "engine/table/wbx98.data" + "engine/table/wbpy98.data"))
    }
}

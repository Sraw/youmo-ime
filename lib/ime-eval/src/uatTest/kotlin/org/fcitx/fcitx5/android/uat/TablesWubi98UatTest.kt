/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test

/** uat/10-tables.md: 五笔 and 五笔拼音 with 98 chosen, on the app's 98 tables. */
class TablesWubi98UatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    // as 五笔's 版本 sets it: 五笔拼音 follows the same choice
    private fun EngineReplay.wubi98() {
        engines.settings = engines.settings.copy(wubi98 = true)
    }

    @Test
    @Uat("TBL-80")
    fun wubi98TypesItsOwnCodes() {
        with(EngineReplay(im = InputMethodCatalog.WUBI)) {
            wubi98()
            type("trny")
            expectFirst("我")
            space()
            expectText("我")
            type("tgj")
            expectAmong("年")
        }
        // 86's 我 is trnt
        with(EngineReplay(im = InputMethodCatalog.WUBI)) {
            type("trny")
            assertTrue(candidates.toString(), candidates.firstOrNull() != "我")
        }
    }

    @Test
    @Uat("TBL-82")
    fun wubi98LooksUpByPinyinWithItsCodes() = with(EngineReplay(im = InputMethodCatalog.WUBI)) {
        wubi98()
        type("znian")
        assertEquals("tgj", hintOf("年"))
        pick("年")
        expectText("年")
    }

    @Test
    @Uat("TBL-85")
    fun wubiPinyin98MixesPinyinIn() {
        with(EngineReplay(im = InputMethodCatalog.WUBI_PINYIN)) {
            wubi98()
            type("trny")
            expectFirst("我")
        }
        with(EngineReplay(im = InputMethodCatalog.WUBI_PINYIN)) {
            wubi98()
            type("nian")
            expectAmong("年")
        }
    }
}

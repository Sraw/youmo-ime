/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.host.EngineOptions
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * 双拼's scheme: 小鹤 the default, a user's own kept.
 *
 * contract: the configs as 0.4.0 stores them (its schemes' names), which mutation cannot see.
 */
class SchemeMigrationTest {

    private fun read(text: String, upgrade: Boolean = false) = EngineOptions().apply { load(text, upgrade) }

    @Test
    fun theDefaultIsXiaoheForANewInstallAndAReset() {
        // nothing read (a new install, direct boot's defaults) and none stored on a 0.5 install
        for (text in listOf("", "# ShuangpinProfile=Xiaohe\nPageSize=5\n", "PageSize=5\n")) {
            val options = read(text)
            assertNull(text, options.schemeMigrated)
            assertEquals(text, EngineSettings.XIAOHE, options.toSettings(ModelLevel.HIGH).shuangpin)
        }
        // the option's default resets it; written, the default is left out (fcitx's way)
        val pinned = read("", upgrade = true)
        val page = pinned.page(InputMethodCatalog.SHUANGPIN)!!.apply { this[EngineSettings.SHUANGPIN_PROFILE].value = "" }
        assertTrue(pinned.setPage(InputMethodCatalog.SHUANGPIN, page))
        assertEquals(EngineSettings.XIAOHE, pinned.toSettings(ModelLevel.HIGH).shuangpin)
        assertTrue(pinned.page(InputMethodCatalog.SHUANGPIN)!![EngineSettings.SHUANGPIN_PROFILE].implicit)
        assertTrue(EngineOptions().text().lines().contains("# ShuangpinProfile=Xiaohe"))
    }

    @Test
    fun anUpgradeWithNoneIsPinnedToZiranma() {
        for (text in listOf("", "# ShuangpinProfile=Ziranma\nPageSize=5\n", "PageSize=5\n")) {
            val options = read(text, upgrade = true)
            assertEquals(text, EngineSettings.ZIRANMA, options.schemeMigrated)
            assertEquals(text, EngineSettings.ZIRANMA, options.toSettings(ModelLevel.HIGH).shuangpin)
            // written explicitly (not the default now), so a later read, settled, says 自然码 too
            assertTrue(text, options.text().lines().contains("ShuangpinProfile=Ziranma"))
            val again = read(options.text())
            assertNull(text, again.schemeMigrated)
            assertEquals(text, EngineSettings.ZIRANMA, again.toSettings(ModelLevel.HIGH).shuangpin)
            assertNull(text, read(options.text(), upgrade = true).schemeMigrated)
        }
    }

    @Test
    fun theKeptSchemesAreLeftAsTheyAre() {
        for (name in listOf(EngineSettings.ZIRANMA, EngineSettings.XIAOHE, "MS", EngineSettings.SHOUDAO, EngineSettings.LUAN17)) {
            for (upgrade in listOf(false, true)) {
                val options = read("ShuangpinProfile=$name\n", upgrade)
                assertNull(name, options.schemeMigrated)
                assertEquals(name, name, options.toSettings(ModelLevel.HIGH).shuangpin)
            }
        }
        assertEquals(listOf(EngineSettings.ZIRANMA, "MS", EngineSettings.XIAOHE, "Shoudao", "Luan17"), EngineSettings.SCHEMES.keys.toList())
    }

    @Test
    @Uat("SP-115")
    fun aUsersSchemeIsKeptZeroFoursAmongThem() {
        for (name in listOf("Ziguang", "ABC", "Zhongwenzhixing", "PinyinJiajia", "GB Standard", "Sogou", "own-3f9a1c07")) {
            val quoted = if (' ' in name) "\"$name\"" else name
            for (upgrade in listOf(false, true)) {
                val options = read("ShuangpinProfile=$quoted\nPageSize=5\n", upgrade)
                assertNull(name, options.schemeMigrated)
                assertEquals(name, name, options.toSettings(ModelLevel.HIGH).shuangpin)
                assertEquals(name, name, read(options.text()).toSettings(ModelLevel.HIGH).shuangpin)
            }
        }
    }

    @Test
    fun anUpgradeWithAnEmptyOrUnknownSchemeIsPinnedToZiranmaAsWithNone() {
        assertRows(listOf("" to "empty", "Foo" to "no scheme", "own-../../x" to "no id", "own-3F9A1C07" to "no id"), { "${it.first}: ${it.second}" }) { (stored, _) ->
            val options = read("ShuangpinProfile=$stored\n", upgrade = true)
            assertEquals(EngineSettings.ZIRANMA, options.schemeMigrated)
            assertEquals(EngineSettings.ZIRANMA, options.toSettings(ModelLevel.HIGH).shuangpin)
            val settled = read("ShuangpinProfile=$stored\n")
            assertNull(settled.schemeMigrated)
            assertEquals(EngineSettings.XIAOHE, settled.toSettings(ModelLevel.HIGH).shuangpin)
        }
    }
}

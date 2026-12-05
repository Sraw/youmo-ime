/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.CodeTable
import org.fcitx.fcitx5.android.engine.data.TestCharLevels
import org.fcitx.fcitx5.android.engine.learn.Kinds
import org.fcitx.fcitx5.android.engine.learn.LearnLog
import org.fcitx.fcitx5.android.engine.learn.LearnRecord
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.learn.control.WordKind
import org.fcitx.fcitx5.android.engine.platform.Blobs
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.table.TableRoots
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.FileNotFoundException
import java.io.IOException

/** One 五笔 typing 86's or 98's table as set; what it learns under a code is each version's own. */
class EnginesWubi98Test : EnginesFixture() {

    private val wubi = InputMethodCatalog.WUBI

    private fun settings(v98: Boolean) = EngineSettings(pageSize = 3, tables = mapOf("Wubi" to TableSettings(autoSelect = false, orderByUse = true)), wubi98 = v98)

    private fun Engines.shown(v98: Boolean, code: String): List<String> {
        onEvent(wubi, EngineEvent.RESET, 0)
        settings = settings(v98)
        return type(wubi, code).candidates.also { onEvent(wubi, EngineEvent.RESET, 0) }
    }

    @Test
    @Uat("TBL-80")
    fun wubiTypes98sCodesWhere98IsChosenWithItsRoots() {
        Engines(::load, null).use { engines ->
            assertEquals(listOf("年"), engines.shown(true, "tgj"))
            assertTrue(engines.shown(true, "trny").contains("我"))
            assertSame(TableRoots.WUBI98, engines.tableKeyboard(wubi)?.roots)
            assertFalse("年" in engines.shown(false, "tgj"))
            assertSame(TableRoots.WUBI86, engines.tableKeyboard(wubi)?.roots)
        }
    }

    // z looks up by pinyin as in 86, hinting the version's code
    @Test
    @Uat("TBL-82")
    fun zLooksUpByPinyinWith98sCodes() {
        Engines(::load, null).use { engines ->
            fun hint(v98: Boolean): String {
                engines.onEvent(wubi, EngineEvent.RESET, 0)
                engines.settings = settings(v98)
                val shown = engines.type(wubi, "zni")
                return shown.hints[shown.candidates.indexOf("你")]
            }
            assertEquals("wqi", hint(true))
            assertEquals("wqiy", hint(false))
        }
    }

    @Test
    @Uat("TBL-83")
    fun whatIsLearnedUnderACodeIsEachVersions() {
        val dir = MemoryFiles()
        Engines(::load, dir).use { engines ->
            engines.settings = settings(true)
            engines.onEvent(wubi, EngineEvent.RESET, 0)
            engines.onEvent(wubi, EngineEvent.PICK, engines.type(wubi, "kkkk").candidates.indexOf("员"))
            // 叫 blocked under 86's kkkk: 98's still has it
            engines.onEvent(wubi, EngineEvent.RESET, 0)
            engines.settings = settings(false)
            val at = engines.type(wubi, "kkkk").candidates.indexOf("叫")
            assertTrue(engines.learning(wubi, LearningOp.Block(at, "叫")) is LearningResult.Done)
            assertEquals(listOf("员"), engines.shown(false, "kkkk"))
            assertTrue("叫" in engines.shown(true, "kkkk"))
            // 恢复码表顺序 on 五笔's page while 98 is chosen is 98's
            engines.settings = settings(true)
            assertEquals(LearningResult.Done(), engines.learning(null, LearningOp.ResetTableOrder(wubi)))
        }
        val records = records(dir)
        val picked = records.filterIsInstance<LearnRecord.Commit>().flatMap { c -> c.rows.map { it.code.kind } }.distinct()
        assertEquals(listOf(Kinds.table(InputMethodCatalog.WUBI98)), picked)
        assertEquals(listOf(wubi), records.filterIsInstance<LearnRecord.TableBlock>().map { it.im })
        assertEquals(listOf(InputMethodCatalog.WUBI98), records.filterIsInstance<LearnRecord.TableOrderReset>().map { it.im })
    }

    // a word remembered in one version is offered there alone, and the menu says it is the user's there
    @Test
    @Uat("TBL-84")
    fun aRememberedWordIsItsVersions() {
        val dir = MemoryFiles()
        LearnLog(dir.file(LearnLog.FILE)).apply {
            open()
            absorb(listOf(LearnRecord.TableWordRow(InputMethodCatalog.WUBI98, "tgtr", "年我", 1), LearnRecord.TableWordRow(wubi, "tgtr", "你好", 1)))
            close()
        }
        Engines(::load, dir).use { engines ->
            assertEquals(listOf("年我"), engines.shown(true, "tgtr"))
            assertEquals(listOf("你好"), engines.shown(false, "tgtr"))
            engines.settings = settings(true)
            engines.type(wubi, "tgtr")
            assertEquals(WordKind.MINE, (engines.learning(wubi, LearningOp.Menu(0, "年我")) as LearningResult.Menu).kind)
        }
    }

    // 98's wqj commits 体 alone, cutting 你日 (wqjj) short: told under 五笔 where 98 is chosen, by 98's blocks
    @Test
    @Uat("TBL-12")
    fun aWordCutShortIn98IsToldUnderWubi() {
        wubi98Data = CodeTable.Builder().header("键码", "abcdefghijklmnopqrstuvwxy").header("码长", "4").rule("e2", "p11+p12+p21+p22")
            .entry("wqi", "你").entry("jjjj", "日").entry("wqj", "体")
            .build().toByteArray()
        fun told(v98: Boolean, blockedIn: String? = null): Map<String, List<Pair<String, String>>> {
            val files = MemoryFiles()
            if (blockedIn != null) {
                LearnLog(files.file(LearnLog.FILE)).apply {
                    open()
                    event { minute, _ -> LearnRecord.TableBlock(minute, blockedIn, "wqj", "体", on = true) }
                    close()
                }
            }
            return Engines(::load, files, warmUps = inPlace).use { engines ->
                engines.settings = EngineSettings(wubi98 = v98)
                engines.sameCodes(listOf("你日"), listOf(wubi))
            }
        }
        val cut = mapOf("你日" to listOf(wubi to "体"))
        assertRows(
            "98 chosen" to { assertEquals(cut, told(true)) },
            "86 chosen: its table cannot code 日" to { assertEquals(emptyMap<String, Any>(), told(false)) },
            "体 blocked under 98's wqj" to { assertEquals(emptyMap<String, Any>(), told(true, InputMethodCatalog.WUBI98)) },
            "体 blocked under 86's wqj only" to { assertEquals(cut, told(true, wubi)) },
        )
    }

    // the version left goes, its coded user words with it: chosen again, its table is read anew
    @Test
    fun theVersionLeftIsLetGo() {
        fun reads(file: String) = loaded.count { it == "${InputMethodCatalog.TABLE_DIR}/$file" }
        Engines(::load, null, warmUps = inPlace).use { engines ->
            engines.shown(true, "tgj")
            engines.shown(false, "tgj")
            engines.shown(true, "tgj")
            assertEquals(2, reads("wbx98.data"))
            // another setting changed: the table stays
            engines.onEvent(wubi, EngineEvent.RESET, 0)
            engines.settings = settings(true).copy(pageSize = 4)
            engines.type(wubi, "tgj")
            assertEquals(2, reads("wbx98.data"))
        }
    }

    // a v1 text pack has no 98 tables: 生僻字屏蔽's grid reads the others, telling of a missing listed one only
    @Test
    fun missing98TablesAreNoErrorForTheRareGrid() {
        wubi98Data = null
        charLevels = TestCharLevels.bytes
        val told = ArrayList<IOException>()
        val blobs = Blobs { path -> if (path.endsWith("98.data")) throw FileNotFoundException(path) else load(path) }
        Engines(blobs, null, onError = { told += it }, warmUps = inPlace).use { engines ->
            checkNotNull(engines.rareGrid())
        }
        assertTrue(told.toString(), told.any { "cj.data" in it.message.orEmpty() })
        assertTrue(told.toString(), told.none { "98" in it.message.orEmpty() })
    }
}

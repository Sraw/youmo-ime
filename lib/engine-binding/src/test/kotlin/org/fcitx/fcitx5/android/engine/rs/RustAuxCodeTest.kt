/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class RustAuxCodeTest {

    @get:Rule
    val temp = TemporaryFolder()

    @Test
    fun aPackLacksTheSchemesWhoseTableIsNotAmongItsFiles() {
        assertEquals(listOf("Moran", "Moqi", "Hexing", "Huma", "Wubi86", "Wubi98"), RustAuxCode.lacking(listOf("engine/pinyin.data")))
        assertEquals(listOf("Moran", "Hexing", "Huma", "Wubi86", "Wubi98"), RustAuxCode.lacking(listOf("engine/table/auxcode-moqi.data")))
    }

    @Test
    fun anImportIsCountedAndAFailedOneKeepsTheLast() {
        val dir = temp.newFolder("engine")
        assertEquals(RustAuxCode.Kept(0, false), RustAuxCode.imported(dir))
        assertEquals(RustAuxCode.Imported(null, 2, 3, 1), RustAuxCode.import(dir, "镇=jv\n镇=jq\n行=xd\n坏行\n".toByteArray()))
        assertEquals("too few to tell how it is coded", RustAuxCode.Kept(2, true), RustAuxCode.imported(dir))
        // as 五笔 86 codes them, ten of the characters a table of initials is told by
        RustAuxCode.import(dir, "林=ss\n钱=qg\n打=rs\n说=yu\n河=ik\n花=aw\n地=fb\n妈=vc\n笑=tt\n轻=lc\n".toByteArray())
        assertEquals(RustAuxCode.Kept(10, false), RustAuxCode.imported(dir))
        assertEquals("empty", RustAuxCode.import(dir, "# nothing\n".toByteArray()).failure)
        assertEquals(RustAuxCode.Kept(10, false), RustAuxCode.imported(dir))
        RustAuxCode.import(dir, "林=mm\n钱=jd\n打=fd\n说=yh\n河=dk\n花=ch\n地=tb\n妈=nm\n笑=vy\n轻=ig\n".toByteArray())
        assertEquals(RustAuxCode.Kept(10, true), RustAuxCode.imported(dir))
    }
}

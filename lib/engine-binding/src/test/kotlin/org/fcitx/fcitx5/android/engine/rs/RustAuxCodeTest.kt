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
    fun anImportIsCountedAndAFailedOneKeepsTheLast() {
        val dir = temp.newFolder("engine")
        assertEquals(RustAuxCode.Kept(0, false), RustAuxCode.imported(dir))
        assertEquals(RustAuxCode.Imported(null, 2, 3, 1), RustAuxCode.import(dir, "镇=jv\n镇=jq\n行=xd\n坏行\n".toByteArray()))
        assertEquals(RustAuxCode.Kept(2, false), RustAuxCode.imported(dir))
        assertEquals("empty", RustAuxCode.import(dir, "# nothing\n".toByteArray()).failure)
        assertEquals(2, RustAuxCode.imported(dir).chars)
        RustAuxCode.import(dir, "林=mm\n打=fd\n".toByteArray())
        assertEquals(RustAuxCode.Kept(2, true), RustAuxCode.imported(dir))
    }
}

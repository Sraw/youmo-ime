/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeFalse
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.io.IOException

class EngineBeforeRustTest {
    @get:Rule
    val dir = TemporaryFolder()

    @Test
    fun aCopyThatFailsDropsTheLastOne() {
        val files = dir.root
        val engine = File(files, "engine").apply { mkdirs() }
        File(engine, "words").writeText("old")
        EngineBeforeRust.copy(files)
        assertEquals("old", File(EngineBeforeRust.copyOf(files), "words").readText())

        File(engine, "words").writeText("learned since")
        val unreadable = File(engine, "habits").apply { writeText("x") }
        unreadable.setReadable(false)
        assumeFalse("root reads anything", unreadable.canRead())
        try {
            EngineBeforeRust.copy(files)
            throw AssertionError("an unreadable file copied")
        } catch (_: IOException) {
            // expected
        } finally {
            unreadable.setReadable(true)
        }
        assertFalse("a restore would bring back the old words", EngineBeforeRust.copyOf(files).exists())
        assertFalse(EngineBeforeRust.restore(files))
        assertTrue(File(engine, "words").exists())
    }
}

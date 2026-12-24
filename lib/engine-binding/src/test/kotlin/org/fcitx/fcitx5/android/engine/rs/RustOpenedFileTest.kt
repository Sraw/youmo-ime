/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.pack.OpenedFile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream

/** The rule itself is tested in Rust (`backup::opened_file`). */
class RustOpenedFileTest {
    private fun of(text: String, name: String?) = RustOpenedFile.of(ByteArrayInputStream(text.toByteArray()), name)

    @Test
    fun theContentThenTheName() {
        assertEquals(OpenedFile.LAYOUT, of("<keyboard/>", "a.txt"))
        assertEquals(OpenedFile.SCHEME, of("[方案]", null))
        assertEquals(OpenedFile.DICTIONARY, of("你好", "a.scel"))
        assertEquals(
            listOf(OpenedFile.PACK, OpenedFile.BACKUP, OpenedFile.THEME, OpenedFile.OTHER),
            listOf("a.youmopack", "a.youmobackup", "a.theme", null).map { RustOpenedFile.of(null, it) },
        )
    }

    @Test
    fun aStreamThatFailsGoesByItsNameAndIsClosed() {
        var closed = false
        val failing = object : InputStream() {
            override fun read(): Int = throw IOException("gone")
            override fun close() {
                closed = true
            }
        }
        assertEquals(OpenedFile.THEME, RustOpenedFile.of(failing, "a.theme"))
        assertTrue(closed)
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.io.InputStream
import java.nio.charset.Charset
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

class OpenedFileTest {

    private fun zip(vararg names: String, charset: Charset = Charsets.UTF_8): ByteArray = ByteArrayOutputStream().also { out ->
        ZipOutputStream(out, charset).use { z -> names.forEach { z.putNextEntry(ZipEntry(it)); z.write("{}".toByteArray()); z.closeEntry() } }
    }.toByteArray()

    private fun of(bytes: ByteArray, name: String? = null) = OpenedFile.of(ByteArrayInputStream(bytes), name)

    private val cut = zip(PackManifest.NAME).copyOf(12)

    @Test
    fun aStreamThatFailsIsOtherAndClosed() {
        var closed = false
        val failing = object : InputStream() {
            override fun read(): Int = throw IOException("gone")
            override fun close() {
                closed = true
            }
        }
        assertEquals(OpenedFile.OTHER, OpenedFile.of(failing))
        assertTrue(closed)
    }
}

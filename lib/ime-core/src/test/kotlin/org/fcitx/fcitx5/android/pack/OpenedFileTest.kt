/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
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
    @Uat("ST-372")
    fun aFileIsToldByItsFirstEntryThenItsName() = assertRows(
        "a file manager's URI may name no extension: the first entry alone says which" to {
            assertEquals(OpenedFile.PACK, of(zip(PackManifest.NAME, PackManifest.SIGNATURE, "engine/pinyin.data")))
            assertEquals(OpenedFile.BACKUP, of(zip(OpenedFile.BACKUP_MANIFEST, "settings.json")))
        },
        "the manifest not first is no pack PackShelf would take, a zip of words none either" to {
            assertEquals(OpenedFile.OTHER, of(zip("engine/pinyin.data", PackManifest.NAME)))
            assertEquals(OpenedFile.OTHER, of(zip("words.txt")))
        },
        "a damaged pack or backup goes to its own import, which says what is wrong, not to the dictionary's question" to {
            assertEquals(OpenedFile.PACK, of(cut, "words.youmopack"))
            assertEquals(OpenedFile.BACKUP, of(zip("settings.json"), "youmo_2026.YOUMOBACKUP"))
            assertEquals(OpenedFile.OTHER, of(cut, "words.txt"))
            assertEquals(OpenedFile.OTHER, of(cut, "youmopack"))
        },
        "the content before the name: a backup named as a pack is a backup" to {
            assertEquals(OpenedFile.BACKUP, of(zip(OpenedFile.BACKUP_MANIFEST), "x.youmopack"))
        },
        "no zip: a word list, nothing, a picture opened by mistake, a zip cut inside its first header" to {
            assertEquals(OpenedFile.OTHER, of("你好 ni'hao\n".toByteArray()))
            assertEquals(OpenedFile.OTHER, of(ByteArray(0)))
            assertEquals(OpenedFile.OTHER, of(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D)))
            assertEquals(OpenedFile.OTHER, of(cut))
        },
        "a zip of a Chinese Windows, its entry's name in GBK, is read without a throw, then told by its name" to {
            val gbk = zip("词库.txt", charset = Charset.forName("GBK"))
            assertEquals(OpenedFile.OTHER, of(gbk))
            assertEquals(OpenedFile.PACK, of(gbk, "x.youmopack"))
        },
    )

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

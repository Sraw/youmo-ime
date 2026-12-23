/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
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
            assertEquals(OpenedFile.PACK, of(zip(PackManifest.NAME, "manifest.sig", "engine/pinyin.data")))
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
    @Uat("ST-535", "ST-536", "ST-537", "SP-125")
    fun aThemeByItsFirstEntryALayoutByItsRootThenByTheirNames() {
        fun text(t: String, name: String? = null) = of(t.toByteArray(), name)
        assertRows(
            "a 4.0 pack without its name, as the app and the web maker write it" to {
                assertEquals(OpenedFile.THEME, of(zip("theme.xml", "key.png")))
                assertEquals(OpenedFile.OTHER, of(zip("key.png", "theme.xml")))
            },
            "a double pinyin scheme by its first section, or by its name" to {
                assertEquals(OpenedFile.SCHEME, text("\uFEFF; 群友的\r\n[方案]\r\n方案名称=我的小鹤\r\n"))
                assertEquals(OpenedFile.SCHEME, text("iu=Q", "mine.YOUMOSP"))
                assertEquals(OpenedFile.OTHER, text("你好\n[方案]\n"))
            },
            "a 3.0 theme's first entry says nothing: its name does, damaged ones too" to {
                assertEquals(OpenedFile.THEME, of(zip("mine.json"), "mine.theme"))
                assertEquals(OpenedFile.OTHER, of(zip("mine.json")))
                assertEquals(OpenedFile.THEME, of(cut, "mine.THEME"))
                assertEquals(OpenedFile.THEME, text("", "a.theme"))
            },
            "a layout by its root, past the declaration and what is said before it" to {
                assertEquals(OpenedFile.LAYOUT, text("<keyboard id=\"a\">"))
                assertEquals(OpenedFile.LAYOUT, text("\uFEFF<?xml version=\"1.0\"?>\n<!-- <theme> > -->\r\n<!--a--><keyboard\n id=\"a\"/>"))
                assertEquals(OpenedFile.LAYOUT, text("<keyboard/>", "a.txt"))
                assertEquals(OpenedFile.LAYOUT, text("<keyboard>", "a.layout.xml"))
            },
            "other text is not one, unless its name says so" to {
                for (t in listOf("<keyboards>", "<keyboard", "<LinearLayout>", "<!-- <keyboard> ", "<?xml", "x<keyboard>", "<svg/>", "<!DOCTYPE keyboard><keyboard>")) {
                    assertEquals(t, OpenedFile.OTHER, text(t))
                    assertEquals(t, OpenedFile.LAYOUT, text(t, "a.layout"))
                }
            },
            "past what a layout may hold it is not looked for" to {
                assertEquals(OpenedFile.OTHER, text(" ".repeat(CustomLayoutFiles.MAX_BYTES.toInt()) + "<keyboard>"))
            },
            "one that did not open, by its name alone" to {
                assertEquals(OpenedFile.THEME, OpenedFile.named("我的.theme"))
                assertEquals(OpenedFile.LAYOUT, OpenedFile.named("a.b.Layout"))
                assertEquals(OpenedFile.OTHER, OpenedFile.named("layout"))
                assertEquals(OpenedFile.OTHER, OpenedFile.named(null))
            },
        )
    }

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

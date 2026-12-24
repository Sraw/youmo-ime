/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import java.io.BufferedInputStream
import java.io.IOException
import java.io.InputStream
import java.util.zip.ZipInputStream

/** A file another app opens with this one, told by its first zip entry or its root element, then its name: a file manager's URI may have no extension, its MIME type none of ours. */
enum class OpenedFile {
    PACK,
    BACKUP,

    /** a 4.0 pack, or by its name a 3.0 theme, whose first entry says nothing */
    THEME,
    LAYOUT,

    /** a 双拼 scheme: `.youmosp`, or fcitx5's own `.ini` */
    SCHEME,

    /** a dictionary or word list, or a file that is none: the dictionary import says which */
    OTHER,
    ;

    companion object {
        /** A backup's first entry (Rust's `backup::MANIFEST`). */
        const val BACKUP_MANIFEST = "youmo-backup.json"

        // a theme pack's first entry, as the app's export and the web maker write it (ThemePackFiles.THEME_XML)
        private const val THEME_XML = "theme.xml"

        /**
         * Reads the start of [input], a zip's up to its first entry's header, and closes it. A file whose content says none is
         * told by its [name] ([named]).
         */
        fun of(input: InputStream, name: String? = null): OpenedFile {
            val read = try {
                BufferedInputStream(input).use { if (it.startsAsZip()) byFirstEntry(it) else byRoot(it) }
            } catch (_: IOException) {
                OTHER
            } catch (_: IllegalArgumentException) {
                // an entry's name not UTF-8
                OTHER
            }
            return if (read != OTHER) read else named(name)
        }

        /** By [name]'s extension: one damaged, or that would not open, is then refused by its own import, which says why; else [OTHER]. */
        fun named(name: String?): OpenedFile = when (name?.substringAfterLast('.', "")?.lowercase()) {
            "youmopack" -> PACK
            "youmobackup" -> BACKUP
            "theme" -> THEME
            "layout" -> LAYOUT
            "youmosp" -> SCHEME
            else -> OTHER
        }

        private fun BufferedInputStream.startsAsZip(): Boolean {
            mark(2)
            return (read() == 'P'.code && read() == 'K'.code).also { reset() }
        }

        private fun byFirstEntry(input: InputStream): OpenedFile = when (ZipInputStream(input).use { it.nextEntry?.name }) {
            PackManifest.NAME -> PACK
            BACKUP_MANIFEST -> BACKUP
            THEME_XML -> THEME
            else -> OTHER
        }

        // no more than a layout may have
        private fun byRoot(input: InputStream): OpenedFile {
            val head = ByteArray(CustomLayoutFiles.MAX_BYTES.toInt())
            var got = 0
            while (got < head.size) {
                val n = input.read(head, got, head.size - got)
                if (n < 0) break
                got += n
            }
            val text = head.decodeToString(0, got)
            return if (isLayout(text)) LAYOUT else if (isScheme(text)) SCHEME else OTHER
        }

        // its first section, after comments
        private fun isScheme(text: String) =
            text.removePrefix(BOM.toString()).lineSequence().map { it.trim() }.firstOrNull { it.isNotEmpty() && it[0] !in "#;" } == SCHEME_SECTION

        // <keyboard after the declaration and comments, by hand: the import's reader refuses what is wrong further on
        private fun isLayout(text: String): Boolean {
            var at = if (text.startsWith(BOM)) 1 else 0
            while (true) {
                while (at < text.length && text[at].isWhitespace()) at++
                val (open, close) = SKIPPED.firstOrNull { text.startsWith(it.first, at) } ?: break
                val end = text.indexOf(close, at + open.length)
                if (end < 0) return false
                at = end + close.length
            }
            val after = text.getOrNull(at + ROOT.length) ?: return false
            return text.startsWith(ROOT, at) && (after.isWhitespace() || after == '>' || after == '/')
        }

        private const val BOM = '\uFEFF'
        private const val SCHEME_SECTION = "[方案]"
        private const val ROOT = "<keyboard"
        private val SKIPPED = listOf("<?" to "?>", "<!--" to "-->")
    }
}

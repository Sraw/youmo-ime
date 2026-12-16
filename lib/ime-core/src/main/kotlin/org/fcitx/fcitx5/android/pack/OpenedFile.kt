/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

import java.io.IOException
import java.io.InputStream
import java.util.zip.ZipInputStream

/** A file another app opens with this one, told by its first zip entry, then its name: a file manager's URI may have no extension, its MIME type none of ours. */
enum class OpenedFile {
    PACK,
    BACKUP,

    /** a dictionary or word list, or a file that is none: the dictionary import says which */
    OTHER,
    ;

    companion object {
        /** A backup's first entry (Rust's `backup::MANIFEST`). */
        const val BACKUP_MANIFEST = "youmo-backup.json"

        /**
         * Reads [input] up to its first entry's header and closes it. A file whose first entry says neither is told by its
         * [name]'s extension, where there is one: a damaged pack or backup is then refused by its own import, which says why;
         * anything else is [OTHER].
         */
        fun of(input: InputStream, name: String? = null): OpenedFile {
            val read = try {
                when (ZipInputStream(input).use { it.nextEntry?.name }) {
                    PackManifest.NAME -> PACK
                    BACKUP_MANIFEST -> BACKUP
                    else -> OTHER
                }
            } catch (_: IOException) {
                OTHER
            } catch (_: IllegalArgumentException) {
                // an entry's name not UTF-8
                OTHER
            }
            val ext = name?.substringAfterLast('.', "")?.lowercase()
            return when {
                read != OTHER -> read
                ext == "youmopack" -> PACK
                ext == "youmobackup" -> BACKUP
                else -> OTHER
            }
        }
    }
}

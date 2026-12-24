/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsOpenedFile
import org.fcitx.fcitx5.android.engine.rs.ffi.openedFile
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.pack.OpenedFile
import java.io.ByteArrayOutputStream
import java.io.InputStream

/** What a file opened from another app is, on `youmo-backup`'s rule. Throws a [LinkageError] where the library does not load. */
object RustOpenedFile {
    /** Reads [input]'s start and closes it; one that fails, or null, is told by its [name]. */
    fun of(input: InputStream?, name: String?): OpenedFile = when (openedFile(runCatching { input?.use(::head) }.getOrNull() ?: ByteArray(0), name)) {
        RsOpenedFile.PACK -> OpenedFile.PACK
        RsOpenedFile.BACKUP -> OpenedFile.BACKUP
        RsOpenedFile.THEME -> OpenedFile.THEME
        RsOpenedFile.LAYOUT -> OpenedFile.LAYOUT
        RsOpenedFile.SCHEME -> OpenedFile.SCHEME
        RsOpenedFile.DICTIONARY -> OpenedFile.DICTIONARY
        RsOpenedFile.OTHER -> OpenedFile.OTHER
    }

    private fun head(input: InputStream): ByteArray {
        val out = ByteArrayOutputStream()
        val buffer = ByteArray(CHUNK)
        while (out.size() < CustomLayoutFiles.MAX_BYTES) {
            val n = input.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        return out.toByteArray()
    }

    private const val CHUNK = 8192
}

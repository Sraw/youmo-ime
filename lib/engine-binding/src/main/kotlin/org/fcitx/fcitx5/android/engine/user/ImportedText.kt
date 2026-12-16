/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.data.DataFormatException
import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryException
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryLines
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryText
import org.fcitx.fcitx5.android.engine.rs.ffi.exportAsDictionary
import org.fcitx.fcitx5.android.engine.rs.ffi.importedText
import org.fcitx.fcitx5.android.engine.rs.ffi.isOwnExport
import org.fcitx.fcitx5.android.engine.rs.ffi.isUserExport
import org.fcitx.fcitx5.android.engine.rs.ffi.scelLines
import org.fcitx.fcitx5.android.engine.rs.ffi.typedWordPinyin
import java.io.File
import java.io.IOException

/** Other programs' word files, and this one's exports, as the engine reads them. */
object ImportedText {

    /** A text file's characters, whichever encoding it is in; null for one with a NUL: a picture or a pack picked by mistake. */
    fun decodeText(bytes: ByteArray): String? = decode(bytes).takeIf { '\u0000' !in it }

    fun decode(bytes: ByteArray): String = importedText(bytes)

    /** Whether a file starting with [head] is an export this app wrote. */
    fun isOwnExport(head: ByteArray): Boolean = org.fcitx.fcitx5.android.engine.rs.ffi.isOwnExport(head)

    /** [isOwnExport], and the exports of the versions before it. */
    fun isUserExport(head: ByteArray): Boolean = org.fcitx.fcitx5.android.engine.rs.ffi.isUserExport(head)

    /** The [export] of a user dictionary as a dictionary's lines in [out]. */
    fun exportAsDictionary(export: File, out: File) = io { exportAsDictionary(export.path, out.path) }

    /** A learning backup or a bare learning log by its [head]. */
    fun isLearningBackup(head: ByteArray): Boolean = org.fcitx.fcitx5.android.engine.rs.ffi.isLearningBackup(head)

    /** A 搜狗 `.scel`'s words, a line each as the user dictionary takes them. */
    fun scelLines(bytes: ByteArray): List<String> = io { org.fcitx.fcitx5.android.engine.rs.ffi.scelLines(bytes) }

    /** A 搜狗 `.scel` as a text dictionary's lines in [out]. */
    fun scelAsDictionary(file: File, out: File) = io { dictionaryText(file.path, sogou = true, out.path) }

    /**
     * A libime `.dict` as a text dictionary's lines in [out].
     *
     * @throws DataFormatException for a malformed file
     */
    fun libimeAsDictionary(file: File, out: File) = io { dictionaryText(file.path, sogou = false, out.path) }

    /** The pinyin of [text] typed in by hand as [pinyin] is read; null where it does not fit. */
    fun typedPinyin(text: String, pinyin: String): String? = typedWordPinyin(text, pinyin)

    /** [lines] of a libime text dictionary as `text pin'yin cost`, unreadable ones left out. */
    fun dictionaryText(lines: Sequence<String>): Sequence<String> = lines.chunked(LINES).flatMap(::dictionaryLines)

    // a call's worth
    private const val LINES = 2048

    private fun <T> io(read: () -> T): T = try {
        read()
    } catch (e: DictionaryException.Damaged) {
        throw DataFormatException(e.message.orEmpty(), e)
    } catch (e: DictionaryException) {
        throw IOException(e.message, e)
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.engine.rs.ffi.RsQuickPhraseEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsQuickPhraseUsed
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseFormatMine
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseNote
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseOrdered
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseParseUsed
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseReadMine
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseReservedFolder
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseReservedFolders
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseValidFolder
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseValidKey
import org.fcitx.fcitx5.android.engine.rs.ffi.quickPhraseValidNote
import org.fcitx.fcitx5.android.engine.user.dictionaryCall

/**
 * The user's quick phrase files (`mine.mb`, fcitx's `.mb` with notes and folders, and `mine.used`) and their checks:
 * the Rust host's `quickphrase_book.rs`.
 */
object QuickPhraseFiles {
    val RESERVED_FOLDERS: Set<String> by lazy { quickPhraseReservedFolders().toSet() }

    /** Deduplicated, over-long ones dropped, grouped by folder; what is left out goes at the next write. */
    fun readMine(bytes: ByteArray): QuickPhraseMine =
        dictionaryCall { quickPhraseReadMine(bytes) }.let { m -> QuickPhraseMine(m.entries.map(::entry), m.folders) }

    fun parseMine(bytes: ByteArray): List<QuickPhraseEntry> = readMine(bytes).entries

    fun parseUsed(text: String): Map<QuickPhraseEntry, Long> = dictionaryCall { quickPhraseParseUsed(text) }.associate { entry(it.entry) to it.at }

    /** [mine] as the list shows it: last used first, never used ones in the file's order. */
    fun ordered(mine: List<QuickPhraseEntry>, used: Map<QuickPhraseEntry, Long>): List<QuickPhraseEntry> =
        dictionaryCall { quickPhraseOrdered(mine.map(::told), used.map { (e, at) -> RsQuickPhraseUsed(told(e), at) }) }.map(::entry)

    fun formatMine(entries: List<QuickPhraseEntry>, folders: List<String> = emptyList()): String =
        dictionaryCall { quickPhraseFormatMine(entries.map(::told), folders) }

    /** A note or folder name as it is kept: one line, trimmed. */
    fun note(raw: String): String = quickPhraseNote(raw)

    /** Every character one a key may have (visible ASCII); asked at each change of the key field, so no FFI call. */
    fun keyChars(text: String): Boolean = text.all { it in '!'..'~' }

    fun validKey(key: String): Boolean = quickPhraseValidKey(key)

    fun validNote(note: String): Boolean = quickPhraseValidNote(note)

    fun validFolder(name: String): Boolean = quickPhraseValidFolder(name)

    fun reservedFolder(name: String): Boolean = quickPhraseReservedFolder(name)

    private fun entry(e: RsQuickPhraseEntry) = QuickPhraseEntry(e.key, e.content, e.note, e.folder, e.variables)

    private fun told(e: QuickPhraseEntry) = RsQuickPhraseEntry(e.key, e.content, e.note, e.folder, e.variables)
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/**
 * A user's quick phrase: [key] ASCII (engine-binding's `QuickPhraseFiles.validKey`); [folder] only sorts the settings page, never the search;
 * [variables] 使用变量, [content] filled in as it is shown and typed.
 */
data class QuickPhraseEntry(val key: String, val content: String, val note: String = "", val folder: String = "", val variables: Boolean = false) {
    /** The same entry to the user: key case, folder and [variables] aside (a move is no new entry). */
    fun sameAs(other: QuickPhraseEntry): Boolean = content == other.content && note == other.note && folded(key) == folded(other.key)

    /** Out of any folder, [variables] aside: what `mine.used` keys its time by, and what finds it again after a move. */
    val unfiled: QuickPhraseEntry get() = if (folder.isEmpty() && !variables) this else copy(folder = "", variables = false)

    /** No key: an old Chinese-first key moved into [note] on read (as the user's file is read); listed with nothing typed. */
    val keyless: Boolean get() = key.isEmpty()

    private companion object {
        // each code point lowered as find lowers them, not String.lowercase's locale and special cases
        fun folded(key: String): String {
            val out = StringBuilder(key.length)
            var i = 0
            while (i < key.length) {
                val c = key.codePointAt(i)
                out.appendCodePoint(Character.toLowerCase(c))
                i += Character.charCount(c)
            }
            return out.toString()
        }
    }
}

data class QuickPhraseMine(val entries: List<QuickPhraseEntry>, val folders: List<String>) {
    companion object {
        val EMPTY = QuickPhraseMine(emptyList(), emptyList())
    }
}

/** The user's quick phrases' files and limits; the book itself is the Rust host's (`quickphrase_book.rs`). */
object QuickPhraseBook {
    data class Found(val key: String, val content: String, val mine: Boolean, val note: String = "", val folder: String = "", val variables: Boolean = false) {
        val entry get() = QuickPhraseEntry(key, content, note, folder, variables)
    }

    const val DIR = "data/quickphrase.d"
    const val MINE = "mine.mb"
    const val USED = "mine.used"

    /** Quick input takes at most 30 characters ([QuickPhrase]). */
    const val MAX_KEY = 30

    /** In code points: an old key's 30 moved into it fit. */
    const val MAX_NOTE = 30

    const val MAX_FOLDER = 20

    /** In UTF-16 units; a longer clipboard text is refused before the page opens (it would also bloat the Intent). */
    const val MAX_CONTENT = 5000
}

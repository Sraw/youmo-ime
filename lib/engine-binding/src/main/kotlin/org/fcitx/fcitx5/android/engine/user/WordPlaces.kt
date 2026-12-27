/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.rs.ffi.RsPageWord
import org.fcitx.fcitx5.android.engine.rs.ffi.RsWordPlaces
import org.fcitx.fcitx5.android.engine.runtime.UserWord

/** A user dictionary page's [words], sorted, filtered and searched by the engine's rules. */
class WordPlaces(val words: List<UserWord>) {

    /** [all]: how many there are before the search; not [searched]: the query has nothing to look for. */
    class Listed(val words: List<UserWord>, val all: Int, val searched: Boolean)

    // at the first asked: an empty page's needs no library
    private val rust by lazy { RsWordPlaces(words.map { RsPageWord(it.text, it.pinyin, it.order, it.idle) }) }

    /** Milliseconds over tens of thousands of words: not for the main thread. */
    fun listed(query: String, recentFirst: Boolean = false, unusedOnly: Boolean = false): Listed {
        val plain = query.isEmpty() && !recentFirst && !unusedOnly
        if (plain || words.isEmpty()) return Listed(words, words.size, searched = false)
        val listed = dictionaryCall { rust.listed(query, recentFirst, unusedOnly) }
        return Listed(listed.places.map(words::get), listed.all, listed.searched)
    }
}

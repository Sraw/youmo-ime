/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.phrase

/** Characters by their parts' pinyin (Chaizi), offered after [key]. */
fun interface PartsLookup {
    /** Full pinyin's [Chaizi.KEY]; 双拼's capital U, since u is a key of every scheme there. */
    val key: Char get() = Chaizi.KEY

    /** Each with its reading hint: one syllable, or a polyphone's several (`xing/hang`). */
    fun of(letters: String): List<Pair<String, String>>

    /** The one toneless reading a polyphone [text] is shown in after [before], of those [hint] lists; null if unknown. */
    fun shownIn(text: String, before: String, hint: String? = null): String? = null

    /** The syllables [letters] are shown as when only their full-pinyin reading finds parts; null to show them as read. */
    fun spelling(letters: String): List<String>? = null
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsEmojiWords

/** The words of `engine/emoji.data`'s [text], for the emoji panel's search; none found where the library did not load. */
class RustEmojiWords(text: String) {

    private val rust by lazy { if (TouchLibrary.loaded) RsEmojiWords(text) else null }

    /** Emoji of words [query] spells: in full (`xiao`), a word's start (`xiaol`), or syllable starts (`dz`); in that order, fewer syllables first. */
    fun search(query: String): List<String> = unlessPanicked(emptyList()) { rust?.search(query).orEmpty() }
}

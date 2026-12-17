/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.control

import org.fcitx.fcitx5.android.engine.runtime.UserWord

/** How a user dictionary page list is shown: as it comes or 「最近学到」 first; all, or only 「很久没用」. */
object LexiconView {
    /** Typing days, not calendar ones: time away from the keyboard makes no word old. */
    const val UNUSED_DAYS = 60

    fun arrange(words: List<UserWord>, recentFirst: Boolean, unusedOnly: Boolean): List<UserWord> {
        val kept = if (unusedOnly) words.filter(::unused) else words
        return if (recentFirst) kept.sortedByDescending { it.order } else kept
    }

    /** Not a word whose last use is unknown (used before days were kept, added and never typed): the list is for deleting. */
    fun unused(word: UserWord) = word.idle != UserWord.NEVER && word.idle >= UNUSED_DAYS
}

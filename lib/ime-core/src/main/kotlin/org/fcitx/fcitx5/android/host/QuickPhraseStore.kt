/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** What a change of `mine.mb` made of it. */
object QuickPhraseStore {
    class Removed(val entry: QuickPhraseEntry, val index: Int, val usedAt: Long?)

    /** [keyless]: added with an all-Chinese key, now their note. */
    data class Imported(val added: Int, val duplicates: Int, val tooLong: Int, val badKey: Int = 0, val keyless: Int = 0, val overLimit: Int = 0)

    /** Each use and change rewrites the whole file, which a million short lines (8 MB) would make seconds a tap. */
    const val MAX_ENTRIES = 5000
}

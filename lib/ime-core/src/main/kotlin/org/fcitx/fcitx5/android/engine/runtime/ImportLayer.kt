/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime


/** Words imported in batches, learned from only once the user types them. */
object ImportLayer {
    /** [localDay]: days since the epoch; [left]: words not the user's yet. */
    data class Batch(val id: Int, val file: String, val localDay: Int, val count: Int, val left: Int)

    /** A word only imported; [pinyin] space-separated. */
    data class Word(val text: String, val pinyin: String, val batch: Int)

    /** Counts of words added, blocked and learned that were new, unreadable lines, and words imported. */
    data class Imported(val added: Int, val blocked: Int, val unread: Int, val learned: Int = 0, val imported: Int = 0)
}

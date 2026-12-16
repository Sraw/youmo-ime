/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.search

/** What settings search goes over and finds. [Entry]'s T: what opening a result needs. */
object SettingsSearch {
    /** A page, a setting on it, one choice of a list, a command a key's swipe can run. */
    enum class Kind { PAGE, SETTING, VALUE, COMMAND }

    /** Pages outermost first; [id] the same in every language and version, results kept once by it; [demoted] a step lower (the developer's page). */
    data class Entry<T>(
        val title: String,
        val summary: String,
        val path: List<String>,
        val target: T,
        val id: String = "",
        val kind: Kind = Kind.SETTING,
        val keywords: List<String> = emptyList(),
        val demoted: Boolean = false,
    )

    /** [alias]: the other name it was found by, said under it. */
    data class Found<T>(val entry: Entry<T>, val alias: String?)
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

/** The keyboard's one notice, as UndoChip draws it: when typing puts it away and how long it stays; each [U] gets its undo or lapse once. */
object NoticeState {
    /** The replaced one's act, to lapse. */
    data class Shown<U>(val lapsed: U?, val ms: Long)

    /** What a menu opened where the notice is does to it. */
    enum class Cover {
        /** As a key typed would. */
        Away,

        /** A steady one, a failure not yet read: hidden, its time stopped, until [uncover]. */
        Hide,

        /** Going or hidden already: left alone. */
        None,
    }

    // a line said, with nothing to reach for
    const val SAID_MS = 1000L

    /** Words offered to remember: no time of their own; a key, another field or the keyboard going puts them away. */
    const val STAYS = Long.MAX_VALUE
}

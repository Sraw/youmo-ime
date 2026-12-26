/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.popup

/** The key in focus among a popup's. */
object PopupFocus {
    /** No key in focus: the finger went past where it cancels. */
    const val CANCELLED = -1

    /** The pencil over the list, which edits it: alone in the top one of `RustPlaced.rows`. */
    const val PENCIL = -2

    /** Of a key's width, the way the finger moves the focus by one: less than the key's own. */
    const val STEP = 0.6f
}

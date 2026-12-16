/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.preedit

/** Where the floating code strip goes: outside the board's top-left, or below it where there is no room. */
object CodeStripPlacement {

    /** [below]: hanging under the board, its rounded corners then the bottom two. */
    data class Place(val x: Int, val y: Int, val below: Boolean)
}

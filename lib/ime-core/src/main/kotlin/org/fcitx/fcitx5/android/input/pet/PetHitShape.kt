/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

/** What the pet takes of the touches above the keyboard: the cells it draws on, as few rectangles. */
object PetHitShape {

    /** In cells: [right] and [bottom] past the last. */
    data class Cells(val left: Int, val top: Int, val right: Int, val bottom: Int)
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.common

/** As the touch helper tells a row's drag: past one neighbour at a time, then let go once. */
fun DynamicListAdapter<*>.drag(from: Int, to: Int) {
    var at = from
    while (at != to) {
        val next = if (to > at) at + 1 else at - 1
        moveItem(at, next)
        at = next
    }
    dropped()
}

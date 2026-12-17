/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.scene.keys.ScrollItem

/**
 * A scroll column's long press menu on [item], [index] of [list] when it opened. A pick checks it is still there: the list
 * may change while the menu stays open.
 */
data class ScrollListMenu(val list: String, val index: Int, val item: ScrollItem) {
    /** In the order shown: removing last, as the clipboard's menu has it. */
    enum class Op { ToFront, Edit, Remove }

    /** [enabled] false: shown faded, where nothing may be written. */
    data class Entry(val op: Op, val enabled: Boolean)
}

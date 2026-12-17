/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

/** 编辑菜单: five cells in a fixed order, 粘贴 over the finger's key, learnt without looking. */
object EditMenuLayout {

    val CELLS = listOf(KeyCommand.SelectAll, KeyCommand.Cut, KeyCommand.Copy, KeyCommand.Paste, KeyCommand.Undo)

    val START = CELLS.indexOf(KeyCommand.Paste)

    /** A password's field gives nothing to copy or cut. */
    fun disabled(command: KeyCommand, password: Boolean): Boolean = password && command.readsField

    /** Window pixels. */
    data class Spot(val left: Int, val top: Int)
}

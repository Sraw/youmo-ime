/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

object EditPlan {

    enum class Menu { SelectAll, Copy, Cut }

    data class Field(val before: String, val selected: String, val after: String)
}


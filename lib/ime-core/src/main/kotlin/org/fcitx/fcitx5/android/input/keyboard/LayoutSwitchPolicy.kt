/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** Where a switch key goes: a named layout, or with none the last symbol destination (number keyboard or symbol picker). */
object LayoutSwitchPolicy {
    sealed interface Target {
        data class Keyboard(val name: String) : Target

        data object Unchanged : Target

        data object SymbolPicker : Target
    }

    /** [remember] null keeps the old one. */
    data class Outcome(val target: Target, val remember: String?)
}

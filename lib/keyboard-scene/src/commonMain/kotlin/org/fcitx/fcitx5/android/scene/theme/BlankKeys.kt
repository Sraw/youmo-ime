/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import org.fcitx.fcitx5.android.scene.KeyState

object BlankKeys {
    data class Blank(val board: String, val key: String, val scenes: Set<String>, val states: Set<KeyState>) {
        override fun toString() = if (board == "*") "too many scenes together to check" else "$board/$key" + scenes.sorted().joinToString("") { " @$it" } + states.joinToString("") { ":" + it.xml }
    }

    val TOO_MANY = Blank("*", "*", emptySet(), emptySet())
}

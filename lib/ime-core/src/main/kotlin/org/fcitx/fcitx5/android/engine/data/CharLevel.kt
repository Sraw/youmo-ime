/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

/** [L1] and [L2] are never held back. [OUT]: unlisted basic block, 扩展 A and compatibility; [EXT]: unlisted planes 2 and 3. */
enum class CharLevel {
    L1, L2, L3, TRAD, OUT, EXT;

    companion object {
        /** The groups the page has, in its order. */
        val GRID = listOf(L3, TRAD, OUT, EXT)

        /** Held back once 生僻字屏蔽 is first turned on: 扩展 B on alone. */
        val HELD_AT_FIRST = setOf(EXT)
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

/**
 * Where a key draws what its swipes reach, from 上滑图标位置 and 下滑图标位置; ime-core's and the app's settings read this
 * one copy. 翻转上下滑 swaps the two settings with the ways, so the letters' marks stay put.
 */
object KeyMarks {

    enum class At {
        TopRight, BottomRight, TopLeft, BottomLeft, Top, Bottom, None,

        /** A character key's left and right swipes' (after [None], the Rust scene's order): drawn by the Rust scene alone, here as [None]. */
        Left, Right;

        val yielded: At
            get() = when (this) {
                TopRight -> BottomRight
                BottomRight -> TopRight
                TopLeft -> BottomLeft
                BottomLeft -> TopLeft
                Top, Bottom -> TopRight
                None, Left, Right -> this
            }

        companion object {
            val SymbolDefault = TopRight
            val ShortcutDefault = TopLeft
        }
    }

    data class Spots(val symbol: At, val shortcut: At)

    /** One place in both (an import, a backup) moves the symbol to [At.yielded], the shortcut kept where the user last saw it. */
    fun settled(symbol: At, shortcut: At): Spots =
        Spots(if (symbol == shortcut && symbol != At.None) symbol.yielded else symbol, shortcut)
}

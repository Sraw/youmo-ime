/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.engine.Input

/** Flags and actions one board of the app's alone has: written on another they do nothing, which the check tells. */
internal object BoardOnly {
    const val EXPANDED_SIDE = "expanded-side"
    const val EXPANDED_BOTTOM = "expanded-bottom"
    const val BACKSPACE_TOP = "backspace-top"

    /** 展开候选's bar's. */
    val BAR_FLAGS = listOf("filter-tones", "filter-kinds", "filter-singles", "filter-strokes")
    val BAR_ACTIONS = listOf("action:filter-singles", "action:filter-kind", "action:filter-clear")

    fun usesBar(layout: Layout, usesFlag: (Layout, String) -> Boolean, actions: List<String>): Boolean =
        BAR_FLAGS.any { usesFlag(layout, it) } || actions.any { it in BAR_ACTIONS }

    fun findings(layout: Layout, usesFlag: (Layout, String) -> Boolean, actions: List<String>): List<LayoutCheck.Finding> = listOfNotNull(
        LayoutCheck.Finding(0, BACKSPACE_TOP).takeIf { layout.family != EXPANDED_SIDE && usesFlag(layout, BACKSPACE_TOP) },
        LayoutCheck.Finding(0, EXPANDED_BOTTOM).takeIf { layout.family != EXPANDED_BOTTOM && usesBar(layout, usesFlag, actions) },
    )

    /**
     * The forms past the plain one the app draws [family] in, by their names' suffixes: the side column with ⌫ on top
     * where it [backspaceTop] says so; the bar while typing as each kind of input method has it (pinyin's with tones
     * beside 调/笔 and with strokes and 单 on, a table's, 笔画's).
     */
    fun forms(family: String?, backspaceTop: Boolean, first: Input): List<Pair<String, Input>> = when {
        family == EXPANDED_SIDE && backspaceTop -> listOf(BACKSPACE_TOP to first.copy(underBackspaceOnTop = true))
        family == EXPANDED_BOTTOM -> listOf(
            "tones" to first.copy(composing = true, filterKinds = true, filterStrokes = true, filterTones = true),
            "strokes" to first.copy(composing = true, filterKinds = true, filterStrokes = true, filterSingles = true),
            "table" to first.copy(composing = true, filterStrokes = true),
            "stroke" to first.copy(composing = true, filterSingles = true),
        )
        else -> emptyList()
    }
}

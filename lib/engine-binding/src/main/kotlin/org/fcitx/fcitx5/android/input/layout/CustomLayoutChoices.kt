/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck

/** What the keyboard options make of a user's layout: one that fails is not drawn, its base in its place (读不出，暂用 …), the choices left. */
object CustomLayoutChoices {
    /** Null where it does not read; [CustomChoice.basedOn] is the board it is drawn as where it cannot be, of its own family, whatever based-on= says. */
    fun of(answer: LayoutDrawn, stamp: String): CustomChoice? {
        val done = answer.shown ?: return null
        val layout = done.layout
        val refused = answer as? LayoutDrawn.Not
        return CustomChoice(
            id = layout.id,
            name = LayoutCheck.plain(layout.name).takeIf { it.isNotBlank() } ?: layout.id,
            family = layout.family,
            basedOn = if (refused == null) done.fallback else refused.fallback,
            groups = runCatching { SceneGroups.of(layout, done.fragments) }.getOrDefault(emptyList()),
            drawn = refused == null,
            tableKeys = done.typed,
            stamp = stamp,
            pads = if (layout.family == "number") layout.pads ?: listOf(NumberPad.FULL.id) else emptyList(),
            onSplit = layout.onSplit,
        )
    }
}

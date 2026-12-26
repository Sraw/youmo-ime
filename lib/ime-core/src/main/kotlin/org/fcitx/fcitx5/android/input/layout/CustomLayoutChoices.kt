/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.NumberPad
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.TableKeys

/** A user layout's file read to draw: untrusted, held again to [LayoutCheck.loaded]; one that fails is not drawn, its base in its place (读不出，暂用 …), the choices left. */
object CustomLayoutChoices {
    /** [problems] empty: drawn. */
    class Read(val choice: CustomChoice, val problems: List<LayoutCheck.Finding>)

    fun of(layout: Layout, sources: LayoutCheck.Sources, appVersion: String, stamp: String): Read {
        val problems = runCatching { LayoutCheck.loaded(layout, sources, appVersion) }
            .getOrElse { listOf(LayoutCheck.Finding(0, "read", listOf(it.javaClass.simpleName))) }
        val fragments = layout.parts.filterIsInstance<Include>().mapNotNull { inc -> sources.fragment(inc.src)?.let { inc.src to it } }.toMap()
        val choice = CustomChoice(
            id = layout.id,
            name = LayoutCheck.plain(layout.name).takeIf { it.isNotBlank() } ?: layout.id,
            family = layout.family,
            // the board it is drawn as where it cannot be: of its own family, whatever based-on= says
            basedOn = runCatching { LayoutCheck.baseId(layout, sources) }.getOrNull(),
            groups = runCatching { SceneGroups.of(layout, fragments) }.getOrDefault(emptyList()),
            drawn = problems.isEmpty(),
            tableKeys = TableKeys.typed(layout, fragments),
            stamp = stamp,
            pads = if (layout.family == "number") layout.pads ?: listOf(NumberPad.FULL.id) else emptyList(),
            onSplit = layout.onSplit,
        )
        return Read(choice, problems)
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.content.Context
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks

sealed class StatusAreaEntry(
    /** The bar's button it is. */
    val button: ToolbarButton,
    val label: String,
    val active: Boolean,
    val icon: BarIcons.Icon,
    val available: Boolean = true,
) {
    /** What a screen reader says for the label; null: the label, which says all. */
    open val said: Int? get() = null

    /** On or off, for a screen reader; null: no switch, or its name says it. */
    open val checked: Boolean? get() = null

    /** What the panel does itself, still over the letters. */
    class Android(button: ToolbarButton, label: String, active: Boolean = false) : StatusAreaEntry(button, label, active, BarIcons.of(button)) {
        override val checked = active.takeIf { button == ToolbarButton.OneHanded || button == ToolbarButton.Floating }
    }

    /** Drawn [active] or not as the bar's button is ([BarIcons.of]). */
    class Bar(button: ToolbarButton, label: String, active: Boolean, available: Boolean) :
        StatusAreaEntry(button, label, active, BarIcons.of(button, active), available) {
        override val said = ToolbarButtonLooks.said(button, active).takeIf { it != ToolbarButtonLooks.of(button).label }
        override val checked = active.takeIf { button == ToolbarButton.Handwriting && available }
    }

    class Host(button: ToolbarButton, val action: StatusEntry, label: String) :
        StatusAreaEntry(button, label, action.active, BarIcons.engine(action.icon) ?: BarIcons.of(button, action.active)) {
        override val checked = action.active
    }

    companion object {
        // the host names its actions in its own language, not the app's
        fun host(context: Context, button: ToolbarButton, action: StatusEntry) =
            Host(button, action, ToolbarButtonLooks.toggle(button)?.let(context::getString) ?: action.shortText)
    }
}

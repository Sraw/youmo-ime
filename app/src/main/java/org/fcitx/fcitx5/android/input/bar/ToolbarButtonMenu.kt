/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import android.content.Context
import android.view.View
import android.widget.PopupMenu
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.engine.rs.RustBarRules
import org.fcitx.fcitx5.android.input.FcitxInputMethodService
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.status.PanelActions
import org.fcitx.fcitx5.android.utils.AppUtil

/** A held toolbar button's menu, on the bar and in ⋯'s panel. [here]: the buttons the keyboard shows now. */
class ToolbarButtonMenu(
    private val context: Context,
    private val service: FcitxInputMethodService,
    private val toolbarButtons: ManagedPreference<String>,
    private val room: () -> ToolbarConfig.Room,
    private val here: () -> List<ToolbarButton>,
) {

    /**
     * Where [button] may go; null, one no bar can have (an engine's own in ⋯'s panel): the settings page's way alone.
     * [changed]: the bar arranged anew, by the undo too.
     */
    fun show(button: ToolbarButton?, anchor: View, actions: PanelActions, changed: () -> Unit = {}) {
        val popup = PopupMenu(context, anchor)
        button?.let { RustBarRules.toolbarMenu(toolbarButtons.getValue(), it, room(), here()) }?.let { menu ->
            for ((place, fits) in menu.places) if (place != menu.here) {
                popup.menu.add(ToolbarPlaces.choice(context, menu, place, fits)).setEnabled(fits).setOnMenuItemClickListener {
                    choose(button, place, changed)
                    true
                }
            }
        }
        popup.menu.add(R.string.toolbar_settings).setOnMenuItemClickListener {
            AppUtil.launchMainToToolbar(context)
            true
        }
        actions.show(popup)
    }

    // saved and laid out at once, said with its undo, which leaves a bar changed since alone
    private fun choose(button: ToolbarButton, place: ToolbarConfig.Place, changed: () -> Unit) {
        val before = toolbarButtons.getValue()
        val moved = RustBarRules.toolbarMoved(before, button, place, room(), here = here()) ?: return service.say(R.string.toolbar_drop_full)
        toolbarButtons.setValue(moved.stored)
        changed()
        val undo = UndoChip.Undo({
            if (toolbarButtons.getValue() == moved.stored) {
                toolbarButtons.setValue(before)
                changed()
            }
        })
        service.say(ToolbarPlaces.said(context, button, place, moved.displaced), undo)
    }
}

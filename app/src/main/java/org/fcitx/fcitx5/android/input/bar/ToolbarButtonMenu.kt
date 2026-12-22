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
import org.fcitx.fcitx5.android.input.bar.ui.IdleUi
import org.fcitx.fcitx5.android.input.learning.UndoChip
import org.fcitx.fcitx5.android.input.status.PanelActions
import org.fcitx.fcitx5.android.utils.AppUtil
import splitties.dimensions.dp

/** A held toolbar button's menu, on the bar and in ⋯'s panel: its choices are the board crate's, their words here for both. */
class ToolbarButtonMenu(
    private val context: Context,
    private val service: FcitxInputMethodService,
    private val toolbarButtons: ManagedPreference<String>,
    private val idleUi: IdleUi,
    private val menuShown: () -> Boolean,
) {

    /** A long press in ⋯'s panel, on a [button] or (null) one no bar can have; [changed]: the bar arranged anew, by the undo too. */
    fun showPanels(button: ToolbarButton?, anchor: View, actions: PanelActions, changed: () -> Unit) =
        show(button, RustBarRules.panelChoices(toolbarButtons.getValue(), button), anchor, actions, changed)

    fun show(button: ToolbarButton?, choices: List<ToolbarConfig.Choice>, anchor: View, actions: PanelActions, changed: () -> Unit = {}) {
        if (choices.isEmpty()) return
        val popup = PopupMenu(context, anchor)
        for (choice in choices) {
            popup.menu.add(choiceLabel(choice)).setOnMenuItemClickListener {
                choose(button, choice, changed)
                true
            }
        }
        actions.show(popup)
    }

    private fun choiceLabel(choice: ToolbarConfig.Choice) = when (choice) {
        ToolbarConfig.Choice.PinLeft -> R.string.toolbar_pin_left
        ToolbarConfig.Choice.PinRight -> R.string.toolbar_pin_right
        ToolbarConfig.Choice.Unpin -> R.string.toolbar_unpin
        ToolbarConfig.Choice.Remove -> R.string.toolbar_remove
        ToolbarConfig.Choice.Settings -> R.string.toolbar_settings
        ToolbarConfig.Choice.Show -> R.string.toolbar_show
    }

    // saved and laid out at once, said with its undo, which leaves a bar changed since alone; a pin the bar has no room
    // for refused, one on a full toolbar in its last button's slot, that one named
    private fun choose(button: ToolbarButton?, choice: ToolbarConfig.Choice, changed: () -> Unit) {
        if (button == null || choice == ToolbarConfig.Choice.Settings) return AppUtil.launchMainToToolbar(context)
        val before = toolbarButtons.getValue()
        val instead = idleUi.instead?.takeIf { choice == ToolbarConfig.Choice.Show }
        val after = RustBarRules.toolbarEdited(before, button, choice, idleUi.root.width, context.dp(KawaiiBarComponent.buttonWidthDp(context)), menuShown(), instead)
            ?: return service.say(R.string.toolbar_too_narrow)
        toolbarButtons.setValue(after)
        changed()
        val said = when (choice) {
            ToolbarConfig.Choice.PinLeft -> R.string.toolbar_pinned_left
            ToolbarConfig.Choice.PinRight -> R.string.toolbar_pinned_right
            ToolbarConfig.Choice.Unpin -> R.string.toolbar_unpinned
            ToolbarConfig.Choice.Show -> if (instead == null) R.string.toolbar_shown else R.string.toolbar_shown_instead
            else -> R.string.toolbar_removed
        }
        val undo = UndoChip.Undo({
            if (toolbarButtons.getValue() == after) {
                toolbarButtons.setValue(before)
                changed()
            }
        })
        service.say(context.getString(said, instead?.let { context.getString(ToolbarButtonLooks.of(it).label) }), undo)
    }
}

/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import android.content.Context
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig.Place

/** Where a button goes, in the same words on the keyboard and on its settings page. */
object ToolbarPlaces {

    fun name(context: Context, button: ToolbarButton): String =
        context.getString(if (button == ToolbarButton.More) R.string.toolbar_more_button else ToolbarButtonLooks.of(button).label)

    /** On the keyboard's menu: one with no room says so, as its line is grey. */
    fun choice(context: Context, place: Place, fits: Boolean): String {
        val label = context.getString(if (place == Place.Panel) R.string.toolbar_remove else label(place))
        return if (fits) label else context.getString(R.string.toolbar_with_note, label, context.getString(R.string.toolbar_full))
    }

    fun label(place: Place): Int = when (place) {
        Place.Left -> R.string.toolbar_pin_left
        Place.Right -> R.string.toolbar_pin_right
        Place.Toolbar -> R.string.toolbar_show
        Place.Panel -> R.string.toolbar_to_panel
        Place.Hidden -> R.string.toolbar_hide
    }

    /** [button] now in [place], and whom it sent to the panel; [onPage]: a hidden one is found again right there. */
    fun said(context: Context, button: ToolbarButton, place: Place, displaced: List<ToolbarButton>, onPage: Boolean = false): String = displaced(
        context,
        when (place) {
            Place.Left -> R.string.toolbar_said_left
            Place.Right -> R.string.toolbar_said_right
            Place.Toolbar -> R.string.toolbar_said_toolbar
            Place.Panel -> R.string.toolbar_said_panel
            Place.Hidden -> if (onPage) R.string.toolbar_said_hidden_here else R.string.toolbar_said_hidden
        },
        button, displaced,
    )

    fun saidStepped(context: Context, button: ToolbarButton, right: Boolean, displaced: List<ToolbarButton>): String =
        displaced(context, if (right) R.string.toolbar_said_step_right else R.string.toolbar_said_step_left, button, displaced)

    private fun displaced(context: Context, said: Int, button: ToolbarButton, displaced: List<ToolbarButton>): String {
        val moved = context.getString(said, name(context, button))
        return displaced(context, displaced, moved, R.string.toolbar_said_displaced, R.string.toolbar_said_more_out)
    }

    /** What letting go here does to them, said while [displaced] is held over. */
    fun wouldDisplace(context: Context, displaced: List<ToolbarButton>): String =
        displaced(context, displaced, context.getString(R.string.toolbar_drop_here), R.string.toolbar_drop_displaces, R.string.toolbar_drop_more_out)

    // ⋯ has no panel to go to
    private fun displaced(context: Context, displaced: List<ToolbarButton>, said: String, toPanel: Int, moreOut: Int): String {
        val others = displaced - ToolbarButton.More
        val moved = if (others.isEmpty()) said else context.getString(toPanel, said, names(context, others))
        return if (ToolbarButton.More in displaced) context.getString(moreOut, moved) else moved
    }

    fun names(context: Context, buttons: List<ToolbarButton>): String =
        buttons.joinToString(context.getString(R.string.toolbar_names_between)) { name(context, it) }
}

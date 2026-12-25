/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.status

import android.content.Context
import androidx.annotation.DrawableRes
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarButtonLooks

/** [icon] 0: its label's first character. [named]: null where no theme icon replaces it (unikey's, an engine's unknown). */
sealed class StatusAreaEntry(
    val label: String,
    @DrawableRes
    val icon: Int,
    val active: Boolean,
    val named: BarIcons.Icon?,
    val available: Boolean = true,
) {
    /** The bar's button it is; null where no bar can have it. */
    abstract val button: ToolbarButton?

    /** What a screen reader says for the label; null: the label, which says all. */
    open val said: Int? get() = null

    /** On or off, for a screen reader; null: no switch, or its name says it. */
    open val checked: Boolean? get() = null

    class Android(label: String, val type: Type, active: Boolean = false) :
        StatusAreaEntry(label, ToolbarButtonLooks.drawable(iconOf(type).fallback), active, iconOf(type)) {
        enum class Type {
            InputMethod,
            Keyboard,
            ThemeList,
            OneHandedToggle,
            FloatingToggle,

            HabitsToggle,

            ClearRecent,

            KeyboardChoice
        }

        override val button = when (type) {
            Type.InputMethod -> ToolbarButton.InputMethodSettings
            Type.Keyboard -> ToolbarButton.KeySettings
            Type.ThemeList -> ToolbarButton.Theme
            Type.OneHandedToggle -> ToolbarButton.OneHanded
            Type.FloatingToggle -> ToolbarButton.Floating
            Type.HabitsToggle -> ToolbarButton.Habits
            Type.ClearRecent -> ToolbarButton.ClearRecent
            Type.KeyboardChoice -> ToolbarButton.Keyboard
        }

        override val checked = active.takeIf { type == Type.OneHandedToggle || type == Type.FloatingToggle }
    }

    /** Drawn [active] or not as the bar's button is ([BarIcons.of]). */
    class Bar(override val button: ToolbarButton, label: String, active: Boolean, available: Boolean) :
        StatusAreaEntry(label, ToolbarButtonLooks.drawable(BarIcons.of(button, active).fallback), active, BarIcons.of(button, active), available) {
        override val said = ToolbarButtonLooks.said(button, active).takeIf { it != ToolbarButtonLooks.of(button).label }
        override val checked = active.takeIf { button == ToolbarButton.Handwriting && available }
    }

    class Host(val action: StatusEntry, label: String, icon: Int, active: Boolean) :
        StatusAreaEntry(label, icon, active, BarIcons.engine(action.icon)) {
        override val button = ToolbarButton.entries.firstOrNull { PanelActions.action(it) == action.name }
    }

    companion object {
        fun iconOf(type: Android.Type): BarIcons.Icon = when (type) {
            Android.Type.InputMethod -> BarIcons.INPUT_METHOD_SETTINGS
            Android.Type.Keyboard -> BarIcons.KEYBOARD_SETTINGS
            Android.Type.ThemeList -> BarIcons.THEME
            Android.Type.OneHandedToggle -> BarIcons.ONE_HANDED
            Android.Type.FloatingToggle -> BarIcons.FLOATING
            Android.Type.HabitsToggle -> BarIcons.HABITS_OFF
            Android.Type.ClearRecent -> BarIcons.CLEAR_RECENT
            Android.Type.KeyboardChoice -> BarIcons.CHOOSE_KEYBOARD
        }

        // fcitx5-chinese-addons' by the bar's names, the rest the app's alone
        private fun drawableFromIconName(icon: String) = BarIcons.engine(icon)?.let { ToolbarButtonLooks.drawable(it.fallback) } ?: when (icon) {
            // fcitx5-unikey
            "document-edit" -> R.drawable.ic_baseline_edit_24
            "character-set" -> R.drawable.ic_baseline_text_format_24
            "edit-find" -> R.drawable.ic_baseline_search_24
            "" -> 0
            else -> {
                if (icon.endsWith("-inactive")) {
                    R.drawable.ic_baseline_code_off_24
                } else {
                    R.drawable.ic_baseline_code_24
                }
            }
        }

        fun fromEntry(context: Context, it: StatusEntry): Host {
            return Host(it, label(context, it.name, it.active) ?: it.shortText, drawableFromIconName(it.icon), it.active)
        }

        // fcitx names its actions in its own language, not the app's
        private fun label(context: Context, action: String, active: Boolean) = when (action) {
            "punctuation" -> if (active) R.string.status_punctuation_chinese else R.string.status_punctuation_english
            "fullwidth" -> if (active) R.string.status_full_width else R.string.status_half_width
            "chttrans" -> if (active) R.string.status_traditional else R.string.status_simplified
            else -> null
        }?.let(context::getString)
    }
}
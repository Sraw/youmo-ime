/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.R

data class ToolbarButtonLooks(val icon: BarIcons.Icon, @param:StringRes val label: Int) {
    companion object {
        fun of(button: ToolbarButton) = ToolbarButtonLooks(BarIcons.of(button), label(button))

        /** An engine's toggle by what it turns on, its name in either state: lit and said on or off. Null for the rest. */
        @StringRes
        fun toggle(button: ToolbarButton): Int? = when (button) {
            ToolbarButton.TradSimp -> R.string.status_traditional
            ToolbarButton.FullWidth -> R.string.status_full_width
            ToolbarButton.Punctuation -> R.string.status_punctuation_chinese
            else -> null
        }

        /** Read in a state: as its cell in ⋯'s panel. */
        @StringRes
        fun said(button: ToolbarButton, on: Boolean): Int = when (button) {
            ToolbarButton.WordHint -> if (on) R.string.word_hint_on else R.string.word_hint_off
            ToolbarButton.KeySound -> if (on) R.string.key_sound_on else R.string.key_sound_off
            ToolbarButton.Vibration -> if (on) R.string.vibration_on else R.string.vibration_off
            else -> toggle(button) ?: label(button)
        }

        @Suppress("CyclomaticComplexMethod")
        private fun label(button: ToolbarButton) = when (button) {
            ToolbarButton.Undo -> R.string.undo
            ToolbarButton.Redo -> R.string.redo
            ToolbarButton.CursorMove -> R.string.text_editing
            ToolbarButton.Clipboard -> R.string.clipboard
            ToolbarButton.More -> R.string.status_area
            ToolbarButton.Emoji -> R.string.a11y_key_emoji
            ToolbarButton.Voice -> R.string.voice_input
            ToolbarButton.Hide -> R.string.hide_keyboard
            ToolbarButton.TradSimp -> R.string.toolbar_trad_simp
            ToolbarButton.FullWidth -> R.string.status_full_width
            ToolbarButton.Punctuation -> R.string.toolbar_punctuation
            ToolbarButton.Floating -> R.string.floating_keyboard
            ToolbarButton.OneHanded -> R.string.one_handed
            ToolbarButton.Habits -> R.string.learning_habits_off
            ToolbarButton.ClearRecent -> R.string.learning_clear_recent
            ToolbarButton.Theme -> R.string.theme
            ToolbarButton.InputMethodSettings -> R.string.input_method_options
            ToolbarButton.Keyboard -> R.string.shortcut_choose_keyboard
            ToolbarButton.QuickPhrase -> R.string.quick_phrases
            ToolbarButton.Handwriting -> R.string.handwriting
            ToolbarButton.WordHint -> R.string.im_word_hint
            ToolbarButton.NumberRow -> R.string.toolbar_number_row
            ToolbarButton.CursorLeft -> R.string.move_cursor_left
            ToolbarButton.CursorRight -> R.string.move_cursor_right
            ToolbarButton.KeySound -> R.string.toolbar_key_sound
            ToolbarButton.Vibration -> R.string.toolbar_vibration
            ToolbarButton.Globe -> R.string.toolbar_globe
            ToolbarButton.KeySettings -> R.string.toolbar_key_settings
            ToolbarButton.VoiceBoard -> R.string.voice_board
        }

        @Suppress("CyclomaticComplexMethod")
        @DrawableRes
        fun drawable(fallback: BarIcons.Fallback): Int = when (fallback) {
            BarIcons.Fallback.ExpandMore -> R.drawable.ic_baseline_expand_more_24
            BarIcons.Fallback.ExpandLess -> R.drawable.ic_baseline_expand_less_24
            BarIcons.Fallback.Undo -> R.drawable.ic_baseline_undo_24
            BarIcons.Fallback.Redo -> R.drawable.ic_baseline_redo_24
            BarIcons.Fallback.CursorMove -> R.drawable.ic_cursor_move
            BarIcons.Fallback.Clipboard -> R.drawable.ic_clipboard
            BarIcons.Fallback.MoreHoriz -> R.drawable.ic_baseline_more_horiz_24
            BarIcons.Fallback.TagFaces -> R.drawable.ic_baseline_tag_faces_24
            BarIcons.Fallback.Voice -> R.drawable.ic_baseline_keyboard_voice_24
            BarIcons.Fallback.VoiceBoard -> R.drawable.ic_voice_board
            BarIcons.Fallback.ArrowDropDown -> R.drawable.ic_baseline_arrow_drop_down_24
            BarIcons.Fallback.ChttransTrad -> R.drawable.ic_fcitx_status_chttrans_trad
            BarIcons.Fallback.ChttransSimp -> R.drawable.ic_fcitx_status_chttrans_simp
            BarIcons.Fallback.OpenWith -> R.drawable.ic_baseline_open_with_24
            BarIcons.Fallback.PanTool -> R.drawable.ic_baseline_pan_tool_24
            BarIcons.Fallback.ViewPrivate -> R.drawable.ic_view_private
            BarIcons.Fallback.DeleteSweep -> R.drawable.ic_baseline_delete_sweep_24
            BarIcons.Fallback.Palette -> R.drawable.ic_baseline_palette_24
            BarIcons.Fallback.Language -> R.drawable.ic_baseline_language_24
            BarIcons.Fallback.Dialpad -> R.drawable.ic_baseline_dialpad_24
            BarIcons.Fallback.Keyboard -> R.drawable.ic_baseline_keyboard_24
            BarIcons.Fallback.QuickPhrase -> R.drawable.ic_quick_phrase
            BarIcons.Fallback.Handwriting -> R.drawable.ic_handwriting
            BarIcons.Fallback.Close -> R.drawable.ic_baseline_close_24
            BarIcons.Fallback.OpenInFull -> R.drawable.ic_baseline_open_in_full_24
            BarIcons.Fallback.PuncActive -> R.drawable.ic_fcitx_status_punc_active
            BarIcons.Fallback.PuncInactive -> R.drawable.ic_fcitx_status_punc_inactive
            BarIcons.Fallback.FullwidthActive -> R.drawable.ic_fcitx_status_fullwidth_active
            BarIcons.Fallback.FullwidthInactive -> R.drawable.ic_fcitx_status_fullwidth_inactive
            BarIcons.Fallback.PredictionActive -> R.drawable.ic_fcitx_status_prediction_active
            BarIcons.Fallback.PredictionInactive -> R.drawable.ic_fcitx_status_prediction_inactive
            BarIcons.Fallback.Settings -> R.drawable.ic_baseline_settings_24
            BarIcons.Fallback.Backspace -> R.drawable.ic_baseline_backspace_24
            BarIcons.Fallback.ArrowPrev -> R.drawable.ic_baseline_arrow_prev_24
            BarIcons.Fallback.ArrowNext -> R.drawable.ic_baseline_arrow_next_24
            BarIcons.Fallback.VerticalAlignBottom -> R.drawable.ic_baseline_vertical_align_bottom_24
            BarIcons.Fallback.Search -> R.drawable.ic_baseline_search_24
            BarIcons.Fallback.Lock -> R.drawable.ic_baseline_lock_24
            BarIcons.Fallback.LockOpen -> R.drawable.ic_baseline_lock_open_24
            BarIcons.Fallback.WordHint -> R.drawable.ic_word_hint
            BarIcons.Fallback.WordHintOff -> R.drawable.ic_word_hint_off
            BarIcons.Fallback.NumberPad -> R.drawable.ic_number_pad
            BarIcons.Fallback.CursorLeft -> R.drawable.ic_cursor_left
            BarIcons.Fallback.CursorRight -> R.drawable.ic_cursor_right
            BarIcons.Fallback.VolumeUp -> R.drawable.ic_baseline_volume_up_24
            BarIcons.Fallback.VolumeOff -> R.drawable.ic_baseline_volume_off_24
            BarIcons.Fallback.Vibration -> R.drawable.ic_baseline_vibration_24
            BarIcons.Fallback.VibrationOff -> R.drawable.ic_vibration_off
            BarIcons.Fallback.Translate -> R.drawable.ic_baseline_translate_24
        }
    }
}

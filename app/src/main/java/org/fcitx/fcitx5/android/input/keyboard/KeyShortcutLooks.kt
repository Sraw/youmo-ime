/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.os.LocaleList
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/** [mark]: its short name, drawn on a key where its slot is shown as text. */
class KeyShortcutLooks private constructor(@StringRes val label: Int, @DrawableRes val icon: Int, @StringRes val mark: Int) {
    companion object {
        /** A group's tab in the commands' picker: short, six in a phone's width. */
        @StringRes
        fun groupName(group: KeyCommand.Group): Int = when (group) {
            KeyCommand.Group.Edit -> R.string.shortcut_group_edit
            KeyCommand.Group.Cursor -> R.string.shortcut_group_cursor
            KeyCommand.Group.Panel -> R.string.shortcut_group_panel
            KeyCommand.Group.Keyboard -> R.string.shortcut_group_keyboard
            KeyCommand.Group.Switch -> R.string.shortcut_group_switch
            KeyCommand.Group.Stroke -> R.string.shortcut_group_stroke
        }

        // a flat table, a branch per command, kept a `when` so a command added is a compile error here
        @Suppress("CyclomaticComplexMethod")
        fun of(command: KeyCommand): KeyShortcutLooks = when (command) {
            KeyCommand.SelectAll -> KeyShortcutLooks(R.string.shortcut_select_all, R.drawable.ic_baseline_select_all_24, R.string.shortcut_mark_select_all)
            KeyCommand.Copy -> KeyShortcutLooks(R.string.shortcut_copy, R.drawable.ic_baseline_content_copy_24, R.string.shortcut_mark_copy)
            KeyCommand.Cut -> KeyShortcutLooks(R.string.shortcut_cut, R.drawable.ic_baseline_content_cut_24, R.string.shortcut_mark_cut)
            KeyCommand.Paste -> KeyShortcutLooks(R.string.shortcut_paste, R.drawable.ic_baseline_content_paste_24, R.string.shortcut_mark_paste)
            KeyCommand.Undo -> KeyShortcutLooks(R.string.shortcut_undo, R.drawable.ic_baseline_undo_24, R.string.shortcut_mark_undo)
            KeyCommand.Redo -> KeyShortcutLooks(R.string.shortcut_redo, R.drawable.ic_baseline_redo_24, R.string.shortcut_mark_redo)
            KeyCommand.Clear -> KeyShortcutLooks(R.string.shortcut_clear, R.drawable.ic_baseline_delete_sweep_24, R.string.shortcut_mark_clear)
            KeyCommand.Restore -> KeyShortcutLooks(R.string.shortcut_restore, R.drawable.ic_baseline_restore_24, R.string.shortcut_mark_restore)
            KeyCommand.RepeatCommit -> KeyShortcutLooks(R.string.shortcut_repeat_commit, R.drawable.ic_repeat_commit, R.string.shortcut_mark_repeat_commit)
            KeyCommand.CursorLeft -> KeyShortcutLooks(R.string.shortcut_cursor_left, R.drawable.ic_cursor_left, R.string.shortcut_mark_cursor_left)
            KeyCommand.CursorRight -> KeyShortcutLooks(R.string.shortcut_cursor_right, R.drawable.ic_cursor_right, R.string.shortcut_mark_cursor_right)
            KeyCommand.CursorUp -> KeyShortcutLooks(R.string.shortcut_cursor_up, R.drawable.ic_cursor_up, R.string.shortcut_mark_cursor_up)
            KeyCommand.CursorDown -> KeyShortcutLooks(R.string.shortcut_cursor_down, R.drawable.ic_cursor_down, R.string.shortcut_mark_cursor_down)
            KeyCommand.FieldStart -> KeyShortcutLooks(R.string.shortcut_field_start, R.drawable.ic_baseline_first_page_24, R.string.shortcut_mark_field_start)
            KeyCommand.FieldEnd -> KeyShortcutLooks(R.string.shortcut_field_end, R.drawable.ic_baseline_last_page_24, R.string.shortcut_mark_field_end)
            KeyCommand.SelectToStart -> KeyShortcutLooks(R.string.shortcut_select_to_start, R.drawable.ic_select_to_start, R.string.shortcut_mark_select_to_start)
            KeyCommand.SelectToEnd -> KeyShortcutLooks(R.string.shortcut_select_to_end, R.drawable.ic_select_to_end, R.string.shortcut_mark_select_to_end)
            KeyCommand.EditMenu -> KeyShortcutLooks(R.string.shortcut_edit_menu, R.drawable.ic_cursor_move, R.string.shortcut_mark_edit_menu)
            KeyCommand.SwipeSelect -> KeyShortcutLooks(R.string.shortcut_swipe_select, R.drawable.ic_swipe_select, R.string.shortcut_mark_swipe_select)
            KeyCommand.Panel -> KeyShortcutLooks(R.string.shortcut_panel, R.drawable.ic_baseline_more_horiz_24, R.string.shortcut_mark_panel)
            KeyCommand.Clipboard -> KeyShortcutLooks(R.string.shortcut_clipboard, R.drawable.ic_clipboard, R.string.shortcut_mark_clipboard)
            KeyCommand.QuickInput -> KeyShortcutLooks(R.string.quick_phrases, R.drawable.ic_quick_phrase, R.string.shortcut_mark_quick_input)
            KeyCommand.Emoji -> KeyShortcutLooks(R.string.shortcut_emoji, R.drawable.ic_baseline_tag_faces_24, R.string.shortcut_mark_emoji)
            KeyCommand.Voice -> KeyShortcutLooks(R.string.shortcut_voice, R.drawable.ic_baseline_keyboard_voice_24, R.string.shortcut_mark_voice)
            KeyCommand.Symbols -> KeyShortcutLooks(R.string.shortcut_symbols, R.drawable.ic_symbols, R.string.shortcut_mark_symbols)
            KeyCommand.NumberPad -> KeyShortcutLooks(R.string.a11y_key_number_pad, R.drawable.ic_number_pad, R.string.shortcut_mark_number_pad)
            KeyCommand.Chaizi -> KeyShortcutLooks(R.string.im_chaizi, R.drawable.ic_chaizi, R.string.shortcut_mark_chaizi)
            KeyCommand.TradSimp -> KeyShortcutLooks(R.string.shortcut_trad_simp, R.drawable.ic_fcitx_status_chttrans_trad, R.string.shortcut_mark_trad_simp)
            KeyCommand.FullWidth -> KeyShortcutLooks(R.string.status_full_width, R.drawable.ic_fcitx_status_fullwidth_active, R.string.shortcut_mark_full_width)
            KeyCommand.Punctuation -> KeyShortcutLooks(R.string.toolbar_punctuation, R.drawable.ic_fcitx_status_punc_active, R.string.shortcut_mark_punctuation)
            KeyCommand.CandidateReading -> KeyShortcutLooks(R.string.im_candidate_reading, R.drawable.ic_candidate_reading, R.string.shortcut_mark_candidate_reading)
            KeyCommand.Handwriting -> KeyShortcutLooks(R.string.handwriting, R.drawable.ic_handwriting, R.string.shortcut_mark_handwriting)
            KeyCommand.Floating -> KeyShortcutLooks(R.string.floating_keyboard, R.drawable.ic_baseline_open_with_24, R.string.shortcut_mark_floating)
            KeyCommand.ChooseKeyboard -> KeyShortcutLooks(R.string.shortcut_choose_keyboard, R.drawable.ic_baseline_keyboard_24, R.string.shortcut_mark_choose_keyboard)
            KeyCommand.SwitchInputMethod -> KeyShortcutLooks(R.string.shortcut_switch_input_method, R.drawable.ic_baseline_language_24, R.string.shortcut_mark_switch_input_method)
            KeyCommand.ChooseInputMethod -> KeyShortcutLooks(R.string.shortcut_choose_input_method, R.drawable.ic_baseline_translate_24, R.string.shortcut_mark_choose_input_method)
            KeyCommand.HideKeyboard -> KeyShortcutLooks(R.string.shortcut_hide_keyboard, R.drawable.ic_baseline_keyboard_hide_24, R.string.shortcut_mark_hide_keyboard)
            // an icon, not the character: no font to lack 丿 or 乛
            KeyCommand.StrokeHeng -> KeyShortcutLooks(R.string.shortcut_stroke_h, R.drawable.ic_stroke_h, R.string.shortcut_mark_stroke_h)
            KeyCommand.StrokeShu -> KeyShortcutLooks(R.string.shortcut_stroke_s, R.drawable.ic_stroke_s, R.string.shortcut_mark_stroke_s)
            KeyCommand.StrokePie -> KeyShortcutLooks(R.string.shortcut_stroke_p, R.drawable.ic_stroke_p, R.string.shortcut_mark_stroke_p)
            KeyCommand.StrokeDian -> KeyShortcutLooks(R.string.shortcut_stroke_n, R.drawable.ic_stroke_n, R.string.shortcut_mark_stroke_n)
            KeyCommand.StrokeZhe -> KeyShortcutLooks(R.string.shortcut_stroke_z, R.drawable.ic_stroke_z, R.string.shortcut_mark_stroke_z)
            KeyCommand.FilterKind -> KeyShortcutLooks(R.string.shortcut_filter_kind, R.drawable.ic_filter_kind, R.string.shortcut_mark_filter_kind)
            KeyCommand.Singles -> KeyShortcutLooks(R.string.shortcut_singles, R.drawable.ic_singles, R.string.shortcut_mark_singles)
            KeyCommand.Tone1 -> KeyShortcutLooks(R.string.shortcut_tone_1, R.drawable.ic_tone_1, R.string.shortcut_mark_tone_1)
            KeyCommand.Tone2 -> KeyShortcutLooks(R.string.shortcut_tone_2, R.drawable.ic_tone_2, R.string.shortcut_mark_tone_2)
            KeyCommand.Tone3 -> KeyShortcutLooks(R.string.shortcut_tone_3, R.drawable.ic_tone_3, R.string.shortcut_mark_tone_3)
            KeyCommand.Tone4 -> KeyShortcutLooks(R.string.shortcut_tone_4, R.drawable.ic_tone_4, R.string.shortcut_mark_tone_4)
            KeyCommand.Toolbar -> KeyShortcutLooks(R.string.shortcut_toolbar, R.drawable.ic_baseline_expand_more_24, R.string.shortcut_mark_toolbar)
            KeyCommand.Candidate2 -> KeyShortcutLooks(R.string.shortcut_candidate_2, R.drawable.ic_candidate_2, R.string.shortcut_mark_candidate_2)
            KeyCommand.Candidate3 -> KeyShortcutLooks(R.string.shortcut_candidate_3, R.drawable.ic_candidate_3, R.string.shortcut_mark_candidate_3)
            KeyCommand.NewLine -> KeyShortcutLooks(R.string.shortcut_new_line, R.drawable.ic_baseline_keyboard_return_24, R.string.shortcut_mark_new_line)
            KeyCommand.DeleteWord -> KeyShortcutLooks(R.string.shortcut_delete_word, R.drawable.ic_baseline_backspace_24, R.string.shortcut_mark_delete_word)
            KeyCommand.Kaomoji -> KeyShortcutLooks(R.string.shortcut_kaomoji, R.drawable.ic_kaomoji, R.string.shortcut_mark_kaomoji)
            KeyCommand.ClipboardFavorites -> KeyShortcutLooks(R.string.shortcut_clipboard_favorites, R.drawable.ic_baseline_star_24, R.string.shortcut_mark_clipboard_favorites)
            KeyCommand.SwitchLanguage -> KeyShortcutLooks(R.string.shortcut_switch_language, R.drawable.ic_switch_language, R.string.shortcut_mark_switch_language)
            KeyCommand.ImPinyin -> KeyShortcutLooks(R.string.shortcut_im_pinyin, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_pinyin)
            KeyCommand.ImShuangpin -> KeyShortcutLooks(R.string.shortcut_im_shuangpin, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_shuangpin)
            KeyCommand.ImWubi -> KeyShortcutLooks(R.string.shortcut_im_wubi, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_wubi)
            KeyCommand.ImCangjie -> KeyShortcutLooks(R.string.shortcut_im_cangjie, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_cangjie)
            KeyCommand.ImZiranma -> KeyShortcutLooks(R.string.shortcut_im_ziranma, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_ziranma)
            KeyCommand.ImErbi -> KeyShortcutLooks(R.string.shortcut_im_erbi, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_erbi)
            KeyCommand.ImWubiPinyin -> KeyShortcutLooks(R.string.shortcut_im_wubi_pinyin, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_wubi_pinyin)
            KeyCommand.ImStroke -> KeyShortcutLooks(R.string.shortcut_im_stroke, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_stroke)
            KeyCommand.ImEnglish -> KeyShortcutLooks(R.string.shortcut_im_english, R.drawable.ic_switch_to_method, R.string.shortcut_mark_im_english)
            KeyCommand.OneHanded -> KeyShortcutLooks(R.string.one_handed, R.drawable.ic_baseline_pan_tool_24, R.string.shortcut_mark_one_handed)
            KeyCommand.KeySound -> KeyShortcutLooks(R.string.toolbar_key_sound, R.drawable.ic_baseline_volume_up_24, R.string.shortcut_mark_key_sound)
            KeyCommand.KeyVibration -> KeyShortcutLooks(R.string.toolbar_vibration, R.drawable.ic_baseline_vibration_24, R.string.shortcut_mark_key_vibration)
            KeyCommand.VoiceBoard -> KeyShortcutLooks(R.string.voice_board, R.drawable.ic_voice_board, R.string.shortcut_mark_voice_board)
        }

        // SwipeFates reads it off the main thread: a list swapped whole, at worst a map made twice
        @Volatile
        private var marksMade: List<Pair<LocaleList, Map<KeyCommand, String>>> = emptyList()

        /**
         * Every [mark] in [ctx]'s language, one map a language: KeyState compares it on every key's resolve, and the
         * keyboard (the system's language) and the settings (Android 13+'s app language) may ask in turn. A command
         * with no name keeps its icon.
         */
        internal fun markTexts(ctx: Context): Map<KeyCommand, String> {
            val locales = ctx.resources.configuration.locales
            val made = marksMade
            made.firstOrNull { it.first == locales }?.let { return it.second }
            return KeyCommand.entries.associateWith { ctx.getString(of(it).mark) }.filterValues { it.isNotEmpty() }
                .also { marksMade = (listOf(locales to it) + made).take(LANGUAGES_KEPT) }
        }

        private const val LANGUAGES_KEPT = 4
    }
}

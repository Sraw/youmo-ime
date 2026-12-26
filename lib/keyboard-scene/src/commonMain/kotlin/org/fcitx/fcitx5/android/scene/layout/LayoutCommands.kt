/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

/** The commands a version added, as [LayoutCheck.features] tells them (an object of its own, for the check's size). */
internal object LayoutCommands {
    private val COMMANDS_063 = setOf(
        "shortcut:switch_input_method", "shortcut:choose_input_method", "shortcut:select_to_start", "shortcut:select_to_end",
    )

    private val COMMANDS_080 = setOf(
        "shortcut:symbols", "shortcut:number_pad", "shortcut:chaizi", "shortcut:full_width", "shortcut:punctuation",
        "shortcut:candidate_reading", "shortcut:handwriting", "shortcut:floating", "shortcut:filter_kind", "shortcut:tone_1",
        "shortcut:tone_2", "shortcut:tone_3", "shortcut:tone_4", "shortcut:toolbar", "shortcut:panel", "shortcut:singles",
    )

    private val COMMANDS_081 = setOf(
        "shortcut:repeat_commit", "shortcut:cursor_left", "shortcut:cursor_right", "shortcut:cursor_up", "shortcut:cursor_down",
        "shortcut:candidate_2", "shortcut:candidate_3", "shortcut:new_line", "shortcut:delete_word", "shortcut:kaomoji",
        "shortcut:clipboard_favorites", "shortcut:switch_language", "shortcut:im_pinyin", "shortcut:im_shuangpin", "shortcut:im_wubi",
        "shortcut:im_cangjie", "shortcut:im_ziranma", "shortcut:im_erbi", "shortcut:im_wubi_pinyin", "shortcut:im_stroke",
        "shortcut:im_english", "shortcut:one_handed", "shortcut:key_sound", "shortcut:vibration", "shortcut:voice_board",
    )

    /** 按键: another key's tap. */
    const val PRESS = "shortcut:press_"

    /** 按键 of [c]: a letter by itself, a mark by its code point. */
    fun press(c: Char): String = PRESS + if (c in 'a'..'z') "$c" else "u" + c.code.toString(16).padStart(4, '0')

    fun features(actions: List<String>): List<String> = listOfNotNull(
        "commands-063".takeIf { actions.any { it in COMMANDS_063 } },
        "commands-080".takeIf { actions.any { it in COMMANDS_080 } },
        "commands-081".takeIf { actions.any { it in COMMANDS_081 || it.startsWith(PRESS) } },
    )
}

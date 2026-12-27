/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

/**
 * The icons a scene names that the app draws (its `SceneIcons`, held to this list by a test there): what
 * a theme's `icon(name)` (`space-content`, `return-icon-<action>`) may name, and the names a theme's `<icon>`
 * replaces the app's of, on the keys and the bar alike (the bar's: ime-core's BarIcons). A name not among them is a
 * problem when the theme is read: the app would draw nothing for it.
 */
object Icons {
    /** Return's, by the action the field asks for (the app's ReturnKeyAppearance). */
    val RETURN = listOf("enter", "go", "search", "send", "next", "done", "previous")

    /** A shortcut's command's (TextBoardScene.icon of each KeyCommand). */
    val COMMANDS = listOf(
        "select-all", "content-copy", "content-cut", "content-paste", "undo", "redo", "delete-sweep", "restore",
        "repeat-commit", "cursor-left", "cursor-right", "cursor-up", "cursor-down",
        "field-start", "field-end", "select-to-start", "select-to-end", "cursor-move", "more", "clipboard", "quick-input", "emoji", "voice",
        "symbols", "number-pad", "chaizi", "trad-simp", "full-width", "punctuation", "candidate-reading", "handwriting", "floating", "toolbar",
        "choose-keyboard", "language", "choose-input-method", "hide-keyboard", "swipe-select",
        "stroke-h", "stroke-s", "stroke-p", "stroke-n", "stroke-z", "filter-kind", "singles", "tone-1", "tone-2", "tone-3", "tone-4",
        "candidate-2", "candidate-3", "new-line", "delete-word", "kaomoji", "clipboard-favorites", "switch-language", "switch-to-method",
        "one-handed", "key-sound", "vibration", "voice-board",
    )

    /** A key's own (a layout's `icon=`, the keys the app draws an icon on). */
    val KEYS = listOf(
        "backspace", "language", "space", "shift", "shift-once", "shift-locked", "number-pad", "lock", "lock-open",
        "emoji", "voice", "arrow-upward", "arrow-downward", "edit",
    )

    /** A swipe's text with no room on its key (MarkContent.Text.SIGN): a longer line over a shorter. */
    const val SHORT_TEXT = "short-text"

    /** The names `toolbar/<name>` sizes: the buttons on the bar and on the title row in its place. */
    val BAR: Set<String> = setOf(
        "toolbar-expand", "toolbar-collapse", "undo", "redo", "cursor-move", "clipboard", "emoji", "voice", "hide-keyboard", "trad-simp",
        "trad-simp-off", "full-width", "full-width-off", "punctuation", "punctuation-off", "prediction", "prediction-off", "floating",
        "one-handed", "habits-off", "clear-recent", "theme", "input-method-settings", "choose-keyboard", "quick-input", "handwriting",
        "word-hint", "word-hint-off", "number-row", "cursor-left", "cursor-right", "key-sound", "key-sound-off", "vibration",
        "vibration-off", "language", "keyboard-settings", "voice-board", "more", "candidates-expand", "candidates-collapse", "predictions-close",
        "app-settings", "clipboard-search", "lock", "lock-open",
    )
}

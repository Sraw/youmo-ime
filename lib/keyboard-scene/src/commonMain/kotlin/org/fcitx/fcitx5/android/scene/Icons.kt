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

    /**
     * The bar's own, a name for each thing done that no command does (the bar's buttons
     * doing a command's job go by the command's name): the menu key's two states, the toolbar's buttons, the
     * candidate bar's and the floating keyboard's strip's. Keys may name them too.
     */
    val TOOLBAR = listOf(
        "toolbar-expand", "toolbar-collapse", "trad-simp-off", "habits-off", "clear-recent",
        "theme", "input-method-settings", "candidates-expand", "candidates-collapse", "predictions-close",
        "floating-dock", "floating-resize", "one-handed-exit", "touch-keyboard", "candidates-prev", "candidates-next",
        "clipboard-search", "word-hint", "word-hint-off", "number-row", "key-sound-off",
        "vibration-off",
    )

    /** The status panel's own (§2.8): its cells the bar has no button of, the engine's toggles on and off, its gear. */
    val PANEL = listOf(
        "keyboard-settings", "punctuation-off", "full-width-off", "prediction", "prediction-off",
        "app-settings",
    )

    /** A swipe's text with no room on its key (MarkContent.Text.SIGN): a longer line over a shorter. */
    const val SHORT_TEXT = "short-text"

    /**
     * Each app icon's paths' bounds in its [UNITS]-unit square, out to a hundredth (its drawable's, held to it by the app's
     * SceneIconsTest): marks keep off what is drawn, not the square (Material's ⌫ is 18 of its 24 units down).
     */
    val INK: Map<String, Ink> = mapOf(
        "app-settings" to Ink(2.66, 2.4, 21.34, 21.6),
        "arrow-downward" to Ink(4.0, 4.0, 20.0, 20.0),
        "arrow-upward" to Ink(4.0, 4.0, 20.0, 20.0),
        "backspace" to Ink(0.0, 3.0, 24.0, 21.0),
        "candidate-2" to Ink(4.0, 4.0, 20.0, 20.0),
        "candidate-3" to Ink(4.0, 4.0, 20.0, 20.0),
        "candidate-reading" to Ink(5.0, 3.0, 19.4, 21.0),
        "candidates-collapse" to Ink(6.0, 8.0, 18.0, 15.41),
        "candidates-expand" to Ink(6.0, 8.59, 18.0, 16.0),
        "candidates-next" to Ink(10.0, 7.0, 15.0, 17.0),
        "candidates-prev" to Ink(9.0, 7.0, 14.0, 17.0),
        "chaizi" to Ink(3.0, 3.0, 21.0, 21.0),
        "choose-input-method" to Ink(1.0, 2.0, 23.0, 22.0),
        "choose-keyboard" to Ink(2.0, 5.0, 22.0, 19.0),
        "clear-recent" to Ink(2.0, 4.0, 22.0, 20.0),
        "clipboard" to Ink(3.0, 1.0, 21.0, 22.0),
        "clipboard-favorites" to Ink(2.0, 2.0, 22.0, 21.0),
        "clipboard-search" to Ink(3.0, 3.0, 20.49, 20.49),
        "content-copy" to Ink(2.0, 1.0, 21.0, 23.0),
        "content-cut" to Ink(2.0, 2.0, 22.0, 22.0),
        "content-paste" to Ink(3.0, 0.0, 21.0, 22.0),
        "cursor-down" to Ink(5.0, 5.0, 19.0, 21.0),
        "cursor-left" to Ink(3.0, 5.0, 19.0, 19.0),
        "cursor-move" to Ink(3.0, 3.0, 21.0, 21.0),
        "cursor-right" to Ink(5.0, 5.0, 21.0, 19.0),
        "cursor-up" to Ink(5.0, 3.0, 19.0, 19.0),
        "delete-sweep" to Ink(2.0, 4.0, 22.0, 20.0),
        "delete-word" to Ink(0.0, 3.0, 24.0, 21.0),
        "done" to Ink(3.4, 5.6, 21.0, 19.0),
        "edit" to Ink(3.0, 2.99, 21.01, 21.0),
        "emoji" to Ink(2.0, 2.0, 22.0, 22.0),
        "enter" to Ink(2.0, 6.0, 21.0, 18.0),
        "field-end" to Ink(5.59, 6.0, 18.0, 18.0),
        "field-start" to Ink(6.0, 6.0, 18.41, 18.0),
        "filter-kind" to Ink(4.0, 5.0, 18.25, 19.0),
        "floating" to Ink(1.0, 1.0, 23.0, 23.0),
        "floating-dock" to Ink(4.0, 3.0, 20.0, 21.0),
        "floating-resize" to Ink(3.0, 3.0, 21.0, 21.0),
        "full-width" to Ink(2.0, 2.0, 22.0, 22.0),
        "full-width-off" to Ink(2.51, 2.51, 22.0, 22.0),
        "go" to Ink(4.0, 4.0, 20.0, 20.0),
        "habits-off" to Ink(3.0, 3.0, 21.0, 21.0),
        "handwriting" to Ink(2.84, 3.0, 21.0, 20.98),
        "hide-keyboard" to Ink(2.0, 3.0, 22.0, 23.0),
        "input-method-settings" to Ink(1.0, 2.0, 23.0, 22.0),
        "kaomoji" to Ink(3.0, 7.0, 21.0, 17.0),
        "keyboard-settings" to Ink(2.0, 5.0, 22.0, 19.0),
        "language" to Ink(2.0, 2.0, 22.0, 22.0),
        "lock" to Ink(4.0, 1.0, 20.0, 22.0),
        "lock-open" to Ink(4.0, 1.0, 20.0, 22.0),
        "more" to Ink(4.0, 10.0, 20.0, 14.0),
        "new-line" to Ink(2.0, 6.0, 21.0, 18.0),
        "next" to Ink(1.0, 6.0, 22.0, 18.0),
        "number-pad" to Ink(6.1, 3.0, 17.9, 21.0),
        "number-row" to Ink(6.1, 3.0, 17.9, 21.0),
        "key-sound" to Ink(3.0, 3.23, 21.0, 20.77),
        "key-sound-off" to Ink(3.0, 3.0, 21.0, 21.0),
        "singles" to Ink(5.0, 5.0, 19.0, 19.0),
        "switch-language" to Ink(2.0, 3.0, 23.0, 21.0),
        "switch-to-method" to Ink(2.0, 5.0, 22.0, 19.0),
        "vibration" to Ink(0.0, 3.0, 24.0, 21.0),
        "vibration-off" to Ink(2.0, 2.0, 22.0, 22.5),
        "one-handed" to Ink(1.0, 0.0, 23.0, 24.0),
        "one-handed-exit" to Ink(3.0, 3.0, 21.0, 21.0),
        "prediction" to Ink(4.5, 2.0, 19.5, 22.0),
        "prediction-off" to Ink(4.5, 2.0, 19.5, 22.0),
        "predictions-close" to Ink(5.0, 5.0, 19.0, 19.0),
        "previous" to Ink(1.0, 6.0, 22.0, 18.0),
        "punctuation" to Ink(5.33, 8.66, 18.67, 17.56),
        "punctuation-off" to Ink(6.44, 9.77, 17.56, 15.78),
        "quick-input" to Ink(3.0, 6.0, 21.0, 18.0),
        "redo" to Ink(1.54, 7.0, 22.0, 16.0),
        "repeat-commit" to Ink(3.0, 2.0, 21.0, 22.0),
        "restore" to Ink(1.0, 3.0, 22.0, 21.0),
        "search" to Ink(3.0, 3.0, 20.49, 20.49),
        "select-all" to Ink(3.0, 3.0, 21.0, 21.0),
        "select-to-end" to Ink(7.19, 5.25, 16.5, 18.75),
        "short-text" to Ink(4.0, 9.0, 20.0, 15.0),
        "select-to-start" to Ink(7.5, 5.25, 16.81, 18.75),
        "send" to Ink(2.0, 3.0, 23.0, 21.0),
        "shift" to Ink(1.42, 2.0, 22.46, 22.0),
        "shift-locked" to Ink(1.42, 0.0, 22.46, 24.0),
        "shift-once" to Ink(1.42, 2.0, 22.46, 22.0),
        SHORT_TEXT to Ink(4.0, 9.0, 20.0, 15.0),
        "space" to Ink(4.0, 9.0, 20.0, 15.0),
        "stroke-h" to Ink(4.0, 10.75, 20.0, 13.25),
        "stroke-n" to Ink(8.39, 5.99, 16.93, 16.42),
        "stroke-p" to Ink(5.09, 3.32, 17.39, 21.07),
        "stroke-s" to Ink(10.75, 3.5, 13.25, 20.5),
        "stroke-z" to Ink(5.0, 5.0, 20.71, 20.15),
        "swipe-select" to Ink(2.0, 2.0, 22.0, 23.0),
        "symbols" to Ink(6.0, 3.0, 21.0, 21.0),
        "theme" to Ink(2.0, 2.0, 22.0, 22.0),
        "tone-1" to Ink(5.0, 10.75, 19.0, 13.25),
        "tone-2" to Ink(6.1, 6.1, 17.9, 17.9),
        "tone-3" to Ink(2.4, 7.3, 21.6, 18.7),
        "tone-4" to Ink(6.1, 6.1, 17.9, 17.9),
        "toolbar" to Ink(6.0, 8.59, 18.0, 16.0),
        "toolbar-collapse" to Ink(6.0, 8.59, 18.0, 16.0),
        "toolbar-expand" to Ink(6.0, 8.59, 18.0, 16.0),
        "touch-keyboard" to Ink(2.0, 5.0, 22.0, 19.0),
        "trad-simp" to Ink(3.11, 3.62, 20.89, 20.89),
        "trad-simp-off" to Ink(3.11, 3.56, 20.89, 20.89),
        "undo" to Ink(2.0, 7.0, 22.47, 16.0),
        "voice" to Ink(5.0, 3.0, 19.0, 22.0),
        "voice-board" to Ink(2.0, 4.0, 22.0, 20.0),
        "word-hint" to Ink(2.46, 3.0, 23.0, 22.5),
        "word-hint-off" to Ink(0.75, 8.25, 23.25, 15.75),
    )

    /** Where an icon's paths are in its [UNITS]-unit square. */
    data class Ink(val left: Double, val top: Double, val right: Double, val bottom: Double) {
        /** The ink in [box], the icon's square as drawn. */
        fun of(box: Box): Box {
            val sx = box.width / UNITS
            val sy = box.height / UNITS
            return Box(box.left + left * sx, box.top + top * sy, box.left + right * sx, box.top + bottom * sy)
        }
    }

    private const val UNITS = 24.0

    /** The names `toolbar/<name>` sizes: the buttons on the bar and on the title row in its place. */
    val BAR: Set<String> = setOf(
        "toolbar-expand", "toolbar-collapse", "undo", "redo", "cursor-move", "clipboard", "emoji", "voice", "hide-keyboard", "trad-simp",
        "trad-simp-off", "full-width", "full-width-off", "punctuation", "punctuation-off", "prediction", "prediction-off", "floating",
        "one-handed", "habits-off", "clear-recent", "theme", "input-method-settings", "choose-keyboard", "quick-input", "handwriting",
        "word-hint", "word-hint-off", "number-row", "cursor-left", "cursor-right", "key-sound", "key-sound-off", "vibration",
        "vibration-off", "language", "keyboard-settings", "voice-board", "more", "candidates-expand", "candidates-collapse", "predictions-close",
        "app-settings", "clipboard-search", "lock", "lock-open",
    )

    val ALL: Set<String> = (RETURN + KEYS + SHORT_TEXT + COMMANDS + TOOLBAR + PANEL).toSet()
}

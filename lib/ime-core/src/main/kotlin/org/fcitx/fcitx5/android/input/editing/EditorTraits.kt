/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.editing

/** The `EditorInfo` bits that decide Backspace, Return and arrows, decoded on the Android side so the decisions test without an editor. */
data class EditorTraits(
    /** `TYPE_NULL` (a terminal, a game): keys must go as raw key events. */
    val isRawKeyInput: Boolean = false,
    /** Browsers use the arrows there to accept an address-bar suggestion. */
    val isUri: Boolean = false,
    val isEmail: Boolean = false,
    /** Characters hidden or shown (a shown one is only sensitive to fcitx). */
    val isPassword: Boolean = false,
    val isNumber: Boolean = false,
    /** Null for any other field. */
    val number: NumberKind? = null,
    val isSearch: Boolean = false,
    /** Not read, not even to step over an emoji, but by the address bar (≤256 units either side, nothing kept). */
    val isSensitive: Boolean = false,
    /** Opted in via `privateImeOptions` to Backspace as an edit; only our own key-binding preference does. */
    val acceptsDeleteSurrounding: Boolean = false,
    val noEnterAction: Boolean = false,
    val customActionId: Int? = null,
    /** Null when `UNSPECIFIED` or `NONE`. */
    val imeAction: Int? = null,
    /** `SEND`, in `imeOptions` or its own labelled action. */
    val sends: Boolean = false,
    val isMultiLine: Boolean = false,
    /** `TYPE_TEXT_FLAG_MULTI_LINE` alone: the field shows lines (the space's slide moves among them). */
    val showsLines: Boolean = false,
    val isShortMessage: Boolean = false,
    /** A text field not asking for an address's, a mail's or a password's letters: the number keyboard opened before may stay. */
    val isPlainText: Boolean = false,
    /** `TYPE_TEXT_FLAG_NO_SUGGESTIONS`, read only to tell QQ's chat box from its other boxes. */
    val noSuggestions: Boolean = false,
    /** `EditorInfo.contentMimeTypes` names some (pictures), read only to tell WeChat's and Telegram's chat boxes from their other boxes. */
    val takesContent: Boolean = false,
) {
    /** A terminal's, a password's, a number's, a phone's or a date's: typed as it is, so two quick spaces stay two, as
     *  on iOS and HarmonyOS. */
    val typedAsIs: Boolean get() = isRawKeyInput || isPassword || isNumber
}

/** Not whether a number is signed or decimal, nor a PIN: what a field declares is often not what it takes. */
enum class NumberKind {
    NUMBER,
    PHONE,

    /** A date, a time or both. */
    DATETIME,
}

object EditorKeyPolicy {

    sealed interface ReturnAction {
        data object SendEnter : ReturnAction

        data class PerformEditorAction(val actionId: Int) : ReturnAction
    }

    /** How Return sends under 回车键直接发送 where it would type a new line (youmo-board's `ReturnSend`). */
    sealed interface ReturnSend {
        /** The field's own declared send, or the one QQ's, WeChat's and Telegram's chat boxes take undeclared: the key shows it. */
        data class Action(val actionId: Int) : ReturnSend

        /** Return as a hardware keyboard's: sends where the app takes it, else a new line, so the key keeps its Return. */
        data object Key : ReturnSend
    }

    enum class Direction { Left, Right }

    sealed interface ArrowAction {
        data object SendKey : ArrowAction

        data class MoveCursor(val position: Int) : ArrowAction
    }
}

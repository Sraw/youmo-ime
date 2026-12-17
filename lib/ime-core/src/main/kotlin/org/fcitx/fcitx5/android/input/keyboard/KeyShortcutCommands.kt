/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.host.Retyping
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/** What a key's shortcut does to the field. */
object KeyShortcutCommands {
    /** The input method's side, read each time. */
    interface Port {
        /** The field input started in; null with none. */
        val field: Any?
        val selection: CursorRange
        val editor: InputEditor

        /** No connection: nothing read. */
        val connected: Boolean
        fun textBefore(limit: Int): String?
        fun textAfter(limit: Int): String?
        fun selectedText(): String?

        /** A terminal's: keys go to it raw. */
        val rawKeys: Boolean

        /** Kept from learning. */
        val sensitive: Boolean

        /** Not where the system says a copy itself. */
        val copySaid: Boolean

        /** No clear is put back over it. */
        val typing: Boolean

        fun say(said: Said, undo: (() -> Unit)? = null)
        fun commit(text: String)

        /** The edits till its false are the field as it was. */
        fun quiet(on: Boolean)

        /** Past the session: a commit waiting can no longer be read back. */
        fun changedPastSession()
        fun menu(action: EditPlan.Menu)

        /** Home or End, Ctrl as the field takes it. */
        fun fieldEdge(start: Boolean, shift: Boolean)

        /** On the same keyboard it was typed with; [failed] where the input method, its keyboard or the field changed since. */
        fun retype(typed: Retyping, failed: () -> Unit)

        /** The commands that open or send something and decide nothing of the field. */
        fun pass(command: KeyCommand)
    }

    enum class Said { NothingToCopy, TextCopied, NothingToCut, FieldCleared, NothingToRestore, CannotSelectHere }
}

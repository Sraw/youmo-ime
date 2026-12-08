/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.input.cursor.CursorRange
import org.fcitx.fcitx5.android.input.editing.InputEditor
import org.fcitx.fcitx5.android.input.shortcut.ClearedText
import org.fcitx.fcitx5.android.input.shortcut.EditPlan
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.SelectToEdge
import java.util.Calendar

/**
 * What a key's shortcut does to the field, what was typed already put in; clears kept ([ClearedText]) and said with 撤销.
 * The commands that only open or send something are [Port.pass]'s.
 */
class KeyShortcutCommands(
    private val cleared: ClearedText,
    private val calendar: () -> Calendar,
    private val port: Port,
) {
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
        fun retype(typed: HostCore.Retyping, failed: () -> Unit)

        /** The commands that open or send something and decide nothing of the field. */
        fun pass(command: KeyCommand)
    }

    enum class Said { NothingToCopy, TextCopied, NothingToCut, FieldCleared, NothingToRestore, CannotSelectHere }

    fun run(shortcut: KeyShortcut) {
        when (shortcut) {
            // filling in nothing, nothing typed
            is KeyShortcut.Text -> shortcut.typed(calendar()).takeIf { it.isNotEmpty() }?.let { port.commit(it) }
            is KeyShortcut.Command -> run(shortcut.command)
            KeyShortcut.None -> {}
        }
    }

    @Suppress("CyclomaticComplexMethod")
    private fun run(command: KeyCommand) {
        val range = port.selection
        when (command) {
            KeyCommand.SelectAll -> port.menu(EditPlan.Menu.SelectAll)
            // nothing selected in a field read empty: the clipboard kept, that said (one not read is taken whole)
            KeyCommand.Copy -> if (nothingToTake(range.start, range.end)) {
                port.say(Said.NothingToCopy)
            } else {
                // the field as it was: a run of Backspaces goes on after it, as after the panel's copy
                port.quiet(true)
                try {
                    apply(EditPlan.copy(range.start, range.end))
                } finally {
                    port.quiet(false)
                }
                if (port.copySaid) port.say(Said.TextCopied)
            }
            KeyCommand.Cut -> if (nothingToTake(range.start, range.end)) {
                port.say(Said.NothingToCut)
            } else {
                apply(EditPlan.cut(range.start, range.end))
            }
            // 清除 drops what is typed first, 恢复 must not commit it
            KeyCommand.Clear -> clear(null)
            KeyCommand.Restore -> restore()
            KeyCommand.FieldStart -> port.fieldEdge(start = true, shift = false)
            KeyCommand.FieldEnd -> port.fieldEdge(start = false, shift = false)
            KeyCommand.SelectToStart -> selectToEdge(true, SelectToEdge.collapseAt(range.start, range.end, true))
            KeyCommand.SelectToEnd -> selectToEdge(false, SelectToEdge.collapseAt(range.start, range.end, false))
            // selects as a swipe that reached it moves on (KeySwipeTouch); run any other way, nothing to select by
            KeyCommand.SwipeSelect -> {}
            // sent by the listener as a stroke drawn is: nothing here
            KeyCommand.StrokeHeng, KeyCommand.StrokeShu, KeyCommand.StrokePie, KeyCommand.StrokeDian, KeyCommand.StrokeZhe -> {}
            KeyCommand.Paste, KeyCommand.Undo, KeyCommand.Redo, KeyCommand.EditMenu, KeyCommand.Clipboard, KeyCommand.QuickInput,
            KeyCommand.Emoji, KeyCommand.Voice, KeyCommand.TradSimp, KeyCommand.ChooseKeyboard, KeyCommand.SwitchInputMethod,
            KeyCommand.ChooseInputMethod, KeyCommand.HideKeyboard,
            -> port.pass(command)
        }
    }

    /** [typing] kept to type again; nothing done once input has moved on to another field. */
    fun clear(typing: HostCore.Retyping?, field: Any? = port.field) {
        if (field == null || field !== port.field) return
        val kept = if (typing != null) {
            // a field not read is said cleared. A sensitive field's keys the host kept back itself. With a side not
            // given, text committed there since cannot be told: not whole
            typing.keys?.let { read()?.let { now -> EditPlan.Cleared(now.field, emptyList(), typing, whole = now.beforeGiven && now.afterGiven) } }
        } else {
            val now = read() ?: return
            val range = port.selection
            val clearing = EditPlan.clear(now.field, range.start, range.end, READ_LIMIT, port.sensitive, now.beforeGiven, now.afterGiven)
            if (clearing.steps.isEmpty()) return
            apply(clearing.steps)
            clearing.cleared
        }
        cleared.remember(field, kept)
        if (kept == null) {
            port.say(Said.FieldCleared)
            return
        }
        port.say(Said.FieldCleared) { restore() }
    }

    fun restore() {
        val field = port.field
        // a side not given reads as nothing on it: where that does not match what a clear left, the clears kept are forgotten
        val back = field?.let { read()?.let { now -> cleared.take(field, now.field, port.typing) } } ?: return port.say(Said.NothingToRestore)
        val typed = back.typed as? HostCore.Retyping
        if (typed == null) return apply(back.restoreAt(port.selection.let { minOf(it.start, it.end) }))
        port.retype(typed) { port.say(Said.NothingToRestore) }
    }

    // no text read is no empty field. A side the app gives none of is read as nothing on it: an app with no text
    // before its cursor returned null here for all it had after it. [bothSides]: null where either is not given
    private fun read(limit: Int = READ_LIMIT, bothSides: Boolean = false): Read? {
        if (!port.connected) return null
        val before = port.textBefore(limit)
        val after = port.textAfter(limit)
        if (if (bothSides) before == null || after == null else before == null && after == null) return null
        return Read(EditPlan.Field(before.orEmpty(), port.selectedText() ?: "", after.orEmpty()), before != null, after != null)
    }

    // one not given is "" in it
    private class Read(val field: EditPlan.Field, val beforeGiven: Boolean, val afterGiven: Boolean)

    // a character each side tells an empty field. A side not read is no empty one: the field is then taken whole
    private fun nothingToTake(start: Int, end: Int) = start == end &&
        EditPlan.nothingToTake(start, end, read(1, bothSides = true)?.field, port.rawKeys)

    // a terminal selects nothing by keys: Termux sends Shift+Home on as ESC[1;2H, which a shell types out
    private fun selectToEdge(start: Boolean, collapseAt: Int?) {
        if (port.rawKeys) {
            port.say(Said.CannotSelectHere)
            return
        }
        collapseAt?.let { apply(listOf(EditPlan.Step.Select(it, it))) }
        port.fieldEdge(start, shift = true)
    }

    private fun apply(steps: List<EditPlan.Step>) {
        if (steps.isNotEmpty()) port.changedPastSession()
        EditPlan.apply(steps, port.editor, port::menu)
    }

    private companion object {
        // a field longer is cleared with nothing kept
        const val READ_LIMIT = 10_000
    }
}
